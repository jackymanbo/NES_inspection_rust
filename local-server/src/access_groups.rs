use crate::{access::Scope, internal, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, HashMap},
    sync::OnceLock,
};
use uuid::Uuid;

const BAD_GROUP: (u16, &str) = (400, "invalid_access_group");
const BAD_MEMBERSHIP: (u16, &str) = (400, "invalid_membership");
const CHANGED: (u16, &str) = (409, "record_changed");
pub const ACTIONS: [&str; 5] = ["view", "create", "edit", "approve", "delete"];

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        20..=crate::SCHEMA_VERSION => return Ok(()),
        19 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/020_access_groups.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 20)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn resources() -> &'static [Value] {
    static DEFS: OnceLock<Vec<Value>> = OnceLock::new();
    DEFS.get_or_init(|| {
        serde_json::from_str(include_str!("access_resources.json")).expect("access resources")
    })
}

pub fn is_managed(db: &Connection, s: &Scope, actor: &str) -> Result<bool> {
    if s.role != "supervisor" {
        return Ok(false);
    }
    let version: i64 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(internal)?;
    if version < 20 {
        return Ok(false);
    }
    db.query_row("SELECT EXISTS(SELECT 1 FROM access_policies WHERE country_id=? AND account_code=? AND managed=1)",params![s.country,actor],|r|r.get(0)).map_err(internal)
}

pub fn effective(
    db: &Connection,
    s: &Scope,
    actor: &str,
    dept: &str,
    resource: &str,
) -> Result<Option<[bool; 5]>> {
    if !is_managed(db, s, actor)? {
        return Ok(None);
    }
    let result = department_permissions(db, s, actor, dept)?;
    Ok(Some(result.get(resource).copied().unwrap_or([false; 5])))
}

fn department_permissions(
    db: &Connection,
    s: &Scope,
    actor: &str,
    dept: &str,
) -> Result<HashMap<String, [bool; 5]>> {
    let mut q=db.prepare("SELECT g.permissions FROM access_memberships m JOIN access_groups g ON g.id=m.group_id AND g.country_id=m.country_id JOIN access_group_departments x ON x.country_id=g.country_id AND x.group_id=g.id JOIN departments d ON d.id=x.department_id AND d.country_id=x.country_id WHERE m.account_code=? AND m.country_id=? AND x.department_id=? AND g.is_active=1 AND coalesce(json_extract(d.body,'$.is_active'),1)=1 AND coalesce(json_extract(d.body,'$.in_equipment_directory'),1)=1").map_err(internal)?;
    let rows = q
        .query_map(params![actor, s.country, dept], |r| r.get::<_, String>(0))
        .map_err(internal)?;
    let mut result = HashMap::<String, [bool; 5]>::new();
    for row in rows {
        let permissions: serde_json::Map<String, Value> =
            serde_json::from_str(&row.map_err(internal)?).map_err(internal)?;
        for (resource, entry) in permissions {
            if entry["view"] != true {
                continue;
            }
            let rights = result.entry(resource).or_default();
            for (i, action) in ACTIONS.iter().enumerate() {
                rights[i] |= entry[action] == true;
            }
        }
    }
    Ok(result)
}

