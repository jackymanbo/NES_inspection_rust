use super::{conflict, date, hash, string, timestamp, Result, Source};
use chrono::Datelike;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) const TABLES: &[&str] = &["crane_monthly_templates", "crane_inspection_records"];
fn ordinal(row: &Value) -> Option<u64> {
    row["id"]
        .as_u64()
        .or_else(|| row["id"].as_str()?.parse().ok())
}
fn items(v: &Value) -> Result<&Vec<Value>> {
    let entries = v
        .as_array()
        .filter(|e| (1..=200).contains(&e.len()))
        .ok_or("invalid crane monthly item snapshot")?;
    for (i, row) in entries.iter().enumerate() {
        if ordinal(row) != Some((i + 1) as u64) {
            return Err("invalid crane item ordinal".into());
        }
        string(&row["name"], "zh")?;
        string(&row["standard"], "zh")?;
        if !row["reference_photo_id"].is_null() {
            let id = string(row, "reference_photo_id")?;
            if Uuid::parse_str(id)
                .map_err(|_| "invalid crane photo ID")?
                .to_string()
                != id
            {
                return Err("noncanonical crane photo ID".into());
            }
        }
    }
    Ok(entries)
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
    let dept = source.target(db, "departments", string(row, "department_id")?)?;
    let equipment = source.target(db, "equipment", string(row, "equipment_id")?)?;
    let current_dept = db
        .query_row(
            "SELECT department_id FROM equipment WHERE id=? AND country_id=?",
            params![equipment, source.country],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    let current_dept =
        current_dept.ok_or("crane equipment mapping is outside the source country")?;
    if table == "crane_monthly_templates" && current_dept != dept {
        return Err("crane equipment and department mapping do not agree".into());
    }
    // A record owns the department saved by the source, not the equipment's current department.
    if table == "crane_inspection_records"
        && !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM departments WHERE id=? AND country_id=?)",
            params![dept, source.country],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err("crane record department mapping is outside the source country".into());
    }
    let editor = source.account(db, string(row, "updated_by")?)?;
    let id = Uuid::parse_str(string(row, "id")?)
        .map_err(|_| "invalid crane ID")?
        .to_string();
    if !seen.insert((table.to_string(), id.clone())) {
        return Err("duplicate source row".into());
    }
    let digest = hash(&serde_json::to_vec(&(row, &dept, &equipment, &editor))?);
    if source.known_row(db, table, &id, &digest)? {
        return Ok(false);
    }
    timestamp(row, "updated_at")?;
    let revision = row["revision"]
        .as_i64()
        .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
        .ok_or("invalid crane revision")?;
    if table == "crane_monthly_templates" {
        let snapshot = items(&row["items"])?;
        db.execute(
            "INSERT INTO crane_templates VALUES(?,?,?,?)",
            params![
                equipment,
                source.country,
                serde_json::to_string(snapshot)?,
                revision
            ],
        )
        .map_err(|e| conflict(e, "crane monthly template"))?;
        source.track_row(db, table, &id, &equipment, &digest)?;
        db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![json!({"updated_at":row["updated_at"],"updated_by":editor}).to_string(),source.country,table,id])?;
        return Ok(true);
    }
    let kind = string(row, "kind")?;
    let monthly = match kind {
        "daily" => false,
        "monthly" => true,
        _ => return Err("invalid crane inspection kind".into()),
    };
    let day = date(row, "inspection_date", false)?;
    let period = date(row, "period_date", monthly)?;
    if (monthly && (period.year(), period.month()) != (day.year(), day.month()))
        || (!monthly && period != day)
    {
        return Err("crane date and period disagree".into());
    }
    let completed = row["completed"]
        .as_bool()
        .ok_or("invalid crane completion flag")?;
    if !row["confirmed_at"].is_null() {
        timestamp(row, "confirmed_at")?;
        if !completed {
            return Err("confirmed crane record is not complete".into());
        }
        string(row, "supervisor_name")?;
    }
    let expected = if monthly {
        items(&row["template_snapshot"])?.len()
    } else {
        6
    };
    if !row["equipment_snapshot"].is_object() || !row["details"].is_object() {
        return Err("missing crane equipment snapshot or details".into());
    }
    let results = row["results"]
        .as_array()
        .filter(|a| a.len() == expected)
        .ok_or("crane results do not match snapshot")?;
    for (i, result) in results.iter().enumerate() {
        let value = result["value"].as_str().ok_or("invalid crane mark")?;
        if ordinal(result) != Some((i + 1) as u64)
            || completed && value.is_empty()
            || (if monthly {
                !matches!(value, "" | "X" | "\u{394}" | "\u{2714}" | "\u{2500}")
            } else {
                !matches!(value, "" | "\u{2c7}" | "\u{d7}")
            })
        {
            return Err("invalid crane result".into());
        }
    }
    let template_revision = row["template_revision"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or("invalid crane template revision")?;
    let inspector = string(row, "inspector_name")?;
    let mut body = json!({"id":id,"country_code":source.country,"department_id":dept,"equipment_id":equipment,"kind":kind,
      "period_date":period.to_string(),"inspection_date":day.to_string(),"inspector_name":inspector,"revision":revision,"template_revision":template_revision,
      "completed":completed,"updated_by":editor});
    for key in [
        "equipment_snapshot",
        "details",
        "results",
        "template_snapshot",
        "leader_name",
        "supervisor_name",
        "updated_at",
        "confirmed_at",
    ] {
        body[key] = row[key].clone();
    }
    db.execute(
        "INSERT INTO crane_records VALUES(?,?,?,?,?,?,?,?)",
        params![
            id,
            source.country,
            dept,
            equipment,
            kind,
            period.to_string(),
            revision,
            body.to_string()
        ],
    )
    .map_err(|e| conflict(e, "crane inspection record"))?;
    source.track_row(db, table, &id, &id, &digest)?;
    Ok(true)
}
