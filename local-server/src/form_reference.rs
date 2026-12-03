use crate::{
    access::{resource_permissions, Scope},
    internal, photo, reference_file, text, Result,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const DENIED: (u16, &str) = (403, "forbidden");
const INVALID: (u16, &str) = (400, "invalid_photo");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        14..=crate::SCHEMA_VERSION => return Ok(()),
        13 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/014_form_reference.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 14)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}
fn id(value: &Value) -> Result<Uuid> {
    value
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok().filter(|v| v.to_string() == s))
        .ok_or(INVALID)
}
fn path(root: &Path, key: Uuid) -> PathBuf {
    root.join(format!("form-{key}"))
}
fn current(db: &Connection, s: &Scope, form: &str) -> Result<(String, Value)> {
    let (kind,raw)=db.query_row("SELECT f.kind,v.body FROM forms f JOIN form_versions v ON v.form_id=f.id AND v.is_current=1 WHERE f.id=? AND f.country_id=?",params![form,s.country],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(internal)?.ok_or(DENIED)?;
    Ok((kind, serde_json::from_str(&raw).map_err(internal)?))
}
fn settings(
    db: &Connection,
    s: &Scope,
    actor: &str,
    kind: &str,
    form: &Value,
    idx: usize,
) -> Result<bool> {
    if !matches!(s.role.as_str(), "admin" | "supervisor") {
        return Ok(false);
    }
    let name = form["department"].as_str().unwrap_or_default();
    if name.is_empty() {
        return Ok(s.role == "admin");
    }
    let mut q=db.prepare("SELECT id FROM departments WHERE country_id=? AND json_extract(body,'$.name_zh')=? AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1 LIMIT 2").map_err(internal)?;
    let rows = q
        .query_map(params![s.country, name], |r| r.get::<_, String>(0))
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    if rows.len() != 1 {
        return Ok(false);
    }
    let resource = if kind == "maintenance" {
        "maintenance_settings"
    } else {
        "daily_settings"
    };
    Ok(resource_permissions(db, s, actor, &rows[0], resource, true)?[idx])
}
fn field_view(db: &Connection, s: &Scope, actor: &str, dept: &str, kind: &str) -> Result<bool> {
    if kind == "daily" {
        if let Some(rights) = crate::access_groups::effective(db, s, actor, dept, "daily")? {
            return Ok(rights[0]);
        }
        // Consistent with the existing daily record workspace (home department restricts it).
        return Ok(s.department.as_deref().is_none_or(|home| home == dept));
    }
    Ok(resource_permissions(db, s, actor, dept, "maintenance", false)?[0])
}
fn assigned_view(db: &Connection, s: &Scope, actor: &str, form: &str, kind: &str) -> Result<bool> {
    let mut q=db.prepare("SELECT DISTINCT e.department_id FROM assignments a JOIN equipment e ON e.id=a.equipment_id WHERE a.country_id=? AND a.form_id=? AND nullif(json_extract(e.body,'$.archived_at'),'') IS NULL").map_err(internal)?;
    for dept in q
        .query_map(params![s.country, form], |r| r.get::<_, String>(0))
        .map_err(internal)?
    {
        if field_view(db, s, actor, &dept.map_err(internal)?, kind)? {
            return Ok(true);
        }
    }
    Ok(false)
}
fn record_view(
    db: &Connection,
    s: &Scope,
    actor: &str,
    form: &str,
    record: &str,
    kind: &str,
    key: &str,
) -> Result<bool> {
    let sql=match kind {
        "daily"=>"SELECT r.owning_department_id FROM records r WHERE r.id=?1 AND r.country_id=?2 AND r.form_id=?3 AND (r.is_draft=0 OR r.actor=?4) AND EXISTS(SELECT 1 FROM record_answers a WHERE a.record_id=r.id AND json_extract(a.item,'$.reference_photo_id')=?5)",
        "maintenance"=>"SELECT r.owning_department_id FROM maintenance_records r WHERE r.id=?1 AND r.country_id=?2 AND r.form_id=?3 AND EXISTS(SELECT 1 FROM json_each(r.payload,'$.rows') a WHERE json_extract(a.value,'$.item.reference_photo_id')=?5)",
        _=>return Err(INVALID),
    };
    let dept: Option<String> = db
        .query_row(sql, params![record, s.country, form, actor, key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(internal)?;
    match dept {
        Some(d) => field_view(db, s, actor, &d, kind),
        None => Ok(false),
    }
}
pub fn may_attach(
    db: &Connection,
    s: &Scope,
    actor: &str,
    form: &str,
    key: &Value,
) -> Result<bool> {
    let key = id(key)?.to_string();
    db.query_row("SELECT EXISTS(SELECT 1 FROM form_reference_photos WHERE id=? AND country_id=? AND form_id=? AND uploader=?)",params![key,s.country,form,actor],|r|r.get(0)).map_err(internal)
}
pub fn handle(
    db: &Connection,
    root: &Path,
    s: &Scope,
    actor: &str,
    op: &str,
    b: &Value,
) -> Result<Value> {
    let form = text(b, "form_id")?;
    if op == "reference_photo_upload" {
        let (kind, doc) = current(db, s, form)?;
        if !settings(db, s, actor, &kind, &doc, 2)? {
            return Err(DENIED);
        }
        let (mime, bytes) = photo(text(b, "photo")?)?.ok_or(INVALID)?;
        let key = Uuid::new_v4();
        let tx =
            Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
        reference_file::store(&path(root, key), &bytes, || {
            tx.execute("INSERT INTO form_reference_photos(id,country_id,form_id,uploader,mime) VALUES(?,?,?,?,?)",params![key.to_string(),s.country,form,actor,mime]).map_err(internal)?;
            tx.commit().map_err(internal)
        })?;
        return Ok(json!({"photo":{"id":key.to_string()}}));
    }
    let key = id(&b["photo_id"])?;
    let canonical = key.to_string();
    let (mime, owner, kind, legacy): (String,String,String,bool) = db.query_row(
        "SELECT p.mime,p.uploader,f.kind,0 FROM form_reference_photos p JOIN forms f ON f.id=p.form_id AND f.country_id=p.country_id WHERE p.id=?1 AND p.country_id=?2 AND p.form_id=?3
         UNION ALL
         SELECT p.mime,p.uploader,f.kind,1 FROM legacy_form_photo_objects p JOIN forms f ON f.id=?3 AND f.country_id=p.country_id WHERE p.id=?1 AND p.country_id=?2",
        params![canonical,s.country,form], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(internal)?.ok_or(DENIED)?;
    let allowed = if let Some(rec) = b["record_id"].as_str() {
        record_view(db, s, actor, form, rec, &kind, &canonical)?
    } else {
        let (_, doc) = current(db, s, form)?;
        let referenced = doc["items"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|item| item["reference_photo_id"] == canonical);
        (referenced
            && (settings(db, s, actor, &kind, &doc, 0)?
                || assigned_view(db, s, actor, form, &kind)?))
            || (!legacy
                && owner == actor
                && b["preview"] == true
                && settings(db, s, actor, &kind, &doc, 2)?)
    };
    if !allowed {
        return Err(DENIED);
    }
    let file = if legacy {
        root.join(format!("legacy-form-{key}"))
    } else {
        path(root, key)
    };
    let url = reference_file::inline(&file, &mime)?;
    Ok(json!({"photo":{"id":canonical,"url":url}}))
}