fn list<T>(
    db: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
    f: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let mut q = db.prepare(sql).map_err(internal)?;
    let rows = q.query_map(args, f).map_err(internal)?;
    rows.collect::<rusqlite::Result<_>>().map_err(internal)
}
fn group(db: &Connection, c: &str, id: &str) -> Result<Option<Value>> {
    let row=db.query_row("SELECT name,permissions,is_active,revision FROM access_groups WHERE country_id=? AND id=?",params![c,id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,bool>(2)?,r.get::<_,i64>(3)?))).optional().map_err(internal)?;
    let Some((name, p, active, revision)) = row else {
        return Ok(None);
    };
    let dep=list(db,"SELECT department_id FROM access_group_departments WHERE country_id=? AND group_id=? ORDER BY department_id",params![c,id],|r|r.get::<_,String>(0))?;
    let permissions: Value = serde_json::from_str(&p).map_err(internal)?;
    Ok(Some(
        json!({"id":id,"name":name,"permissions":permissions,"is_active":active,"revision":revision,"department_ids":dep}),
    ))
}
fn audit(db: &Connection, c: &str, actor: &str, id: &str, op: &str, detail: Value) -> Result<()> {
    db.execute(
        "INSERT INTO access_audit(country_id,actor,target,operation,detail) VALUES(?,?,?,?,?)",
        params![c, actor, id, op, detail.to_string()],
    )
    .map_err(internal)?;
    Ok(())
}
fn ids<'a>(
    input: &'a Value,
    min: usize,
    max: usize,
    error: (u16, &'static str),
) -> Result<BTreeSet<&'a str>> {
    let rows = input
        .as_array()
        .filter(|v| (min..=max).contains(&v.len()))
        .ok_or(error)?;
    let ids = rows
        .iter()
        .map(|v| {
            v.as_str()
                .filter(|v| !v.is_empty() && v.len() <= 128)
                .ok_or(error)
        })
        .collect::<Result<BTreeSet<_>>>()?;
    if ids.len() != rows.len() {
        return Err(error);
    }
    Ok(ids)
}
pub(crate) fn validate_permissions(p: &Value) -> Result<()> {
    let invalid = (400, "invalid_permissions");
    for (key, ops) in p.as_object().ok_or(invalid)? {
        let def = resources()
            .iter()
            .find(|r| r["resource"] == key.as_str())
            .ok_or(invalid)?;
        let actions = def["actions"].as_array().ok_or(invalid)?;
        for (op, value) in ops.as_object().ok_or(invalid)? {
            if !value.is_boolean() || !actions.iter().any(|a| a == op.as_str()) {
                return Err(invalid);
            }
            if value == true && ops["view"] != true {
                return Err((400, "view_required"));
            }
        }
    }
    Ok(())
}
fn snapshot(db: &Connection, c: &str) -> Result<Value> {
    let mut groups = Vec::new();
    for id in list(
        db,
        "SELECT id FROM access_groups WHERE country_id=? ORDER BY name,id",
        [c],
        |r| r.get::<_, String>(0),
    )? {
        groups.push(group(db, c, &id)?.ok_or(CHANGED)?);
    }
    let accounts = list(db,"SELECT a.code,a.full_name,g.department_id FROM accounts a JOIN country_grants g ON g.account_code=a.code WHERE g.country_id=? AND g.role='supervisor' AND a.is_active=1 ORDER BY a.code",[c],|r|Ok(json!({"id":r.get::<_,String>(0)?,"account_code":r.get::<_,String>(0)?,"full_name":r.get::<_,String>(1)?,"department_id":r.get::<_,Option<String>>(2)?})))?;
    let policies=list(db,"SELECT account_code,managed,revision FROM access_policies WHERE country_id=? ORDER BY account_code",[c],|r|Ok(json!({"account_id":r.get::<_,String>(0)?,"managed":r.get::<_,bool>(1)?,"revision":r.get::<_,i64>(2)?})))?;
    let members=list(db,"SELECT account_code,group_id FROM access_memberships WHERE country_id=? ORDER BY account_code,group_id",[c],|r|Ok(json!({"account_id":r.get::<_,String>(0)?,"group_id":r.get::<_,String>(1)?})))?;
    let departments=list(db,"SELECT id,body FROM departments WHERE country_id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1 ORDER BY json_extract(body,'$.name_zh'),id",[c],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.into_iter().map(|(id,raw)|{let mut d:Value=serde_json::from_str(&raw).map_err(internal)?;d["id"]=json!(id);Ok(d)}).collect::<Result<Vec<Value>>>()?;
    Ok(
        json!({"groups":groups,"members":members,"policies":policies,"resources":resources(),"accounts":accounts,"departments":departments,"limit":20}),
    )
}
fn save_group(db: &Connection, c: &str, actor: &str, b: &Value) -> Result<Value> {
    let id = b
        .get("id")
        .filter(|v| !v.is_null())
        .map(|v| v.as_str().ok_or(BAD_GROUP))
        .transpose()?;
    let old = if let Some(id) = id {
        group(db, c, id)?.ok_or(BAD_GROUP)?
    } else {
        Value::Null
    };
    let prev = old["revision"].as_i64().unwrap_or(0);
    if b["revision"].as_i64() != Some(prev) {
        return Err(CHANGED);
    }
    let next = prev.checked_add(1).ok_or(BAD_GROUP)?;
    let enabled = b["is_active"].as_bool().ok_or(BAD_GROUP)?;
    let name = b["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| (1..=80).contains(&s.chars().count()) && !s.chars().any(char::is_control))
        .ok_or(BAD_GROUP)?;
    let deps = ids(&b["department_ids"], 1, 100, BAD_GROUP)?;
    let p = &b["permissions"];
    validate_permissions(p)?;
    for dep in &deps {
        let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1)",params![c,dep],|r|r.get(0)).map_err(internal)?;
        if !valid {
            return Err(BAD_GROUP);
        }
    }
    let duplicate: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM access_groups WHERE country_id=? AND name=? AND id<>?)",
            params![c, name, id.unwrap_or("")],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if duplicate {
        return Err((409, "duplicate_group"));
    }
    if id.is_none()
        && db
            .query_row(
                "SELECT COUNT(*) FROM access_groups WHERE country_id=?",
                [c],
                |r| r.get::<_, u32>(0),
            )
            .map_err(internal)?
            >= 20
    {
        return Err((409, "group_limit"));
    }
    let id = id
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    db.execute("INSERT INTO access_groups VALUES(?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET name=excluded.name,permissions=excluded.permissions,is_active=excluded.is_active,revision=excluded.revision",params![id,c,name,p.to_string(),enabled,next]).map_err(internal)?;
    db.execute(
        "DELETE FROM access_group_departments WHERE country_id=? AND group_id=?",
        params![c, id],
    )
    .map_err(internal)?;
    for dep in deps {
        db.execute(
            "INSERT INTO access_group_departments VALUES(?,?,?)",
            params![id, c, dep],
        )
        .map_err(internal)?;
    }
    let saved = group(db, c, &id)?.ok_or(CHANGED)?;
    audit(
        db,
        c,
        actor,
        &id,
        "group_save",
        json!({"before":old,"after":saved}),
    )?;
    Ok(saved)
}
fn save_members(db: &Connection, c: &str, actor: &str, b: &Value) -> Result<Value> {
    let id = b["account_id"].as_str().ok_or(BAD_MEMBERSHIP)?;
    let managed = b["managed"].as_bool().ok_or(BAD_MEMBERSHIP)?;
    let desired = ids(&b["group_ids"], 0, 20, BAD_MEMBERSHIP)?;
    let valid:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM country_grants g JOIN accounts a ON a.code=g.account_code WHERE g.country_id=? AND g.account_code=? AND g.role='supervisor' AND a.is_active=1)",params![c,id],|r|r.get(0)).map_err(internal)?;
    if !valid || !managed && !desired.is_empty() {
        return Err(BAD_MEMBERSHIP);
    }
    for gid in &desired {
        if group(db, c, gid)?.is_none() {
            return Err(BAD_MEMBERSHIP);
        }
    }
    let old = db
        .query_row(
            "SELECT managed,revision FROM access_policies WHERE country_id=? AND account_code=?",
            params![c, id],
            |r| Ok((r.get::<_, bool>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(internal)?
        .unwrap_or((false, 0));
    if b["revision"].as_i64() != Some(old.1) {
        return Err(CHANGED);
    }
    let next = old.1.checked_add(1).ok_or(BAD_MEMBERSHIP)?;
    let before=list(db,"SELECT group_id FROM access_memberships WHERE country_id=? AND account_code=? ORDER BY group_id",params![c,id],|r|r.get::<_,String>(0))?;
    db.execute("INSERT INTO access_policies VALUES(?,?,?,?) ON CONFLICT(account_code,country_id) DO UPDATE SET managed=excluded.managed,revision=excluded.revision",params![id,c,managed,next]).map_err(internal)?;
    db.execute(
        "DELETE FROM access_memberships WHERE country_id=? AND account_code=?",
        params![c, id],
    )
    .map_err(internal)?;
    for gid in &desired {
        db.execute(
            "INSERT INTO access_memberships VALUES(?,?,?)",
            params![id, c, gid],
        )
        .map_err(internal)?;
    }
    let result = json!({"account_id":id,"managed":managed,"revision":next,"group_ids":desired});
    audit(
        db,
        c,
        actor,
        id,
        "membership_save",
        json!({"before":{"managed":old.0,"revision":old.1,"group_ids":before},"after":result}),
    )?;
    Ok(result)
}
pub fn handle(db: &Connection, s: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    if s.role != "admin" || s.department.is_some() {
        return Err((403, "forbidden"));
    }
    if op == "access_admin_get" {
        return snapshot(db, &s.country);
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let c = &s.country;
    let r = match op {
        "access_group_save" => save_group(&tx, c, actor, b)?,
        "access_membership_save" => save_members(&tx, c, actor, b)?,
        "access_group_delete" => {
            let id = b["id"].as_str().ok_or(BAD_GROUP)?;
            let old = group(&tx, c, id)?.ok_or(CHANGED)?;
            if b["revision"].as_i64() != old["revision"].as_i64() {
                return Err(CHANGED);
            }
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM access_memberships WHERE country_id=? AND group_id=?)",params![c,id],|r|r.get::<_,bool>(0)).map_err(internal)? {return Err((409,"group_in_use"));}
            tx.execute(
                "DELETE FROM access_groups WHERE country_id=? AND id=?",
                params![c, id],
            )
            .map_err(internal)?;
            audit(&tx, c, actor, id, "group_delete", old)?;
            Value::Null
        }
        _ => return Err((404, "unsupported_action")),
    };
    tx.commit().map_err(internal)?;
    Ok(json!({"success":true,"result":r}))
}

pub fn restrict_catalog(
    db: &Connection,
    s: &Scope,
    actor: &str,
    w: &mut Value,
) -> Result<Option<String>> {
    if !is_managed(db, s, actor)? {
        return Ok(None);
    }
    use std::collections::HashSet;
    let mut rights = HashMap::<String, HashSet<String>>::new();
    let mut dep_names = HashMap::new();
    let mut daily = Vec::new();
    if let Some(depts) = w["departments"].as_array_mut() {
        for d in depts.iter() {
            let Some(id) = d["id"].as_str() else { continue };
            let visible: HashSet<_> = department_permissions(db, s, actor, id)?
                .into_keys()
                .collect();
            if visible.contains("daily") {
                daily.push(id.to_owned());
            }
            if !visible.is_empty() {
                dep_names.insert(
                    id.to_owned(),
                    d["name_zh"].as_str().unwrap_or_default().to_owned(),
                );
                rights.insert(id.to_owned(), visible);
            }
        }
        depts.retain(|d| d["id"].as_str().is_some_and(|id| rights.contains_key(id)));
    }
    let sees = |dept: &str, rs: &[&str]| {
        rights
            .get(dept)
            .is_some_and(|p| rs.iter().any(|r| p.contains(*r)))
    };
    let equipment_rights = [
        "daily",
        "maintenance",
        "crane_daily",
        "crane_monthly",
        "crane_settings",
        "equipment",
        "assignment",
        "daily_settings",
        "maintenance_settings",
    ];
    if let Some(groups) = w["groups"].as_array_mut() {
        groups.retain(|g| {
            g["department_id"]
                .as_str()
                .is_some_and(|d| sees(d, &equipment_rights))
        });
    }
    let mut equipment = HashMap::new();
    if let Some(eqs) = w["equipment"].as_array_mut() {
        eqs.retain(|e| {
            let (Some(id), Some(dept)) = (e["id"].as_str(), e["department_id"].as_str()) else {
                return false;
            };
            if !sees(dept, &equipment_rights) {
                return false;
            }
            equipment.insert(id.to_owned(), dept.to_owned());
            true
        });
    }
    let form_rights = |kind: &str| {
        if kind == "daily" {
            ["daily", "daily_settings", "assignment"]
        } else {
            ["maintenance", "maintenance_settings", "assignment"]
        }
    };
    let mut assigned = HashSet::new();
    if let Some(rows) = w["assignments"].as_array_mut() {
        rows.retain(|a| {
            let (Some(id), Some(kind), Some(form)) = (
                a["equipment_id"].as_str(),
                a["kind"].as_str(),
                a["form_id"].as_str(),
            ) else {
                return false;
            };
            if !equipment
                .get(id)
                .is_some_and(|d| sees(d, &form_rights(kind)))
            {
                return false;
            }
            assigned.insert(form.to_owned());
            true
        });
    }
    if let Some(forms) = w["forms"].as_array_mut() {
        forms.retain(|f| {
            if f["id"].as_str().is_some_and(|id| assigned.contains(id)) {
                return true;
            }
            let Some(name) = f["department"].as_str().filter(|s| !s.is_empty()) else {
                return false;
            };
            let settings = if f["kind"] == "daily" {
                "daily_settings"
            } else {
                "maintenance_settings"
            };
            dep_names
                .iter()
                .any(|(dept, candidate)| candidate == name && sees(dept, &[settings, "assignment"]))
        });
    }
    Ok(Some(json!(daily).to_string()))
}
