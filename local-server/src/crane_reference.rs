use crate::{access::Scope, crane, internal, photo, text, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const FORBIDDEN: (u16, &str) = (403, "forbidden");
const INVALID_PHOTO: (u16, &str) = (400, "invalid_photo");
const INVALID_TEMPLATE: (u16, &str) = (400, "invalid_template");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        9..=crate::SCHEMA_VERSION => return Ok(()),
        8 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/009_crane_reference.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 9)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}
fn photo_id(value: &Value) -> Result<Uuid> {
    value
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(INVALID_PHOTO)
}
fn photo_path(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(format!("crane-{id}"))
}
fn references(items: &Value, id: Uuid) -> bool {
    let id = id.to_string();
    items
        .as_array()
        .into_iter()
        .flatten()
        .any(|item| item["reference_photo_id"] == id)
}
fn metadata(
    db: &Connection,
    scope: &Scope,
    equipment: &str,
    id: Uuid,
) -> Result<Option<(String, String)>> {
    db.query_row(
        "SELECT mime,uploader FROM crane_photos WHERE id=? AND country_id=? AND equipment_id=?",
        params![id.to_string(), scope.country, equipment],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(internal)
}
fn imported_mime(db: &Connection, country: &str, id: Uuid) -> Result<Option<String>> {
    db.query_row(
        "SELECT mime FROM legacy_form_photo_objects WHERE country_id=? AND id=?",
        params![country, id.to_string()],
        |r| r.get(0),
    )
    .optional()
    .map_err(internal)
}
fn upload(
    db: &Connection,
    dir: &Path,
    scope: &Scope,
    actor: &str,
    equipment: &str,
    body: &Value,
) -> Result<Value> {
    let (mime, bytes) = photo(text(body, "photo")?)?.ok_or(INVALID_PHOTO)?;
    let id = Uuid::new_v4();
    let path = photo_path(dir, id);
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    crate::reference_file::store(&path, &bytes, || {
        tx.execute(
            "INSERT INTO crane_photos VALUES(?,?,?,?,?)",
            params![id.to_string(), scope.country, equipment, actor, mime],
        )
        .map_err(internal)?;
        tx.commit().map_err(internal)
    })?;
    Ok(json!({"photo":{"id":id.to_string()}}))
}

fn read_photo(
    db: &Connection,
    dir: &Path,
    scope: &Scope,
    actor: &str,
    equipment: &str,
    body: &Value,
) -> Result<Value> {
    let (items, may_preview) = if let Some(record) =
        body.get("crane_record_id").filter(|v| !v.is_null())
    {
        let record = record
            .as_str()
            .and_then(|r| Uuid::parse_str(r).ok())
            .ok_or(INVALID_PHOTO)?;
        let (department, snapshot): (String, Option<String>) = db.query_row(
            "SELECT department_id,json_extract(payload,'$.template_snapshot') FROM crane_records WHERE id=? AND country_id=? AND equipment_id=? AND kind='monthly'",
            params![record.to_string(),scope.country,equipment], |r| Ok((r.get(0)?,r.get(1)?)),
        ).optional().map_err(internal)?.ok_or(FORBIDDEN)?;
        if !crane::permissions(db, scope, actor, &department, "crane_monthly")?[0] {
            return Err(FORBIDDEN);
        }
        (
            serde_json::from_str(&snapshot.ok_or(FORBIDDEN)?).map_err(internal)?,
            false,
        )
    } else {
        let (department, _) = crane::equipment_details(db, scope, equipment)?;
        let [settings, create, edit, _] =
            crane::permissions(db, scope, actor, &department, "crane_settings")?;
        let monthly = crane::permissions(db, scope, actor, &department, "crane_monthly")?[0];
        if !(monthly || settings) {
            return Err(FORBIDDEN);
        }
        (
            crane::template(db, &scope.country, equipment)?["items"].take(),
            settings && (create || edit) && body["preview"] == true,
        )
    };
    let id = photo_id(&body["photo_id"])?;
    let referenced = references(&items, id);
    if !referenced && !may_preview {
        return Err(FORBIDDEN);
    }
    let (mime, file) = match metadata(db, scope, equipment, id)? {
        Some((mime, owner)) if referenced || may_preview && owner == actor => {
            (mime, photo_path(dir, id))
        }
        None if referenced => (
            imported_mime(db, &scope.country, id)?.ok_or(FORBIDDEN)?,
            dir.join(format!("legacy-form-{id}")),
        ),
        _ => return Err(FORBIDDEN),
    };
    let url = crate::reference_file::inline(&file, &mime)?;
    Ok(json!({"photo":{"id":id.to_string(),"url":url}}))
}

pub fn handle(
    db: &Connection,
    dir: &Path,
    scope: &Scope,
    actor: &str,
    cmd: &str,
    body: &Value,
) -> Result<Value> {
    let equipment = text(body, "equipment_id")?;
    if cmd == "crane_photo_get" {
        return read_photo(db, dir, scope, actor, equipment, body);
    }
    let (dept, _) = crane::equipment_details(db, scope, equipment)?;
    let [settings, create, edit, _] =
        crane::permissions(db, scope, actor, &dept, "crane_settings")?;
    if !settings {
        return Err(FORBIDDEN);
    }
    if cmd == "crane_template_get" {
        return Ok(json!({"template":crane::template(db,&scope.country,equipment)?}));
    }
    if cmd == "crane_photo_upload" {
        let current = crane::template(db, &scope.country, equipment)?;
        if !(if current.is_null() { create } else { edit }) {
            return Err(FORBIDDEN);
        }
        return upload(db, dir, scope, actor, equipment, body);
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let old = crane::template(&tx, &scope.country, equipment)?;
    let revision = old["revision"].as_i64().unwrap_or(0);
    if !(if old.is_null() { create } else { edit }) {
        return Err(FORBIDDEN);
    }
    if body["revision"].as_i64() != Some(revision) {
        return Err((409, "record_changed"));
    }
    let data = &body["items"];
    let items = data
        .as_array()
        .filter(|items| (1..=200).contains(&items.len()))
        .ok_or(INVALID_TEMPLATE)?;
    if data.to_string().len() > 1_000_000 {
        return Err(INVALID_TEMPLATE);
    }
    for (i, item) in items.iter().enumerate() {
        if item["id"].as_u64() != Some(i as u64 + 1)
            || item.as_object().ok_or(INVALID_TEMPLATE)?.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "id" | "name" | "standard" | "reference_photo_id"
                )
            })
        {
            return Err(INVALID_TEMPLATE);
        }
        for field in ["name", "standard"] {
            if item[field]["zh"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty())
                || item[field]
                    .as_object()
                    .ok_or(INVALID_TEMPLATE)?
                    .iter()
                    .any(|(k, v)| {
                        !matches!(k.as_str(), "zh" | "en" | "es" | "vi")
                            || v.as_str().is_none_or(|s| s.chars().count() > 3000)
                    })
            {
                return Err(INVALID_TEMPLATE);
            }
        }
        if !item["reference_photo_id"].is_null() {
            let id = photo_id(&item["reference_photo_id"])?;
            let kept_legacy =
                references(&old["items"], id) && imported_mime(&tx, &scope.country, id)?.is_some();
            if item["reference_photo_id"] != id.to_string()
                || !(kept_legacy
                    || metadata(&tx, scope, equipment, id)?.is_some_and(|(_, uploader)| {
                        uploader == actor || scope.role == "admin" || references(&old["items"], id)
                    }))
            {
                return Err(INVALID_PHOTO);
            }
        }
    }
    let revision = revision + 1;
    let saved = json!({"items":data,"revision":revision});
    tx.execute("INSERT INTO crane_templates VALUES(?,?,?,?) ON CONFLICT(equipment_id,country_id) DO UPDATE SET items=excluded.items,revision=excluded.revision",params![equipment,scope.country,data.to_string(),revision]).map_err(internal)?;
    tx.execute(
        "INSERT INTO crane_template_audit VALUES(?,?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?,?)",
        params![
            equipment,
            scope.country,
            revision,
            actor,
            (!old.is_null()).then(|| old.to_string()),
            saved.to_string()
        ],
    )
    .map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok(json!({"template":saved}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_snapshot_photo_scope_is_independent_of_current_equipment() -> Result<()> {
        const PHOTO: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII=";
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch("INSERT INTO accounts VALUES('admin','admin','unused'),('operator','operator','unused'),('supervisor','supervisor','unused');").map_err(internal)?;
        crate::init(&mut db)?;
        db.execute_batch("INSERT INTO departments VALUES('destination','TW','{}'); INSERT INTO departments VALUES('another','TW','{}'); INSERT INTO equipment SELECT 'crane-b',country_id,department_id,'B',body FROM equipment WHERE id='eq';").map_err(internal)?;
        db.execute(
            "UPDATE equipment SET body=json_set(body,'$.name_zh',?,'$.machine_no','A')",
            ["起重機"],
        )
        .map_err(internal)?;
        let admin = Scope {
            country: "TW".into(),
            department: None,
            role: "admin".into(),
        };
        let operator = |dept: &str| Scope {
            country: "TW".into(),
            department: Some(dept.into()),
            role: "operator".into(),
        };
        let dir = std::env::temp_dir();
        let id = handle(
            &db,
            &dir,
            &admin,
            "admin",
            "crane_photo_upload",
            &json!({"equipment_id":"eq","photo":PHOTO}),
        )?["photo"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        struct RemoveFixture(PathBuf);
        impl Drop for RemoveFixture {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _fixture = RemoveFixture(photo_path(&dir, Uuid::parse_str(&id).unwrap()));
        let items =
            json!([{"id":1,"name":{"zh":"test"},"standard":{"zh":"test"},"reference_photo_id":id}]);
        handle(
            &db,
            &dir,
            &admin,
            "admin",
            "crane_template_save",
            &json!({"equipment_id":"eq","revision":0,"items":items}),
        )?;
        let old_record = Uuid::new_v4().to_string();
        db.execute(
            "INSERT INTO crane_records VALUES(?,'TW','dept','eq','monthly','2024-02-01',1,?)",
            params![old_record, json!({"template_snapshot":items}).to_string()],
        )
        .map_err(internal)?;
        let current = json!({"equipment_id":"eq","photo_id":id});
        let historic = json!({"equipment_id":"eq","photo_id":id,"crane_record_id":old_record});
        let get = |scope: &Scope, body: &Value| {
            handle(&db, &dir, scope, "operator", "crane_photo_get", body)
        };
        assert_eq!(
            get(&operator("dept"), &historic)
                .expect("original department can read its recorded snapshot photo")["photo"]["url"],
            PHOTO
        );
        db.execute(
            "UPDATE equipment SET department_id='destination' WHERE id='eq'",
            [],
        )
        .map_err(internal)?;
        assert_eq!(
            get(&operator("dept"), &historic)
                .expect("original department can read its recorded snapshot photo")["photo"]["url"],
            PHOTO
        );
        assert_eq!(get(&operator("dept"), &current), Err(FORBIDDEN));
        assert_eq!(get(&operator("destination"), &historic), Err(FORBIDDEN));
        assert_eq!(
            get(&operator("destination"), &current)?["photo"]["url"],
            PHOTO
        );
        assert_eq!(get(&operator("another"), &historic), Err(FORBIDDEN));
        let mut wrong_equipment = historic.clone();
        wrong_equipment["equipment_id"] = json!("crane-b");
        assert_eq!(get(&operator("dept"), &wrong_equipment), Err(FORBIDDEN));
        let foreign = Scope {
            country: "VM".into(),
            ..admin
        };
        assert_eq!(get(&foreign, &historic), Err(FORBIDDEN));
        db.execute(
            "UPDATE equipment SET body=json_set(body,'$.archived_at','2024-03-01') WHERE id='eq'",
            [],
        )
        .map_err(internal)?;
        assert_eq!(
            get(&operator("dept"), &historic)
                .expect("original department can read its recorded snapshot photo")["photo"]["url"],
            PHOTO
        );
        Ok(())
    }
}
