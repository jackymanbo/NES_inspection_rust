use super::{conflict, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) const TABLES: &[&str] = &["navigation_settings"];

fn navigation_config(raw: &Value) -> Result<Value> {
    const INVALID: &str = "invalid legacy navigation configuration";
    let obj = raw.as_object().ok_or(INVALID)?;
    for (key, value) in obj {
        match key.as_str() {
            "sections" | "items" => (),
            "supervisorMenuOrderVersion" | "ehsMenuOrderVersion" if value == 1 => (),
            _ => return Err(INVALID.into()),
        }
    }
    let mut sections = raw["sections"].as_array().ok_or(INVALID)?.clone();
    let mut items = raw["items"]
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or(INVALID)?
        .clone();
    let defaults = crate::navigation::defaults();
    let mut keys = BTreeSet::new();
    for item in &items {
        let key = string(item, "key")?;
        if !keys.insert(key.to_owned()) {
            return Err("duplicate legacy navigation key".into());
        }
        if !defaults["items"]
            .as_array()
            .expect("embedded items")
            .iter()
            .any(|entry| entry["key"] == key)
        {
            return Err("unknown legacy navigation key".into());
        }
        if matches!(key, "board" | "navigation") && item["visible"] != true {
            return Err("legacy navigation hides a required entry".into());
        }
    }
    for section in defaults["sections"].as_array().expect("embedded sections") {
        if sections.len() < 8
            && !sections
                .iter()
                .any(|current| current["id"] == section["id"])
            && section["id"] == "custom_ehs"
        {
            sections.push(section.clone());
        }
    }
    for item in defaults["items"].as_array().expect("embedded items") {
        if !keys.contains(item["key"].as_str().expect("embedded key")) {
            let mut item = item.clone();
            if !sections
                .iter()
                .any(|section| section["id"] == item["section"])
            {
                item["section"] = json!("field");
            }
            items.push(item);
        }
    }
    let config = json!({"sections":sections,"items":items});
    crate::navigation::validate(&config).map_err(|_| INVALID)?;
    Ok(config)
}

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    let table = TABLES[0];
    let country = source.country;
    if string(row, "country_code")? != country {
        return Err("row belongs to another country".into());
    }
    if !seen.insert((table.to_string(), country.to_string())) {
        return Err("duplicate source row".into());
    }
    let actor = source.account(db, string(row, "updated_by")?)?;
    timestamp(row, "updated_at")?;
    let revision = row["revision"]
        .as_i64()
        .filter(|rev| (1..=i64::from(i32::MAX)).contains(rev))
        .ok_or("invalid legacy navigation revision")?;
    let config = navigation_config(&row["config"])?;
    let digest = hash(&serde_json::to_vec(&(row, &actor))?);
    if source.known_row(db, table, country, &digest)? {
        return Ok(false);
    }
    db.execute(
        "INSERT INTO navigation_settings(country_id,config,revision,updated_by,updated_at) VALUES(?,?,?,?,?)",
        params![country, config.to_string(), revision, actor, string(row, "updated_at")?],
    ).map_err(|e| conflict(e, "navigation settings"))?;
    source.track_row(db, table, country, country, &digest)?;
    Ok(true)
}
