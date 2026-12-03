use crate::{access::Scope, internal, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

const BAD_DEPARTMENT: (u16, &str) = (400, "invalid_department");
const BAD_PLANT: (u16, &str) = (400, "invalid_plant");
const CHANGED: (u16, &str) = (409, "record_changed");
const LANGUAGES: [&str; 4] = ["zh", "en", "es", "vi"];

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        17..=crate::SCHEMA_VERSION => return Ok(()),
        16 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/017_manufacturing.sql"))
        .map_err(internal)?;
    for seed in defaults() {
        let country = seed["country"].as_str().ok_or(BAD_PLANT)?;
        let code = seed["code"].as_str().ok_or(BAD_PLANT)?;
        let id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO manufacturing_plants(id,country_id,code,name,scope,is_active,sort_order) VALUES(?,?,?,?,?,1,?)",params![id,country,code,seed["name"].to_string(),seed["scope"].to_string(),seed["order"].as_i64()]).map_err(internal)?;
        let depts = departments(&tx, country, None)?;
        let ids = depts
            .iter()
            .filter(|d| {
                seed["departments"]
                    .as_array()
                    .is_some_and(|names| names.contains(&d["name_zh"]))
            })
            .filter_map(|d| d["id"].as_str())
            .collect::<Vec<_>>();
        map_departments(&tx, country, &id, &ids)?;
    }
    tx.pragma_update(None, "user_version", 17)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub(crate) fn defaults() -> &'static [Value] {
    static PRESET: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    PRESET.get_or_init(|| {
        serde_json::from_str(include_str!("manufacturing_defaults.json"))
            .expect("embedded manufacturing defaults")
    })
}

fn departments(db: &Connection, country: &str, department: Option<&str>) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT id,body FROM departments WHERE country_id=?1 AND (?2 IS NULL OR id=?2) AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1 ORDER BY coalesce(json_extract(body,'$.sort_order'),0),json_extract(body,'$.name_zh'),id").map_err(internal)?;
    let rows = stmt
        .query_map(params![country, department], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(internal)?;
    rows.map(|row|{
        let (id,raw)=row.map_err(internal)?;
        let d:Value=serde_json::from_str(&raw).map_err(internal)?;
        Ok(json!({"id":id,"name_zh":d["name_zh"],"name_en":d["name_en"],"name_es":d["name_es"],"name_vi":d["name_vi"],"is_active":d["is_active"].as_bool().unwrap_or(true)}))
    }).collect()
}

fn plants(db: &Connection, scope: &Scope, inactive: bool, id: Option<&str>) -> Result<Vec<Value>> {
    plant_rows(db, scope, inactive, id, None)
}
fn plant_rows(
    db: &Connection,
    scope: &Scope,
    inactive: bool,
    id: Option<&str>,
    dashboard_departments: Option<&std::collections::HashSet<String>>,
) -> Result<Vec<Value>> {
    let depts: HashMap<_, _> = departments(
        db,
        &scope.country,
        if dashboard_departments.is_some() {
            None
        } else {
            scope.department.as_deref()
        },
    )?
    .into_iter()
    .filter(|d| {
        dashboard_departments
            .is_none_or(|allowed| d["id"].as_str().is_some_and(|id| allowed.contains(id)))
    })
    .map(|d| (d["id"].as_str().unwrap_or_default().to_owned(), d))
    .collect();
    let mut stmt=db.prepare("SELECT id,code,name,scope,is_active,sort_order,revision,updated_at FROM manufacturing_plants WHERE country_id=?1 AND (?2 OR is_active=1) AND (?3 IS NULL OR id=?3) ORDER BY sort_order,code").map_err(internal)?;
    let mut map=db.prepare("SELECT department_id FROM manufacturing_plant_departments WHERE country_id=? AND plant_id=? ORDER BY position").map_err(internal)?;
    let mut rows = stmt
        .query(params![scope.country, inactive, id])
        .map_err(internal)?;
    let mut result = Vec::new();
    while let Some(row) = rows.next().map_err(internal)? {
        let id: String = row.get(0).map_err(internal)?;
        let ids = map
            .query_map(params![scope.country, id], |r| r.get::<_, String>(0))
            .map_err(internal)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(internal)?;
        let visible = ids
            .iter()
            .filter_map(|k| depts.get(k))
            .filter(|d| inactive || d["is_active"] == true)
            .collect::<Vec<_>>();
        if (scope.department.is_some() || dashboard_departments.is_some()) && visible.is_empty() {
            continue;
        }
        let name: Value =
            serde_json::from_str(&row.get::<_, String>(2).map_err(internal)?).map_err(internal)?;
        let about: Value =
            serde_json::from_str(&row.get::<_, String>(3).map_err(internal)?).map_err(internal)?;
        result.push(json!({"id":id,"country_code":scope.country,"plant_code":row.get::<_,String>(1).map_err(internal)?,"plant_name":name,"plant_scope":about,"is_active":row.get::<_,bool>(4).map_err(internal)?,"sort_order":row.get::<_,i64>(5).map_err(internal)?,"revision":row.get::<_,i64>(6).map_err(internal)?,"updated_at":row.get::<_,String>(7).map_err(internal)?,"department_ids":visible.iter().map(|d|&d["id"]).collect::<Vec<_>>(),"departments":visible}));
    }
    Ok(result)
}

