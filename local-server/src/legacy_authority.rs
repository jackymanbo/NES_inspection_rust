use super::{conflict, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) const TABLES: &[&str] = &[
    "operator_accounts",
    "operator_account_country_access",
    "access_groups",
    "account_access_policies",
    "access_group_members",
];
fn role(row: &Value) -> Result<&str> {
    let r = string(row, "role")?;
    if !matches!(r, "operator" | "supervisor" | "admin") {
        return Err("invalid legacy account role".into());
    }
    Ok(r)
}
fn uuid(row: &Value, field: &str) -> Result<String> {
    let key = string(row, field)?;
    let id = Uuid::parse_str(key)
        .map_err(|_| format!("invalid {field}"))?
        .to_string();
    if key != id {
        return Err(format!("noncanonical {field}").into());
    }
    Ok(id)
}
fn department(source: &Source<'_>, db: &Connection, id: &str) -> Result<String> {
    let dept = source.target(db, "departments", id)?;
    let exists = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=?)",
        params![source.country, dept],
        |r| r.get::<_, bool>(0),
    )?;
    if !exists {
        return Err("mapped authority department is not in the destination country".into());
    }
    Ok(dept)
}
fn structural_dept(
    source: &Source<'_>,
    db: &Connection,
    row: &Value,
    r: &str,
    allow_null: bool,
) -> Result<Option<String>> {
    if row["department_id"].is_null() && r == "admin" && allow_null {
        return Ok(None);
    }
    Ok(Some(department(source, db, string(row, "department_id")?)?))
}
fn revision(row: &Value) -> Result<i64> {
    row["revision"]
        .as_i64()
        .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
        .ok_or_else(|| "invalid legacy authority revision".into())
}
fn bool_field(row: &Value, n: &str) -> Result<bool> {
    row[n]
        .as_bool()
        .ok_or_else(|| format!("invalid {n}").into())
}

