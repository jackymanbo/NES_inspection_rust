use crate::{access::Scope, internal, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use uuid::Uuid;

type Input<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub(crate) const PLAN_TABLE: &str = "preventive_maintenance_plans";
pub(crate) const RECORD_TABLE: &str = "preventive_maintenance_records";
pub(crate) const TABLES: &[&str] = &["audit_logs", "import_jobs", PLAN_TABLE, RECORD_TABLE];
const MAX_ROW: usize = 2 * 1024 * 1024;
const MAX_PAGE: usize = 3 * 1024 * 1024;

pub(crate) fn source_key(value: &Value) -> Input<String> {
    if let Some(n) = value.as_u64().filter(|n| *n > 0 && *n <= i64::MAX as u64) {
        return Ok(n.to_string());
    }
    let s = value.as_str().ok_or("invalid legacy history ID")?;
    if Uuid::parse_str(s).is_ok_and(|id| id.to_string() == s)
        || s.parse::<i64>().is_ok_and(|n| n > 0 && n.to_string() == s)
    {
        return Ok(s.to_string());
    }
    Err("invalid legacy history ID".into())
}

fn label(row: &Value, key: &str, max: usize) -> Input<()> {
    if row[key].as_str().is_some_and(|s| {
        !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
    }) {
        return Ok(());
    }
    Err(format!("invalid legacy history {key}").into())
}

pub(crate) fn clean_archive(value: &mut Value, excluded: &mut u32) -> Input<()> {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let key: String = k
                    .bytes()
                    .filter(u8::is_ascii_alphanumeric)
                    .map(|b| char::from(b.to_ascii_lowercase()))
                    .collect();
                if matches!(
                    key.as_str(),
                    "credential"
                        | "credentials"
                        | "password"
                        | "passwordhash"
                        | "newpassword"
                        | "currentpassword"
                        | "temporarypassword"
                        | "pin"
                        | "pinhash"
                        | "token"
                        | "sessiontoken"
                        | "sessionid"
                        | "authorization"
                        | "accesstoken"
                        | "refreshtoken"
                        | "apikey"
                        | "secret"
                        | "clientsecret"
                        | "servicekey"
                        | "servicerolekey"
                        | "cookie"
                        | "setcookie"
                ) && !v.is_null()
                {
                    return Err(
                        "legacy history contains a credential field; provide a sanitized export"
                            .into(),
                    );
                }
                clean_archive(v, excluded)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                clean_archive(item, excluded)?;
            }
        }
        Value::String(s) => {
            let s = s.trim_start();
            if s.as_bytes()
                .get(..11)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"data:image/"))
            {
                *value = Value::Null;
                *excluded += 1;
            } else if s
                .as_bytes()
                .get(..7)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"bearer "))
                || s.get(..8)
                    .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
                    && s.split_once('?').is_some_and(|(_, query)| {
                        query.split('&').any(|p| {
                            p.split_once('=').is_some_and(|(key, _)| {
                                ["token", "signature", "x-amz-signature", "x-goog-signature"]
                                    .iter()
                                    .any(|k| key.eq_ignore_ascii_case(k))
                            })
                        })
                    })
            {
                return Err("legacy history contains a credential or signed URL; provide a sanitized export".into());
            }
        }
        _ => (),
    }
    Ok(())
}

pub(crate) fn prepare(table: &str, row: &Value) -> Input<(String, u32)> {
    if table == "audit_logs" {
        label(row, "action", 128)?;
        label(row, "entity_type", 128)?;
    } else if table == "import_jobs" {
        label(row, "import_type", 128)?;
        if !row["source_filename"].is_null() {
            label(row, "source_filename", 200)?;
        }
        for k in ["row_count", "success_count", "error_count"] {
            if row[k]
                .as_i64()
                .is_none_or(|n| !(0..=i64::from(i32::MAX)).contains(&n))
            {
                return Err(format!("invalid legacy history {k}").into());
            }
        }
    }
    for key in ["created_at", "imported_at", "started_at", "finished_at"] {
        if !row[key].is_null() {
            chrono::DateTime::parse_from_rfc3339(
                row[key]
                    .as_str()
                    .ok_or("invalid legacy history timestamp")?,
            )
            .map_err(|_| "invalid legacy history timestamp")?;
        }
    }
    let mut content = row.clone();
    let mut excluded = 0;
    clean_archive(&mut content, &mut excluded)?;
    if matches!(table, PLAN_TABLE | RECORD_TABLE) && excluded != 0 {
        return Err("legacy maintenance archive contains embedded photos; provide a source without embedded files".into());
    }
    let doc = content.to_string();
    if doc.len() > MAX_ROW {
        return Err("legacy history row exceeds size limit".into());
    }
    Ok((doc, excluded))
}

pub(crate) fn list(db: &Connection, scope: &Scope, request: &Value) -> Result<Value> {
    if scope.role != "admin" || scope.department.is_some() {
        return Err((403, "forbidden"));
    }
    const BAD: (u16, &str) = (400, "invalid_history_page");
    let table = request["table"]
        .as_str()
        .filter(|t| TABLES.contains(t))
        .ok_or(BAD)?;
    let after = match request.get("after") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_i64().filter(|n| *n >= 0).ok_or(BAD)?,
    };
    let limit = match request.get("limit") {
        None => 50,
        Some(v) => v.as_i64().filter(|n| (1..=100).contains(n)).ok_or(BAD)?,
    };
    let mut stmt = db.prepare("SELECT seq,source_key,source_actor,actor_code,body,excluded_photo_count FROM legacy_history WHERE country_id=? AND source_table=? AND seq>? ORDER BY seq LIMIT ?").map_err(internal)?;
    let mut rows = stmt
        .query(params![scope.country, table, after, limit + 1])
        .map_err(internal)?;
    let mut out = Vec::new();
    let mut bytes = 0;
    let mut last = None;
    let mut next_cursor = None;
    while let Some(row) = rows.next().map_err(internal)? {
        let body = row.get::<_, String>(4).map_err(internal)?;
        bytes += body.len() + 512;
        if out.len() as i64 >= limit || bytes > MAX_PAGE {
            next_cursor = last;
            break;
        }
        let data: Value = serde_json::from_str(&body).map_err(internal)?;
        last = Some(row.get::<_, i64>(0).map_err(internal)?);
        out.push(json!({"source_id":row.get::<_,String>(1).map_err(internal)?,"source_actor_id":row.get::<_,Option<String>>(2).map_err(internal)?,"local_account_code":row.get::<_,Option<String>>(3).map_err(internal)?,"excluded_photo_count":row.get::<_,i64>(5).map_err(internal)?,"record":data}));
    }
    Ok(json!({"rows":out,"next_cursor":next_cursor}))
}
