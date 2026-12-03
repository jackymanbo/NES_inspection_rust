use super::{conflict, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    const TABLE: &str = "maintenance_records";
    if string(row, "country_code")? != source.country {
        return Err("row belongs to another country".into());
    }
    let id = Uuid::parse_str(string(row, "id")?)
        .map_err(|_| "invalid maintenance record ID")?
        .to_string();
    if !seen.insert((TABLE.into(), id.clone())) {
        return Err("duplicate source row".into());
    }
    let equipment = source.target(db, "equipment", string(row, "equipment_id")?)?;
    let form = source.target(db, "forms", string(row, "form_id")?)?;
    let creator = source.account(db, string(row, "created_by")?)?;
    let updater = source.account(db, string(row, "updated_by")?)?;
    let digest = hash(&serde_json::to_vec(&(
        row, &equipment, &form, &creator, &updater,
    ))?);
    if source.known_row(db, TABLE, &id, &digest)? {
        return Ok(false);
    }
    let status = string(row, "status")?;
    if !matches!(status, "draft" | "confirmed") {
        return Err("invalid maintenance status".into());
    }
    for field in ["created_at", "updated_at"] {
        timestamp(row, field)?;
    }
    if status == "confirmed" {
        timestamp(row, "confirmed_at")?;
    } else if !row["confirmed_at"].is_null() {
        return Err("draft maintenance has a confirmation timestamp".into());
    }
    let year = row["year"]
        .as_i64()
        .filter(|y| (2000..=2100).contains(y))
        .ok_or("invalid maintenance year")?;
    let rows = row["rows"]
        .as_array()
        .filter(|v| (1..=500).contains(&v.len()))
        .ok_or("invalid maintenance rows")?;
    let mut pinned = BTreeMap::new();
    for entry in rows {
        let index = entry["item_index"]
            .as_u64()
            .filter(|i| *i < 500)
            .ok_or("invalid maintenance item index")? as usize;
        let item = &entry["item"];
        if !item.is_object() || !item["name"].is_object() {
            return Err("invalid maintenance item snapshot".into());
        }
        if pinned.insert(index, item).is_some_and(|old| old != item) {
            return Err("conflicting maintenance item snapshots".into());
        }
        if !matches!(string(entry, "cycle_code")?, "W" | "M" | "Q" | "Y" | "E") {
            return Err("invalid maintenance cycle".into());
        }
        string(entry, "cycle_text")?;
        let mut dates = [""; 3];
        for (i, field) in ["planned_start", "planned_end", "completed_date"]
            .iter()
            .enumerate()
        {
            dates[i] = entry[field]
                .as_str()
                .ok_or_else(|| format!("invalid {field}"))?;
            if !dates[i].is_empty() {
                let d = chrono::NaiveDate::parse_from_str(dates[i], "%Y-%m-%d")
                    .map_err(|_| format!("invalid {field}"))?;
                if d.to_string() != dates[i] {
                    return Err(format!("invalid {field}").into());
                }
            }
        }
        let [start, end, done] = dates;
        if (!start.is_empty() && start[..4].parse::<i64>()? != year)
            || (!start.is_empty() && !end.is_empty() && start > end)
            || (status == "confirmed" && (start.is_empty() || end.is_empty() || done.is_empty()))
        {
            return Err("invalid maintenance schedule".into());
        }
    }
    if !db.query_row("SELECT EXISTS(SELECT 1 FROM equipment WHERE id=?1 AND country_id=?3) AND EXISTS(SELECT 1 FROM forms WHERE id=?2 AND country_id=?3 AND kind='maintenance')",params![equipment,form,source.country],|r|r.get::<_,bool>(0))? { return Err("mapped equipment or maintenance form not in destination country".into()); }
    let mut items = vec![Value::Null; pinned.keys().last().copied().unwrap_or(0) + 1];
    for (index, item) in pinned {
        items[index] = item.clone();
    }
    let form_name = string(row, "form_name")?;
    let version = format!(
        "legacy-{}",
        hash(&serde_json::to_vec(&(&items, form_name))?)
    );
    let doc = json!({"id":form,"kind":"maintenance","form_name":form_name,"updated_at":version,"items":items});
    db.execute("INSERT INTO form_versions(form_id,version,body,is_current) VALUES(?,?,?,0) ON CONFLICT(form_id,version) DO NOTHING",params![form,version,doc.to_string()])?;
    let body = json!({"id":id,"country_code":source.country,"equipment_id":equipment,"form_id":form,"form_updated_at":version,
        "form_name":form_name,"year":year,"rows":rows,"performer_name":string(row,"performer_name")?,"status":status,
        "created_by":creator,"updated_by":updater,"created_at":row["created_at"],"updated_at":row["updated_at"],"confirmed_at":row["confirmed_at"]});
    db.execute("INSERT INTO maintenance_records(id,country_id,equipment_id,form_id,form_version,year,status,created_by,updated_at,payload) VALUES(?,?,?,?,?,?,?,?,?,?)",
        params![id,source.country,equipment,form,version,year,status,creator,string(row,"updated_at")?,body.to_string()]).map_err(|e|conflict(e,"maintenance record"))?;
    source.track_row(db, TABLE, &id, &id, &digest)?;
    Ok(true)
}