pub(super) fn imported_code(db: &Connection, old: &str) -> Result<Option<String>> {
    let mut q=db.prepare("SELECT mapped_key FROM legacy_import_rows WHERE source_table='operator_accounts' AND source_key=? LIMIT 2")?;
    let keys = q
        .query_map([old], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    match keys.as_slice() {
        [] => Ok(None),
        [key] => Ok(Some(key.clone())),
        _ => Err("ambiguous legacy account identity".into()),
    }
}
fn require_inactive(db: &Connection, code: &str) -> Result<()> {
    let active = db.query_row("SELECT is_active FROM accounts WHERE code=?", [code], |r| {
        r.get::<_, bool>(0)
    })?;
    if active {
        return Err("disable the imported account before changing its authority offline".into());
    }
    Ok(())
}
fn owned(db: &Connection, old: &str) -> Result<String> {
    imported_code(db,old)?.ok_or_else(||"authority import requires a locally imported account, not a link to a pre-existing account".into())
}
fn seen_row(seen: &mut BTreeSet<(String, String)>, table: &str, key: &str) -> Result<()> {
    if seen.insert((table.to_string(), key.to_string())) {
        Ok(())
    } else {
        Err("duplicate source row".into())
    }
}
fn track(
    source: &Source<'_>,
    db: &Connection,
    table: &str,
    key: &str,
    target: &str,
    digest: &str,
    detail: Value,
) -> Result<()> {
    source.track_row(db, table, key, target, digest)?;
    db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![detail.to_string(),source.country,table,key])?;
    Ok(())
}
fn install_grant(
    db: &Connection,
    c: &str,
    code: &str,
    dept: &Option<String>,
    r: &str,
) -> Result<()> {
    db.execute(
        "INSERT INTO country_grants(account_code,country_id,department_id,role) VALUES(?,?,?,?)",
        params![code, c, dept, r],
    )
    .map_err(|e| conflict(e, "account country grant"))?;
    if r == "supervisor" {
        // Until explicit source policy or an administrative review, a new imported supervisor cannot fall back to broader role defaults.
        db.execute(
            "INSERT INTO access_policies(account_code,country_id,managed,revision) VALUES(?,?,1,0)",
            params![code, c],
        )?;
    }
    Ok(())
}
fn account(
    source: &Source<'_>,
    db: &Connection,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    const TABLE: &str = "operator_accounts";
    let old = uuid(row, "id")?;
    seen_row(seen, TABLE, &old)?;
    if ["password", "password_hash", "token", "session_token"]
        .iter()
        .any(|k| row.get(*k).is_some())
    {
        return Err("legacy account file must not contain credentials".into());
    }
    if source.map["accounts"].get(&old).is_some() {
        return Err(
            "omit the operator_accounts row when linking history to an existing account".into(),
        );
    }
    let source_code = string(row, "account_code")?;
    let code = match source.map["account_codes"].get(&old) {
        None => source_code,
        Some(v) => v.as_str().ok_or("invalid explicit account code")?,
    };
    if !crate::accounts::valid_account_code(code) {
        return Err("invalid local account code; provide an explicit account_codes alias".into());
    }
    let r = role(row)?;
    let dept = structural_dept(source, db, row, r, true)?;
    let enabled = bool_field(row, "is_active")?;
    timestamp(row, "created_at")?;
    let name = if row["full_name"].is_null() {
        ""
    } else {
        row["full_name"]
            .as_str()
            .filter(|s| s.chars().count() <= 100 && !s.chars().any(char::is_control))
            .ok_or("invalid account display name")?
    };
    let digest = hash(&serde_json::to_vec(&(row, code, &dept))?);
    if source.known_row(db, TABLE, &old, &digest)? {
        return Ok(false);
    }
    if imported_code(db, &old)?.is_some() {
        return Err("legacy account ID already has a different home country".into());
    }
    let exists = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE code=? COLLATE NOCASE)",
        [code],
        |r| r.get::<_, bool>(0),
    )?;
    if exists {
        return Err("local account code already exists; choose a unique alias (no existing account was changed)".into());
    }
    db.execute("INSERT INTO accounts(code,role,hash,is_active,auth_version,home_country,full_name,must_change_password) VALUES(?,?,?,0,1,?,?,1)",params![code,r,crate::accounts::LEGACY_NO_PASSWORD,source.country,name])?;
    install_grant(db, source.country, code, &dept, r)?;
    track(
        source,
        db,
        TABLE,
        &old,
        code,
        &digest,
        json!({"source_account_code":source_code,"source_active":enabled,"source_primary_lang":row["primary_lang"],"source_secondary_lang":row["secondary_lang"],"source_must_change_password":row["must_change_password"],"source_created_at":row["created_at"],"reset_required_at_import":true}),
    )?;
    Ok(true)
}

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    table: &str,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    if string(row, "country_code")? != source.country {
        return Err("row belongs to another country".into());
    }
    if table == "operator_accounts" {
        return account(source, db, row, seen);
    }
    let c = source.country;
    if table == "access_groups" {
        let id = uuid(row, "id")?;
        seen_row(seen, table, &id)?;
        let name = string(row, "name")?;
        if name.trim() != name || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err("invalid access group name".into());
        }
        let list = row["department_ids"]
            .as_array()
            .filter(|a| (1..=100).contains(&a.len()))
            .ok_or("invalid access group departments")?;
        let mut deps = BTreeSet::new();
        for d in list {
            let d = department(
                source,
                db,
                d.as_str().ok_or("invalid access group department")?,
            )?;
            if !deps.insert(d) {
                return Err("duplicate mapped access group department".into());
            }
        }
        crate::access_groups::validate_permissions(&row["permissions"]).map_err(|e| e.1)?;
        let rev = revision(row)?;
        let enabled = bool_field(row, "is_active")?;
        let actor = source.account(db, string(row, "updated_by")?)?;
        timestamp(row, "updated_at")?;
        let digest = hash(&serde_json::to_vec(&(row, &deps, &actor))?);
        if source.known_row(db, table, &id, &digest)? {
            return Ok(false);
        }
        let existing: i64 = db.query_row(
            "SELECT count(*) FROM access_groups WHERE country_id=?",
            [c],
            |r| r.get(0),
        )?;
        if existing >= 20 {
            return Err("destination access group limit reached".into());
        }
        db.execute(
            "INSERT INTO access_groups VALUES(?,?,?,?,?,?)",
            params![id, c, name, row["permissions"].to_string(), enabled, rev],
        )
        .map_err(|e| conflict(e, "access group"))?;
        for d in deps {
            db.execute(
                "INSERT INTO access_group_departments VALUES(?,?,?)",
                params![id, c, d],
            )?;
        }
        track(
            source,
            db,
            table,
            &id,
            &id,
            &digest,
            json!({"updated_at":row["updated_at"],"updated_by":actor}),
        )?;
        return Ok(true);
    }
    let old = uuid(row, "account_id")?;
    let code = owned(db, &old)?;
    let gid = if table == "access_group_members" {
        Some(uuid(row, "group_id")?)
    } else {
        None
    };
    let key = if let Some(gid) = &gid {
        json!([old, gid]).to_string()
    } else {
        old.clone()
    };
    seen_row(seen, table, &key)?;
    if table == "operator_account_country_access" {
        let r = role(row)?;
        let dept = structural_dept(source, db, row, r, false)?;
        timestamp(row, "created_at")?;
        let digest = hash(&serde_json::to_vec(&(row, &code, &dept))?);
        if source.known_row(db, table, &key, &digest)? {
            return Ok(false);
        }
        require_inactive(db, &code)?;
        let existing:Option<(Option<String>,String)>=db.query_row("SELECT department_id,role FROM country_grants WHERE country_id=? AND account_code=?",params![c,code],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        if let Some((prior, old_r)) = existing {
            let home: String = db.query_row(
                "SELECT home_country FROM accounts WHERE code=?",
                [&code],
                |r| r.get(0),
            )?;
            if home != c || prior != dept || old_r != r {
                return Err(
                    "conflicting legacy country grant; destination was not overwritten".into(),
                );
            }
        } else {
            install_grant(db, c, &code, &dept, r)?;
        }
        track(
            source,
            db,
            table,
            &key,
            &code,
            &digest,
            json!({"created_at":row["created_at"]}),
        )?;
        return Ok(true);
    }
    let target_role: Option<String> = db
        .query_row(
            "SELECT role FROM country_grants WHERE country_id=? AND account_code=?",
            params![c, code],
            |r| r.get(0),
        )
        .optional()?;
    if target_role.as_deref() != Some("supervisor") {
        return Err("legacy access policy requires a supervisor grant in the same country".into());
    }
    if table == "account_access_policies" {
        let managed = bool_field(row, "managed")?;
        let rev = revision(row)?;
        let actor = source.account(db, string(row, "updated_by")?)?;
        timestamp(row, "updated_at")?;
        let digest = hash(&serde_json::to_vec(&(row, &code, &actor))?);
        if source.known_row(db, table, &key, &digest)? {
            return Ok(false);
        }
        require_inactive(db, &code)?;
        let changed=db.execute("UPDATE access_policies SET managed=?,revision=? WHERE account_code=? AND country_id=? AND revision=0 AND managed=1",params![managed,rev,code,c])?;
        if changed != 1 {
            return Err(
                "existing access policy was reviewed or changed; destination was not overwritten"
                    .into(),
            );
        }
        track(
            source,
            db,
            table,
            &key,
            &code,
            &digest,
            json!({"updated_at":row["updated_at"],"updated_by":actor,"revision":rev}),
        )?;
    } else if let Some(gid) = gid {
        let digest = hash(&serde_json::to_vec(&(row, &code, &gid))?);
        if source.known_row(db, table, &key, &digest)? {
            return Ok(false);
        }
        require_inactive(db, &code)?;
        let saved:Option<i64>=db.query_row("SELECT p.revision FROM access_policies p JOIN legacy_import_rows l ON l.source_country=p.country_id AND l.source_table='account_access_policies' AND l.source_key=?1 AND l.mapped_key=p.account_code WHERE p.account_code=?2 AND p.country_id=?3 AND p.managed=1 AND p.revision=json_extract(l.source_detail,'$.revision')",params![old,code,c],|r|r.get(0)).optional()?;
        if saved.is_none() {
            return Err("membership requires an unchanged imported managed policy".into());
        }
        let imported:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM legacy_import_rows WHERE source_country=? AND source_table='access_groups' AND source_key=?)",params![c,gid],|r|r.get(0))?;
        if !imported {
            return Err("membership refers to an unimported access group".into());
        }
        db.execute(
            "INSERT INTO access_memberships VALUES(?,?,?)",
            params![code, c, gid],
        )
        .map_err(|e| conflict(e, "access group membership"))?;
        source.track_row(db, table, &key, &code, &digest)?;
    } else {
        return Err("unsupported authority source table".into());
    }
    Ok(true)
}