pub fn dashboard_plants(db: &Connection, s: &Scope, actor: &str) -> Result<Value> {
    if s.role == "admin" && s.department.is_none() {
        return Ok(json!({"plants":plants(db,s,false,None)?}));
    }
    let mut allowed = HashSet::new();
    for d in departments(db, &s.country, None)? {
        let Some(id) = d["id"].as_str() else {
            continue;
        };
        let [cadre, _, _, _] = crate::cadre::rights(db, s, actor, id, "cadre")?;
        let [env, _, _, _] =
            crate::access::resource_permissions(db, s, actor, id, "environment", false)?;
        let [fire, _, _, _] = crate::fire::permissions(db, s, actor, id)?;
        let [scale, _, _] = crate::scale::permissions(db, s, actor, id)?;
        if cadre || env || fire || scale {
            allowed.insert(id.to_owned());
        }
    }
    Ok(json!({"plants":plant_rows(db,s,false,None,Some(&allowed))?}))
}

pub fn action(db: &Connection, s: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    if op == "plants_list" {
        return Ok(
            json!({"plants":plants(db,s,s.role=="admin" && s.department.is_none() && b["include_inactive"]==true,None)?}),
        );
    }
    if s.role != "admin" || s.department.is_some() {
        return Err((403, "forbidden"));
    }
    if op == "manufacturing_departments_list" {
        return Ok(json!({"departments":departments(db,&s.country,None)?}));
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let result = match op {
        "manufacturing_departments_save" => toggle(&tx, &s.country, actor, &b["changes"]),
        "manufacturing_department_create" => create(&tx, &s.country, actor, &b["names"]),
        "plant_save" => save_plant(&tx, s, actor, &b["plant"]),
        _ => Err((400, "invalid_action")),
    }?;
    tx.commit().map_err(internal)?;
    Ok(result)
}

pub(crate) fn audit(
    db: &Connection,
    country: &str,
    actor: &str,
    op: &str,
    id: &str,
    before: &Value,
    after: &Value,
) -> Result<()> {
    db.execute("INSERT INTO manufacturing_audit(country_id,actor,operation,entity_id,before_body,after_body) VALUES(?,?,?,?,?,?)",params![country,actor,op,id,before.to_string(),after.to_string()]).map_err(internal)?;
    Ok(())
}

fn toggle(db: &Connection, country: &str, actor: &str, changes: &Value) -> Result<Value> {
    let invalid = (400, "invalid_changes");
    let mut seen = HashSet::new();
    let mut changed = 0;
    for c in changes
        .as_array()
        .filter(|a| a.len() <= 100)
        .ok_or(invalid)?
    {
        let id = c["id"]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 128)
            .ok_or(invalid)?;
        let enabled = c["enabled"].as_bool().ok_or(invalid)?;
        let previous = c["previous"].as_bool().ok_or(invalid)?;
        if !seen.insert(id) {
            return Err(invalid);
        }
        let (name,current):(String,bool)=db.query_row("SELECT json_extract(body,'$.name_zh'),coalesce(json_extract(body,'$.is_active'),1) FROM departments WHERE id=? AND country_id=? AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1",params![id,country],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or(BAD_DEPARTMENT)?;
        if current != previous {
            return Err(CHANGED);
        }
        if current != enabled {
            db.execute("UPDATE departments SET body=json_set(body,'$.is_active',json(?)) WHERE id=? AND country_id=?",params![if enabled {"true"} else {"false"},id,country]).map_err(internal)?;
            audit(
                db,
                country,
                actor,
                "department_toggle",
                id,
                &json!({"name_zh":name,"is_active":current}),
                &json!({"name_zh":name,"is_active":enabled}),
            )?;
            changed += 1;
        }
    }
    Ok(json!({"success":true,"changed":changed}))
}

pub(crate) fn translations(
    v: &Value,
    zh_max: usize,
    other_max: usize,
    error: (u16, &'static str),
) -> Result<Value> {
    let mut result = serde_json::Map::new();
    for (lang, name) in v.as_object().ok_or(error)? {
        let name = name.as_str().ok_or(error)?.trim();
        if !LANGUAGES.contains(&lang.as_str())
            || name.chars().count() > if lang == "zh" { zh_max } else { other_max }
            || name
                .chars()
                .any(|c| c.is_control() || matches!(c, '<' | '>'))
        {
            return Err(error);
        }
        result.insert(lang.clone(), json!(name));
    }
    Ok(Value::Object(result))
}

fn create(db: &Connection, country: &str, actor: &str, names: &Value) -> Result<Value> {
    let invalid = (400, "invalid_name");
    let normalized = names["zh"]
        .as_str()
        .ok_or(invalid)?
        .nfkc()
        .collect::<String>();
    let zh = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    let zh = match zh.as_str() {
        "光篩全檢包裝組" => "光學全檢包裝組",
        "清洗防鏽組" => "清洗防銹組",
        name => name,
    };
    let mut named = names.clone();
    named["zh"] = json!(zh);
    let named = translations(&named, 100, 200, invalid)?;
    if zh.is_empty() {
        return Err(invalid);
    }
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND json_extract(body,'$.name_zh')=?)",params![country,zh],|r|r.get(0)).map_err(internal)?;
    if exists {
        return Err((400, "duplicate_department"));
    }
    let uuid = Uuid::new_v4();
    let id = uuid.to_string();
    let doc = json!({"id":id,"code":format!("mfg_{}",uuid.simple()),"name_zh":zh,"name_en":named["en"],"name_es":named["es"],"name_vi":named["vi"],"is_active":true,"in_equipment_directory":true});
    db.execute(
        "INSERT INTO departments VALUES(?,?,?)",
        params![id, country, doc.to_string()],
    )
    .map_err(internal)?;
    audit(
        db,
        country,
        actor,
        "department_create",
        &id,
        &Value::Null,
        &doc,
    )?;
    Ok(json!({"success":true,"id":id,"department":doc}))
}

pub(crate) fn map_departments(
    db: &Connection,
    country: &str,
    id: &str,
    ids: &[&str],
) -> Result<()> {
    db.execute(
        "DELETE FROM manufacturing_plant_departments WHERE country_id=? AND plant_id=?",
        params![country, id],
    )
    .map_err(internal)?;
    for (pos, dep) in ids.iter().enumerate() {
        db.execute(
            "INSERT INTO manufacturing_plant_departments VALUES(?,?,?,?)",
            params![id, dep, country, pos],
        )
        .map_err(internal)?;
    }
    Ok(())
}

fn save_plant(db: &Connection, s: &Scope, actor: &str, p: &Value) -> Result<Value> {
    let country = &s.country;
    let name = translations(&p["plant_name"], 100, 300, BAD_PLANT)?;
    let about = translations(&p["plant_scope"], 300, 300, BAD_PLANT)?;
    let code = p["plant_code"]
        .as_str()
        .filter(|v| v.len() <= 96)
        .ok_or(BAD_PLANT)?
        .nfkc()
        .collect::<String>()
        .trim()
        .to_ascii_uppercase();
    if name["zh"].as_str().unwrap_or_default().is_empty()
        || !(1..=24).contains(&code.len())
        || !code
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
    {
        return Err(BAD_PLANT);
    }
    let enabled = p["is_active"].as_bool().ok_or(BAD_PLANT)?;
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    let mut lookup=db.prepare("SELECT EXISTS(SELECT 1 FROM departments WHERE id=? AND country_id=? AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1)").map_err(internal)?;
    for d in p["department_ids"]
        .as_array()
        .filter(|a| a.len() <= 100)
        .ok_or(BAD_DEPARTMENT)?
    {
        let dep = d.as_str().ok_or(BAD_DEPARTMENT)?;
        if !seen.insert(dep)
            || !lookup
                .query_row(params![dep, country], |r| r.get::<_, bool>(0))
                .map_err(internal)?
        {
            return Err(BAD_DEPARTMENT);
        }
        ids.push(dep);
    }
    let (id, before, revision) = if p["id"].is_null() {
        if !p["revision"].is_null() {
            return Err(BAD_PLANT);
        }
        (Uuid::new_v4().to_string(), Value::Null, 1)
    } else {
        let id = p["id"].as_str().ok_or(BAD_PLANT)?;
        let before = plants(db, s, true, Some(id))?.pop().ok_or(BAD_PLANT)?;
        let revision = before["revision"].as_i64().ok_or(BAD_PLANT)?;
        if p["revision"].as_i64() != Some(revision) {
            return Err(CHANGED);
        }
        (
            id.to_owned(),
            before,
            revision.checked_add(1).ok_or(BAD_PLANT)?,
        )
    };
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM manufacturing_plants WHERE country_id=? AND code=? AND id<>?)",params![country,code,id],|r|r.get(0)).map_err(internal)?;
    if exists {
        return Err((400, "duplicate_plant"));
    }
    if before.is_null() {
        db.execute("INSERT INTO manufacturing_plants(id,country_id,code,name,scope,is_active,sort_order) SELECT ?,?,?,?,?,?,COALESCE(MAX(sort_order),0)+10 FROM manufacturing_plants WHERE country_id=?",params![id,country,code,name.to_string(),about.to_string(),enabled,country]).map_err(internal)?;
    } else {
        db.execute("UPDATE manufacturing_plants SET code=?,name=?,scope=?,is_active=?,revision=?,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE country_id=? AND id=?",params![code,name.to_string(),about.to_string(),enabled,revision,country,id]).map_err(internal)?;
    }
    map_departments(db, country, &id, &ids)?;
    let after = plants(db, s, true, Some(&id))?.pop().ok_or(BAD_PLANT)?;
    audit(
        db,
        country,
        actor,
        if before.is_null() {
            "plant_create"
        } else {
            "plant_update"
        },
        &id,
        &before,
        &after,
    )?;
    Ok(json!({"success":true,"id":id,"revision":revision}))
}
