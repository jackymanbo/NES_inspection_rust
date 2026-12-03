use crate::{access::Scope, internal, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
use uuid::Uuid;

const CORRUPT: (u16, &str) = (409, "photo_export_unreadable");
const LIMIT: (u16, &str) = (413, "photo_export_too_large");
const MAX_TOTAL: usize = 24 * 1024 * 1024;
const MAX_FILE: u64 = 2_000_000;
const MAX_FILES: usize = 500;

pub(crate) fn action(
    db: &Connection,
    root: &Path,
    scope: &Scope,
    actor: &str,
    cmd: &str,
    body: &Value,
) -> Result<Value> {
    if scope.role != "admin" || scope.department.is_some() {
        return Err((403, "forbidden"));
    }
    if cmd == "admin_reference_photo_export_departments" {
        let mut stmt=db.prepare("SELECT id,body FROM departments WHERE country_id=? ORDER BY json_extract(body,'$.sort_order'),json_extract(body,'$.name_zh'),id").map_err(internal)?;
        let mut rows = stmt.query([&scope.country]).map_err(internal)?;
        let mut departments = Vec::new();
        while let Some(row) = rows.next().map_err(internal)? {
            let id = row.get::<_, String>(0).map_err(internal)?;
            let doc: Value = serde_json::from_str(&row.get::<_, String>(1).map_err(internal)?)
                .map_err(internal)?;
            departments.push(json!({"id":id,"name_zh":doc["name_zh"],"name_en":doc["name_en"],"name_es":doc["name_es"],"name_vi":doc["name_vi"]}));
        }
        return Ok(json!({"departments":departments}));
    }
    let selection = body["department_id"]
        .as_str()
        .filter(|s| s.len() <= 128)
        .ok_or((400, "invalid_photo_export_department"))?;
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    if !matches!(selection, "" | "__unassigned__")
        && !tx
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM departments WHERE country_id=? AND id=?)",
                params![scope.country, selection],
                |r| r.get::<_, bool>(0),
            )
            .map_err(internal)?
    {
        return Err((400, "invalid_photo_export_department"));
    }
    let mut files = Vec::new();
    let mut total = 0;
    crate::backup::require_kind(root, true).map_err(|_| CORRUPT)?;
    {
        let mut stmt = tx
            .prepare(include_str!("photo-export.sql"))
            .map_err(internal)?;
        let mut rows = stmt
            .query(params![scope.country, selection, MAX_FILES + 1])
            .map_err(internal)?;
        while let Some(row) = rows.next().map_err(internal)? {
            if files.len() >= MAX_FILES {
                return Err(LIMIT);
            }
            let kind = row.get::<_, String>(0).map_err(internal)?;
            let id = row.get::<_, String>(1).map_err(internal)?;
            let mime = row.get::<_, String>(2).map_err(internal)?;
            let departments: Value =
                serde_json::from_str(&row.get::<_, String>(7).map_err(internal)?)
                    .map_err(internal)?;
            if !matches!(
                kind.as_str(),
                "form" | "crane" | "environment" | "legacy-form"
            ) || !Uuid::parse_str(&id).is_ok_and(|uuid| uuid.to_string() == id)
            {
                return Err(CORRUPT);
            }
            let extension = match mime.as_str() {
                "image/png" => "png",
                "image/jpeg" => "jpg",
                "image/webp" => "webp",
                _ => return Err(CORRUPT),
            };
            let path = root.join(format!("{kind}-{id}"));
            crate::backup::require_kind(&path, false).map_err(|_| CORRUPT)?;
            let mut bytes = Vec::new();
            File::open(path)
                .map_err(|_| CORRUPT)?
                .take(MAX_FILE + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| CORRUPT)?;
            let size = bytes.len();
            let sha = format!("{:x}", Sha256::digest(&bytes));
            if size as u64 > MAX_FILE
                || !crate::image_signature(&mime, &bytes)
                || row
                    .get::<_, Option<usize>>(5)
                    .map_err(internal)?
                    .is_some_and(|s| s != size)
                || row
                    .get::<_, Option<String>>(6)
                    .map_err(internal)?
                    .is_some_and(|s| s != sha)
            {
                return Err(CORRUPT);
            }
            total += size;
            if total > MAX_TOTAL {
                return Err(LIMIT);
            }
            files.push(json!({"photo_id":id,"source":kind,"archive_path":format!("photos/{kind}/{id}.{extension}"),"mime":mime,"size_bytes":size,"sha256":sha,"department_ids":departments,"original_name":row.get::<_,Option<String>>(3).map_err(internal)?,"created_at":row.get::<_,Option<String>>(4).map_err(internal)?,"base64":STANDARD.encode(bytes)}));
        }
    }
    if !files.is_empty() {
        crate::manufacturing::audit(
            &tx,
            &scope.country,
            actor,
            "reference_photo_export",
            selection,
            &Value::Null,
            &json!({"photo_count":files.len(),"size_bytes":total}),
        )?;
    }
    tx.commit().map_err(internal)?;
    Ok(
        json!({"format":"nes-reference-photo-export-v1","country_code":scope.country,"department_id":selection,"exported_at":chrono::Utc::now().to_rfc3339(),"files":files}),
    )
}
