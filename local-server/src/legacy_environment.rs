use super::{conflict, date, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) const TABLES: &[&str] = &[
    "environment_defaults",
    "environment_sources",
    "environment_templates",
    "environment_records",
];

fn array(value: &Value, allow_empty: bool) -> Result<&Vec<Value>> {
    let items = crate::environment::candidate_items(value).map_err(|e| e.1)?;
    if items.is_empty() && !allow_empty {
        return Err("empty environment item snapshot".into());
    }
    Ok(items)
}
fn source_key(value: &Value, name: &str) -> Result<Option<String>> {
    if value[name].is_null() {
        return Ok(None);
    }
    let key = string(value, name)?;
    if key.chars().count() > 240 {
        return Err("environment source key too long".into());
    }
    Ok(Some(key.into()))
}
fn load_source(db: &Connection, country: &str, dept: &str, key: &Option<String>) -> Result<Value> {
    let Some(key) = key else {
        return Ok(Value::Null);
    };
    let raw=db.query_row("SELECT payload FROM environment_sources WHERE country_id=? AND source_key=? AND (json_extract(payload,'$.layout.department_id') IS NULL OR json_extract(payload,'$.layout.department_id')=?)",params![country,key,dept],|r|r.get::<_,String>(0)).optional()?.ok_or("missing or out-of-scope environment source layout")?;
    Ok(serde_json::from_str(&raw)?)
}

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    table: &str,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    let country = source.country;
    if string(row, "country_code")? != country {
        return Err("row belongs to another country".into());
    }
    let old_dept = if matches!(table, "environment_templates" | "environment_records") {
        Some(string(row, "department_id")?)
    } else {
        None
    };
    let mut dept = old_dept
        .map(|d| source.target(db, "departments", d))
        .transpose()?;
    if table == "environment_sources" && !row["layout"]["department_id"].is_null() {
        dept = Some(source.target(db, "departments", string(&row["layout"], "department_id")?)?);
    }
    if let Some(id) = &dept {
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=?)",
            params![country, id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("mapped environment department not in destination country".into());
        }
    }
    let key = match table {
        "environment_defaults" => country.to_string(),
        "environment_sources" => {
            source_key(row, "source_key")?.ok_or("missing environment source_key")?
        }
        "environment_templates" => old_dept.ok_or("missing department")?.to_string(),
        _ => Uuid::parse_str(string(row, "id")?)
            .map_err(|_| "invalid environment record id")?
            .to_string(),
    };
    if !seen.insert((table.to_string(), key.clone())) {
        return Err("duplicate source row".into());
    }
    let editor = old_dept
        .map(|_| source.account(db, string(row, "updated_by")?))
        .transpose()?;
    let confirmed_by = if table == "environment_records" && !row["confirmed_by"].is_null() {
        Some(source.account(db, string(row, "confirmed_by")?)?)
    } else {
        None
    };
    let digest = hash(&serde_json::to_vec(&(row, &dept, &editor, &confirmed_by))?);
    if source.known_row(db, table, &key, &digest)? {
        return Ok(false);
    }
    let mut target = key.clone();
    match table {
        "environment_defaults" => {
            let items = array(&row["items"], false)?;
            let payload = json!({"items":items,"source_sheet":string(row,"source_sheet")?,"source_filename":string(row,"source_filename")?});
            db.execute(
                "INSERT INTO legacy_environment_defaults VALUES(?,?)",
                params![country, payload.to_string()],
            )
            .map_err(|e| conflict(e, "environment defaults"))?;
        }
        "environment_sources" => {
            let items = array(&row["items"], true)?;
            let mut layout = row["layout"].clone();
            if !layout.is_object() {
                return Err("invalid environment layout".into());
            }
            if dept.is_some() {
                layout["department_id"] = json!(dept);
            }
            for key in ["map", "logo"] {
                if !layout[key].is_null() {
                    let value = layout[key]
                        .as_str()
                        .ok_or("invalid embedded environment image")?;
                    if !value.is_empty() && value != "/cadre-logo.png" {
                        crate::photo(value).map_err(|e| e.1)?;
                    }
                }
            }
            let payload = json!({"country_code":country,"source_key":key,"source_filename":string(row,"source_filename")?,"items":items,"layout":layout});
            db.execute(
                "INSERT INTO environment_sources VALUES(?,?,?)",
                params![country, key, payload.to_string()],
            )
            .map_err(|e| conflict(e, "environment source"))?;
        }
        "environment_templates" | "environment_records" => {
            let dept = dept.as_deref().ok_or("missing environment department")?;
            timestamp(row, "updated_at")?;
            let revision = row["revision"]
                .as_i64()
                .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
                .ok_or("invalid environment revision")?;
            if !row["map_photo_id"].is_null() {
                let id = string(row, "map_photo_id")?;
                if Uuid::parse_str(id)
                    .map_err(|_| "invalid environment photo ID")?
                    .to_string()
                    != id
                {
                    return Err("noncanonical environment photo ID".into());
                }
            }
            let map_enabled = match row.get("source_map_enabled") {
                None => false,
                Some(v) => v.as_bool().ok_or("invalid source_map_enabled")?,
            };
            let mut payload = json!({"country_code":country,"department_id":dept,"revision":revision,"map_photo_id":row["map_photo_id"],"source_map_enabled":map_enabled,"updated_by":editor,"updated_at":row["updated_at"]});
            if table == "environment_templates" {
                let key = source_key(row, "source_key")?;
                load_source(db, country, dept, &key)?;
                payload["source_key"] = json!(key);
                payload["items"] = json!(array(&row["items"], true)?);
                db.execute(
                    "INSERT INTO environment_templates VALUES(?,?,?,?)",
                    params![country, dept, revision, payload.to_string()],
                )
                .map_err(|e| conflict(e, "environment department template"))?;
                target = dept.to_string();
            } else {
                let items = array(&row["template_snapshot"], false)?;
                let results = row["results"]
                    .as_array()
                    .filter(|r| r.len() == items.len())
                    .ok_or("environment results do not match snapshot")?;
                for item in results {
                    if !matches!(item["value"].as_str(), Some("" | "O" | "△" | "N/A"))
                        || item["note"]
                            .as_str()
                            .is_none_or(|s| s.chars().count() > 2000)
                    {
                        return Err("invalid environment result".into());
                    }
                }
                if confirmed_by.is_some() {
                    timestamp(row, "confirmed_at")?;
                } else if !row["confirmed_at"].is_null() {
                    return Err("confirmed environment record has no signer".into());
                }
                let template_rev = row["template_revision"]
                    .as_i64()
                    .filter(|v| *v >= 0)
                    .ok_or("invalid environment template revision")?;
                let day = date(row, "inspection_date", false)?.to_string();
                let layout_key = source_key(row, "source_key_snapshot")?;
                let layout = load_source(db, country, dept, &layout_key)?;
                payload.as_object_mut().ok_or("invalid payload")?.extend(json!({"id":key,"inspection_date":day,"template_snapshot":items,"template_revision":template_rev,
                   "results":results,"inspector":string(row,"inspector")?,"confirmed_by":confirmed_by,"confirmed_at":row["confirmed_at"],
                   "supervisor_name":confirmed_by.unwrap_or_default(),"source_key_snapshot":layout_key,"source_snapshot":layout}).as_object().ok_or("invalid payload")?.clone());
                db.execute(
                    "INSERT INTO environment_records VALUES(?,?,?,?,?,?)",
                    params![key, country, dept, day, revision, payload.to_string()],
                )
                .map_err(|e| conflict(e, "environment record"))?;
            }
        }
        _ => return Err("unsupported environment source table".into()),
    }
    source.track_row(db, table, &key, &target, &digest)?;
    Ok(true)
}
