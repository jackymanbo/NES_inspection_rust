use super::{conflict, date, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

fn ordinal(row: &Value) -> Option<u64> {
    row["id"]
        .as_u64()
        .or_else(|| row["id"].as_str()?.parse::<u64>().ok())
}
fn items(value: &Value) -> Result<&[Value]> {
    let rows = value
        .as_array()
        .filter(|a| (1..=200).contains(&a.len()))
        .ok_or("missing or invalid cadre template snapshot")?;
    for (i, row) in rows.iter().enumerate() {
        if ordinal(row) != Some((i + 1) as u64)
            || !row["name"].is_object()
            || !row["standard"].is_object()
        {
            return Err("invalid cadre template item".into());
        }
        string(&row["name"], "zh")?;
        string(&row["standard"], "zh")?;
    }
    Ok(rows)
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
    let old_dept = string(row, "department_id")?;
    let dept = source.target(db, "departments", old_dept)?;
    let editor = source.account(db, string(row, "updated_by")?)?;
    let templates = table == "cadre_month_templates";
    let period = date(
        row,
        if templates {
            "month_date"
        } else {
            "inspection_date"
        },
        templates,
    )?;
    let source_key = if templates {
        json!([old_dept, period.to_string()]).to_string()
    } else {
        Uuid::parse_str(string(row, "id")?)
            .map_err(|_| "invalid cadre record ID")?
            .to_string()
    };
    if !seen.insert((table.to_string(), source_key.clone())) {
        return Err("duplicate source row".into());
    }
    let digest = hash(&serde_json::to_vec(&(row, &dept, &editor))?);
    if source.known_row(db, table, &source_key, &digest)? {
        return Ok(false);
    }
    let revision = row["revision"]
        .as_i64()
        .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
        .ok_or("invalid cadre revision")?;
    timestamp(row, "updated_at")?;
    if templates {
        let snapshot = items(&row["items"])?;
        let month = period.format("%Y-%m").to_string();
        db.execute("INSERT INTO cadre_templates(country_id,department_id,month,revision,items) VALUES(?,?,?,?,?)",params![source.country,dept,month,revision,serde_json::to_string(snapshot)?]).map_err(|e|conflict(e,"cadre monthly template"))?;
        let target = json!([dept, month]).to_string();
        source.track_row(db, table, &source_key, &target, &digest)?;
        db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![json!({"updated_at":row["updated_at"],"updated_by":editor}).to_string(),source.country,table,source_key])?;
    } else {
        let snapshot = items(&row["template_snapshot"])?;
        let results = row["results"]
            .as_array()
            .filter(|a| a.len() == snapshot.len())
            .ok_or("cadre result count does not match its historical snapshot")?;
        let duty = string(row, "duty_name")?;
        let reviewer = row["supervisor_name"]
            .as_str()
            .ok_or("invalid cadre supervisor name")?;
        let confirmed = !row["confirmed_at"].is_null();
        if confirmed {
            timestamp(row, "confirmed_at")?;
            if reviewer.trim().is_empty() {
                return Err("confirmed cadre record has no supervisor name".into());
            }
        }
        if duty.chars().count() > 100 || reviewer.chars().count() > 100 {
            return Err("invalid cadre staff name length".into());
        }
        for (i, result) in results.iter().enumerate() {
            let value = result["value"].as_str().ok_or("invalid cadre result")?;
            if ordinal(result) != ordinal(&snapshot[i])
                || !matches!(value, "" | "V" | "\u{2216}" | "\u{03a6}" | "N/A")
                || (confirmed && value.is_empty())
                || result["note"]
                    .as_str()
                    .is_none_or(|s| s.chars().count() > 2000)
            {
                return Err("invalid cadre result".into());
            }
        }
        let body = json!({"id":source_key,"country_code":source.country,"department_id":dept,"inspection_date":period.to_string(),"revision":revision,
          "template_snapshot":snapshot,"template_version":row["template_version"],"results":results,"duty_name":duty,"supervisor_name":reviewer,
          "updated_by":editor,"updated_at":row["updated_at"],"confirmed_at":row["confirmed_at"]});
        db.execute("INSERT INTO cadre_records(id,country_id,department_id,day,revision,payload) VALUES(?,?,?,?,?,?)",params![source_key,source.country,dept,period.to_string(),revision,body.to_string()]).map_err(|e|conflict(e,"cadre daily record"))?;
        source.track_row(db, table, &source_key, &source_key, &digest)?;
    }
    Ok(true)
}
