use super::{conflict, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) const TABLE: &str = "manufacturing_plants";

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    const INVALID: (u16, &str) = (400, "invalid legacy plant name or scope");
    let country = source.country;
    if string(row, "country_code")? != country {
        return Err("row belongs to another country".into());
    }
    let old = string(row, "id")?;
    if Uuid::parse_str(old)?.to_string() != old {
        return Err("noncanonical plant row ID".into());
    }
    let code = string(row, "plant_code")?;
    if code.len() > 24
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b"_-".contains(&b))
    {
        return Err("invalid legacy plant code".into());
    }
    if !seen.insert((TABLE.to_string(), old.to_string()))
        || !seen.insert(("plant-code-slot".to_string(), code.to_string()))
    {
        return Err("duplicate legacy plant row or code".into());
    }
    let name = crate::manufacturing::translations(&row["plant_name"], 100, 300, INVALID)
        .map_err(|e| e.1)?;
    if name["zh"].as_str().is_none_or(str::is_empty) {
        return Err(INVALID.1.into());
    }
    let scope = crate::manufacturing::translations(&row["plant_scope"], 300, 300, INVALID)
        .map_err(|e| e.1)?;
    let active = row["is_active"]
        .as_bool()
        .ok_or("invalid plant enabled flag")?;
    let order = row["sort_order"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or("invalid plant sort order")?;
    let rev = row["revision"]
        .as_i64()
        .filter(|v| (1..=i64::from(i32::MAX)).contains(v))
        .ok_or("invalid plant revision")?;
    let actor = if row["updated_by"].is_null() {
        None
    } else {
        Some(source.account(db, string(row, "updated_by")?)?)
    };
    timestamp(row, "updated_at")?;
    let mut mapped = Vec::new();
    let mut found = BTreeSet::new();
    for key in row["department_ids"]
        .as_array()
        .filter(|a| a.len() <= 100)
        .ok_or("invalid plant departments")?
    {
        let dep = source.target(
            db,
            "departments",
            key.as_str().ok_or("invalid plant department reference")?,
        )?;
        let eligible:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE id=? AND country_id=? AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1)",params![dep,country],|r|r.get(0))?;
        if !eligible || !found.insert(dep.clone()) {
            return Err("duplicate or out-of-scope plant department".into());
        }
        mapped.push(dep);
    }
    let digest = hash(&serde_json::to_vec(&(row, &mapped, &actor))?);
    if source.known_row(db, TABLE, old, &digest)? {
        return Ok(false);
    }
    let existing=db.query_row("SELECT id,name,scope,is_active,sort_order,revision FROM manufacturing_plants WHERE country_id=? AND code=?",params![country,code],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?,r.get::<_,i64>(4)?,r.get::<_,i64>(5)?))).optional()?;
    let target = if let Some((id, saved_name, saved_scope, enabled, order0, rev0)) = existing {
        let name0 = serde_json::from_str::<Value>(&saved_name)?;
        let scope0 = serde_json::from_str::<Value>(&saved_scope)?;
        let unchanged_seed = rev0 == 1
            && enabled
            && crate::manufacturing::defaults().iter().any(|base| {
                base["country"] == country
                    && base["code"] == code
                    && base["name"] == name0
                    && base["scope"] == scope0
                    && base["order"] == order0
            });
        let has_history:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM manufacturing_audit WHERE country_id=?1 AND entity_id=?2) OR EXISTS(SELECT 1 FROM legacy_import_rows WHERE source_country=?1 AND source_table=?3 AND mapped_key=?2)",params![country,id,TABLE],|r|r.get(0))?;
        if !unchanged_seed || has_history {
            return Err("existing or conflicting plant; destination was not overwritten".into());
        }
        db.execute("UPDATE manufacturing_plants SET name=?2,scope=?3,is_active=?4,sort_order=?5,revision=?6,updated_at=?7 WHERE id=?1",params![id,name.to_string(),scope.to_string(),active,order,rev,string(row,"updated_at")?])?;
        id
    } else {
        db.execute("INSERT INTO manufacturing_plants(id,country_id,code,name,scope,is_active,sort_order,revision,updated_at) VALUES(?,?,?,?,?,?,?,?,?)",params![old,country,code,name.to_string(),scope.to_string(),active,order,rev,string(row,"updated_at")?]).map_err(|e|conflict(e,"plant"))?;
        old.to_string()
    };
    let depts = mapped.iter().map(String::as_str).collect::<Vec<_>>();
    crate::manufacturing::map_departments(db, country, &target, &depts).map_err(|e| e.1)?;
    source.track_row(db, TABLE, old, &target, &digest)?;
    db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![json!({"updated_by":actor,"updated_at":row["updated_at"],"source_plant_code":code}).to_string(),country,TABLE,old])?;
    Ok(true)
}
