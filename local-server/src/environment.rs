use crate::{
    access::{resource_permissions, Scope},
    internal,
    receipt::Receipt,
    text, Result,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::HashSet;
use uuid::Uuid;

const INVALID: (u16, &str) = (400, "invalid_environment");
const FORBIDDEN: (u16, &str) = (403, "forbidden");
const STALE: (u16, &str) = (409, "record_changed");
const FIELDS: [&str; 6] = [
    "area",
    "content",
    "frequency",
    "cleaning_time",
    "responsible",
    "note",
];

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        10..=crate::SCHEMA_VERSION => return Ok(()),
        9 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/010_environment.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 10)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}
fn decode(data: &str) -> Result<Value> {
    serde_json::from_str(data).map_err(internal)
}
fn read(db: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Value> {
    let item = db
        .query_row(sql, params, |r| r.get::<_, String>(0))
        .optional()
        .map_err(internal)?;
    item.map(|v| decode(&v))
        .transpose()
        .map(|v| v.unwrap_or_default())
}
fn revision(v: &Value) -> i64 {
    v["revision"].as_i64().unwrap_or(0)
}
fn stamp(db: &Connection) -> Result<String> {
    db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })
    .map_err(internal)
}
fn match_date(db: &Connection, d: &str) -> Result<bool> {
    Ok(d.len() == 10
        && d.starts_with("20")
        && db
            .query_row("SELECT coalesce(date(?1)=?1,0)", [d], |r| {
                r.get::<_, bool>(0)
            })
            .map_err(internal)?)
}
fn source(db: &Connection, country: &str, dept: &str, key: &Value) -> Result<Value> {
    if let Some(key) = key.as_str() {
        read(
            db,
            "SELECT payload FROM environment_sources WHERE country_id=? AND source_key=? AND (json_extract(payload,'$.layout.department_id') IS NULL OR json_extract(payload,'$.layout.department_id')=?)",
            params![country, key, dept],
        )
    } else {
        Ok(Value::Null)
    }
}
fn template(db: &Connection, country: &str, dept: &str) -> Result<Value> {
    read(
        db,
        "SELECT payload FROM environment_templates WHERE country_id=? AND department_id=?",
        params![country, dept],
    )
}
fn record(db: &Connection, country: &str, dept: &str, day: &str) -> Result<Value> {
    read(
        db,
        "SELECT payload FROM environment_records WHERE country_id=? AND department_id=? AND day=?",
        params![country, dept, day],
    )
}
fn qualified(record: &Value, strict: bool) -> bool {
    let Some(items) = record["template_snapshot"].as_array() else {
        return false;
    };
    !items.is_empty()
        && record["results"].as_array().is_some_and(|a| {
            a.len() == items.len()
                && a.iter().all(|v| match v["value"].as_str() {
                    Some("O" | "N/A") => true,
                    Some("△") => !strict,
                    _ => false,
                })
        })
}
fn list(db: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Value>> {
    let mut statement = db.prepare(sql).map_err(internal)?;
    let rows = statement
        .query_map(args, |r| r.get::<_, String>(0))
        .map_err(internal)?;
    rows.map(|r| decode(&r.map_err(internal)?)).collect()
}
pub(crate) fn candidate_items(value: &Value) -> Result<&Vec<Value>> {
    let items = value.as_array().filter(|a| a.len() <= 200).ok_or(INVALID)?;
    let mut ids = HashSet::new();
    for it in items {
        let id = it["id"]
            .as_str()
            .filter(|s| !s.is_empty() && s.chars().count() <= 80)
            .ok_or(INVALID)?;
        if !ids.insert(id)
            || it["area_no"]
                .as_str()
                .is_none_or(|s| s.chars().count() > 40)
        {
            return Err(INVALID);
        }
        for field in FIELDS {
            let labels = it[field].as_object().ok_or(INVALID)?;
            if labels.iter().any(|(k, v)| {
                !matches!(k.as_str(), "zh" | "en" | "es" | "vi")
                    || v.as_str().is_none_or(|s| s.chars().count() > 2000)
            }) {
                return Err(INVALID);
            }
            if field == "area"
                && !labels
                    .values()
                    .any(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()))
            {
                return Err(INVALID);
            }
        }
    }
    Ok(items)
}

pub fn handle(db: &Connection, scope: &Scope, actor: &str, cmd: &str, b: &Value) -> Result<Value> {
    let c = scope.country.as_str();
    let d = text(b, "department_id")?;
    let settings =
        cmd == "environment_template_save" || cmd == "environment_get" && b["settings"] == true;
    let [view, create, edit, approve] = resource_permissions(
        db,
        scope,
        actor,
        d,
        if settings {
            "environment_settings"
        } else {
            "environment"
        },
        settings,
    )?;
    if !view {
        return Err(FORBIDDEN);
    }
    if cmd == "environment_weekly" {
        let month = text(b, "month")?;
        let from = format!("{month}-01");
        if !match_date(db, &from)? {
            return Err((400, "invalid_date"));
        }
        let records=list(db,"SELECT payload FROM environment_records WHERE country_id=?1 AND department_id=?2 AND day>=?3 AND day<date(?3,'+1 month') ORDER BY day",params![c,d,from])?;
        return Ok(
            json!({"records":records.iter().map(|r|json!({"id":r["id"],"inspection_date":r["inspection_date"],"inspector":r["inspector"],"confirmed_at":r["confirmed_at"],"complete":qualified(r,false)})).collect::<Vec<_>>()}),
        );
    }
    let defaults = read(
        db,
        "SELECT payload FROM legacy_environment_defaults WHERE country_id=?",
        [c],
    )?;
    let defaults = if defaults.is_null() {
        decode(include_str!("environment_defaults.json"))?[c].clone()
    } else {
        defaults
    };
    if cmd == "environment_get" {
        let template = template(db, c, d)?;
        let stored = if settings {
            Value::Null
        } else {
            let day = text(b, "inspection_date")?;
            if !match_date(db, day)? {
                return Err((400, "invalid_date"));
            }
            record(db, c, d, day)?
        };
        let layout = if stored.is_null() {
            source(
                db,
                c,
                d,
                template
                    .get("source_key")
                    .filter(|v| !v.is_null())
                    .unwrap_or(&defaults["source_sheet"]),
            )?
        } else {
            stored["source_snapshot"].clone()
        };
        let mut result =
            json!({"record":stored,"template":template,"defaults":defaults,"source":layout});
        if settings {
            result["sources"] = json!(list(
                db,
                "SELECT payload FROM environment_sources WHERE country_id=? AND (json_extract(payload,'$.layout.department_id') IS NULL OR json_extract(payload,'$.layout.department_id')=?) ORDER BY source_key",
                params![c,d]
            )?);
        }
        return Ok(result);
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let t = template(&tx, c, d)?;
    let now = stamp(&tx)?;
    let (prior, record, target, response_key) = if settings {
        if !(if t.is_null() { create } else { edit }) {
            return Err(FORBIDDEN);
        }
        if b["revision"].as_i64() != Some(revision(&t)) {
            return Err(STALE);
        }
        let items = candidate_items(&b["items"])?;
        if !b["source_key"].is_null() && source(&tx, c, d, &b["source_key"])?.is_null() {
            return Err(INVALID);
        }
        if !b["map_photo_id"].is_null() {
            let raw = text(b, "map_photo_id")?;
            let uuid = Uuid::parse_str(raw)
                .map_err(|_| (400, "invalid_photo"))?
                .to_string();
            let uploader:Option<String>=tx.query_row("SELECT uploader FROM environment_photos WHERE id=? AND country_id=? AND department_id=?",params![uuid,c,d],|r|r.get(0)).optional().map_err(internal)?;
            let retained_imported = t["map_photo_id"]==uuid && tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_form_photo_objects WHERE country_id=? AND id=?)",params![c,uuid],|r|r.get::<_,bool>(0)).map_err(internal)?;
            if raw != uuid
                || !(retained_imported
                    || uploader.is_some_and(|owner| owner == actor || t["map_photo_id"] == uuid))
            {
                return Err((400, "invalid_photo"));
            }
        }
        let rev = revision(&t) + 1;
        let saved = json!({"country_code":c,"department_id":d,"revision":rev,"items":items,"map_photo_id":b["map_photo_id"],"source_key":b["source_key"],"source_map_enabled":b["source_map_enabled"]==true,"updated_by":actor,"updated_at":now});
        tx.execute("INSERT INTO environment_templates VALUES(?,?,?,?) ON CONFLICT(country_id,department_id) DO UPDATE SET revision=excluded.revision,payload=excluded.payload",params![c,d,rev,saved.to_string()]).map_err(internal)?;
        (t, saved, "template".to_owned(), "template")
    } else {
        let day = text(b, "inspection_date")?;
        let offset = match c {
            "TW" => "+8 hours",
            "VM" => "+7 hours",
            _ => "-6 hours",
        };
        let today: String = tx
            .query_row("SELECT date('now',?)", [offset], |r| r.get(0))
            .map_err(internal)?;
        if !match_date(&tx, day)? || day > today.as_str() {
            return Err(INVALID);
        }
        let old = record(&tx, c, d, day)?;
        let confirmed = b["confirmed"].as_bool().ok_or(INVALID)?;
        if old.is_null() && !create
            || !old.is_null() && !edit && !approve
            || confirmed && !approve
            || !old["confirmed_at"].is_null() && !approve
        {
            return Err(FORBIDDEN);
        }
        if let Some(r) = Receipt::from_body(c, actor, cmd, b)? {
            if let Some(response) = r.lookup(&tx)? {
                return Ok(response);
            }
        }
        if b["revision"].as_i64() != Some(revision(&old)) {
            return Err(STALE);
        }
        let inspector = text(b, "inspector")?.trim();
        if inspector.is_empty() || inspector.chars().count() > 100 {
            return Err(INVALID);
        }
        let (items, map, key, map_enabled, layout, template_rev) = if old.is_null() {
            let key = t
                .get("source_key")
                .filter(|s| !s.is_null())
                .unwrap_or(&defaults["source_sheet"]);
            (
                t.get("items").unwrap_or(&defaults["items"]),
                &t["map_photo_id"],
                key,
                t["source_map_enabled"] == true,
                source(&tx, c, d, key)?,
                revision(&t),
            )
        } else {
            (
                &old["template_snapshot"],
                &old["map_photo_id"],
                &old["source_key_snapshot"],
                old["source_map_enabled"] == true,
                old["source_snapshot"].clone(),
                old["template_revision"]
                    .as_i64()
                    .ok_or((500, "storage_error"))?,
            )
        };
        if b["template_revision"].as_i64() != Some(template_rev) {
            return Err(STALE);
        }
        let results = b["results"]
            .as_array()
            .filter(|a| {
                !a.is_empty() && items.as_array().is_some_and(|items| a.len() == items.len())
            })
            .ok_or(INVALID)?;
        if results.iter().any(|r| {
            !matches!(r["value"].as_str(), Some("" | "O" | "△" | "N/A"))
                || r["note"].as_str().is_none_or(|s| s.chars().count() > 2000)
                || r.as_object().is_none_or(|o| o.len() != 2)
        }) {
            return Err(INVALID);
        }
        if confirmed
            && results
                .iter()
                .any(|v| !matches!(v["value"].as_str(), Some("O" | "N/A")))
        {
            return Err((400, "confirmation_incomplete"));
        }
        if !old.is_null()
            && !edit
            && (!confirmed || old["results"] != b["results"] || old["inspector"] != inspector)
        {
            return Err(FORBIDDEN);
        }
        let id = old["id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let rev = revision(&old) + 1;
        let saved = json!({"id":id,"country_code":c,"department_id":d,"inspection_date":day,"revision":rev,"template_revision":template_rev,"results":results,"inspector":inspector,"confirmed_at":confirmed.then_some(&now),"confirmed_by":confirmed.then_some(actor),"supervisor_name":if confirmed{actor}else{""},"template_snapshot":items,"map_photo_id":map,"source_key_snapshot":key,"source_map_enabled":map_enabled,"source_snapshot":layout,"updated_by":actor,"updated_at":now});
        tx.execute("INSERT INTO environment_records VALUES(?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,payload=excluded.payload",params![id,c,d,day,rev,saved.to_string()]).map_err(internal)?;
        (old, saved, day.to_owned(), "record")
    };
    tx.execute(
        "INSERT INTO environment_audit VALUES(?,?,?,?,?,?,?,?,?)",
        params![
            c,
            d,
            target,
            revision(&record),
            actor,
            cmd,
            now,
            (!prior.is_null()).then(|| prior.to_string()),
            record.to_string()
        ],
    )
    .map_err(internal)?;
    let mut response = json!({});
    response[response_key] = record;
    if !settings {
        if let Some(r) = Receipt::from_body(c, actor, cmd, b)? {
            r.save(&tx, &response)?;
        }
    }
    tx.commit().map_err(internal)?;
    Ok(response)
}

pub fn photos(
    db: &Connection,
    dir: &std::path::Path,
    scope: &Scope,
    actor: &str,
    cmd: &str,
    b: &Value,
) -> Result<Value> {
    let c = scope.country.as_str();
    let d = text(b, "department_id")?;
    let current = template(db, c, d)?;
    let settings = cmd == "environment_photo_upload" || b["settings"] == true;
    let [view, create, edit, _] = resource_permissions(
        db,
        scope,
        actor,
        d,
        if settings {
            "environment_settings"
        } else {
            "environment"
        },
        settings,
    )?;
    if !view {
        return Err(FORBIDDEN);
    }
    if cmd == "environment_photo_upload" {
        if !(if current.is_null() { create } else { edit }) {
            return Err(FORBIDDEN);
        }
        let (mime, bytes) = crate::photo(text(b, "photo")?)?.ok_or((400, "invalid_photo"))?;
        let id = Uuid::new_v4();
        let path = dir.join(format!("environment-{id}"));
        let tx =
            Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
        crate::reference_file::store(&path, &bytes, || {
            tx.execute(
                "INSERT INTO environment_photos VALUES(?,?,?,?,?)",
                params![id.to_string(), c, d, actor, mime],
            )
            .map_err(internal)?;
            tx.commit().map_err(internal)
        })?;
        return Ok(
            json!({"photo":{"id":id.to_string(),"url":crate::reference_file::inline(&path,mime)?}}),
        );
    }
    let id = Uuid::parse_str(text(b, "photo_id")?)
        .map_err(|_| (400, "invalid_photo"))?
        .to_string();
    let (mime,uploader,legacy):(String,String,bool)=db.query_row("SELECT mime,uploader,0 FROM environment_photos WHERE id=?1 AND country_id=?2 AND department_id=?3 UNION ALL SELECT mime,uploader,1 FROM legacy_form_photo_objects WHERE id=?1 AND country_id=?2",params![id,c,d],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(internal)?.ok_or(FORBIDDEN)?;
    let allowed = if let Some(r) = b.get("record_id").filter(|x| !x.is_null()) {
        if settings {
            return Err(FORBIDDEN);
        }
        let rid = r
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or((400, "invalid_photo"))?
            .to_string();
        read(db,"SELECT payload FROM environment_records WHERE id=? AND country_id=? AND department_id=?",params![rid,c,d])?["map_photo_id"]==id
    } else {
        current["map_photo_id"] == id
            || !legacy && settings && (create || edit) && b["preview"] == true && uploader == actor
    };
    if !allowed {
        return Err(FORBIDDEN);
    }
    let file = dir.join(if legacy {
        format!("legacy-form-{id}")
    } else {
        format!("environment-{id}")
    });
    Ok(json!({"photo":{"id":id,"url":crate::reference_file::inline(&file,&mime)?}}))
}

pub fn bulk(db: &Connection, scope: &Scope, actor: &str, cmd: &str, b: &Value) -> Result<Value> {
    if scope.role != "admin" {
        return Err(FORBIDDEN);
    }
    let c = scope.country.as_str();
    if cmd == "environment_bulk_preview" {
        let start = text(b, "start")?;
        let end = text(b, "end")?;
        let invalid = (400, "invalid_range");
        if !match_date(db, start)? || !match_date(db, end)? || end < start {
            return Err(invalid);
        }
        let ids = b["departments"]
            .as_array()
            .filter(|ids| (1..=100).contains(&ids.len()))
            .ok_or(invalid)?;
        let mut unique = HashSet::new();
        let mut rows = Vec::new();
        for id in ids {
            let dept = id.as_str().ok_or(invalid)?;
            if !unique.insert(dept) {
                continue;
            }
            if !resource_permissions(db, scope, actor, dept, "environment", false)?[0] {
                return Err(FORBIDDEN);
            }
            let remaining = 10000usize.saturating_sub(rows.len());
            let records=list(db,"SELECT payload FROM environment_records WHERE country_id=? AND department_id=? AND day BETWEEN ? AND ? ORDER BY day LIMIT ?",params![c,dept,start,end,remaining+1])?;
            if records.len() > remaining {
                return Err((400, "range_too_large"));
            }
            rows.extend(records.iter().map(|r|json!({"id":r["id"],"department_id":dept,"inspection_date":r["inspection_date"],"inspector":r["inspector"],"supervisor_name":r["supervisor_name"],"confirmed_at":r["confirmed_at"],"revision":r["revision"],"eligible":r["confirmed_at"].is_null()&&qualified(r,true)&&r["inspector"].as_str().is_some_and(|s|!s.trim().is_empty())})));
        }
        rows.sort_by(|a, b| {
            (a["inspection_date"].as_str(), a["id"].as_str())
                .cmp(&(b["inspection_date"].as_str(), b["id"].as_str()))
        });
        return Ok(json!({"rows":rows}));
    }
    let invalid = (400, "invalid_approval");
    let id = Uuid::parse_str(text(b, "id")?)
        .map_err(|_| invalid)?
        .to_string();
    let reviewer = text(b, "supervisor_name")?.trim();
    if reviewer.is_empty() || reviewer.chars().count() > 100 {
        return Err(invalid);
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let old = read(
        &tx,
        "SELECT payload FROM environment_records WHERE id=? AND country_id=?",
        params![id, c],
    )?;
    let dept = old["department_id"].as_str().ok_or(FORBIDDEN)?;
    if !resource_permissions(&tx, scope, actor, dept, "environment", false)?[3] {
        return Err(FORBIDDEN);
    }
    let receipt = Receipt::from_body(c, actor, cmd, b)?;
    if let Some(previous) = receipt
        .as_ref()
        .map(|r| r.lookup(&tx))
        .transpose()?
        .flatten()
    {
        return Ok(previous);
    }
    if b["revision"].as_i64() != Some(revision(&old)) || !old["confirmed_at"].is_null() {
        return Err(STALE);
    }
    let day = old["inspection_date"]
        .as_str()
        .ok_or((500, "storage_error"))?;
    let offset = match c {
        "TW" => "+8 hours",
        "VM" => "+7 hours",
        _ => "-6 hours",
    };
    let today: String = tx
        .query_row("SELECT date('now',?)", [offset], |r| r.get(0))
        .map_err(internal)?;
    if day > today.as_str()
        || !qualified(&old, true)
        || old["inspector"]
            .as_str()
            .is_none_or(|s| s.trim().is_empty())
    {
        return Err((400, "confirmation_incomplete"));
    }
    let now = stamp(&tx)?;
    let revision = revision(&old) + 1;
    let mut saved = old.clone();
    saved["confirmed_at"] = json!(now);
    saved["confirmed_by"] = json!(actor);
    saved["updated_by"] = json!(actor);
    saved["updated_at"] = json!(now);
    saved["revision"] = json!(revision);
    saved["supervisor_name"] = json!(reviewer);
    tx.execute(
        "UPDATE environment_records SET revision=?,payload=? WHERE id=?",
        params![revision, saved.to_string(), id],
    )
    .map_err(internal)?;
    tx.execute(
        "INSERT INTO environment_audit VALUES(?,?,?,?,?,?,?,?,?)",
        params![
            c,
            dept,
            day,
            revision,
            actor,
            cmd,
            now,
            old.to_string(),
            saved.to_string()
        ],
    )
    .map_err(internal)?;
    let response = json!({"id":id,"revision":revision,"supervisor_name":reviewer});
    if let Some(r) = receipt {
        r.save(&tx, &response)?;
    }
    tx.commit().map_err(internal)?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_week_over_month_boundary_and_immutable_layout() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch("INSERT INTO accounts VALUES('operator','operator','unused'),('admin','admin','unused');").map_err(internal)?;
        crate::catalog::migrate(&mut db)?;
        crate::daily::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        crate::scale::migrate(&mut db)?;
        crate::cadre::migrate(&mut db)?;
        crate::fire::migrate(&mut db)?;
        crate::crane::migrate(&mut db)?;
        crate::crane_reference::migrate(&mut db)?;
        migrate(&mut db)?;
        migrate(&mut db)?;
        db.execute_batch(include_str!("migrations/025_legacy_environment.sql"))
            .map_err(internal)?;
        db.execute_batch("PRAGMA foreign_keys=ON")
            .map_err(internal)?;
        let admin = Scope {
            country: "TW".into(),
            department: None,
            role: "admin".into(),
        };
        let operator = Scope {
            country: "TW".into(),
            department: Some("dept".into()),
            role: "operator".into(),
        };
        let outsider = Scope {
            country: "MX".into(),
            department: None,
            role: "admin".into(),
        };
        let check = |scope: &Scope, who, cmd, b: &Value| handle(&db, scope, who, cmd, b);
        let layout_a = json!({"source_key":"test-sheet","layout":{"title":"Layout A"}});
        db.execute(
            "INSERT INTO environment_sources VALUES('TW','test-sheet',?)",
            [layout_a.to_string()],
        )
        .map_err(internal)?;
        let mut config = json!({"department_id":"dept","revision":0,"source_key":"test-sheet","items":[{"id":"first","area_no":"1","area":{"zh":"Area A"},"content":{},"frequency":{},"cleaning_time":{},"responsible":{},"note":{}}]});
        assert_eq!(
            check(&operator, "operator", "environment_template_save", &config),
            Err(FORBIDDEN)
        );
        assert_eq!(
            check(&admin, "admin", "environment_template_save", &config)?["template"]["revision"],
            1
        );
        assert_eq!(
            check(&admin, "admin", "environment_template_save", &config),
            Err(STALE)
        );
        let mut body = json!({"department_id":"dept","inspection_date":"2024-02-29","revision":0,"template_revision":1,"results":[{"value":"△","note":"Needs attention"}],"inspector":"Synthetic operator","confirmed":false,"client_request_id":Uuid::new_v4().to_string()});
        let old = check(&operator, "operator", "environment_record_save", &body)?;
        assert_eq!(
            check(&operator, "operator", "environment_record_save", &body)?,
            old
        );
        body.as_object_mut().unwrap().remove("client_request_id");
        body["confirmed"] = json!(true);
        body["revision"] = json!(1);
        assert_eq!(
            check(&admin, "admin", "environment_record_save", &body),
            Err((400, "confirmation_incomplete"))
        );
        body["inspection_date"] = json!("2024-03-01");
        body["revision"] = json!(0);
        body["results"][0]["value"] = json!("N/A");
        let saved = check(&admin, "admin", "environment_record_save", &body)?;
        assert!(!saved["record"]["confirmed_at"].is_null());
        for month in ["2024-02", "2024-03"] {
            let m = json!({"department_id":"dept","month":month});
            let records = check(&operator, "operator", "environment_weekly", &m)?;
            assert_eq!(records["records"].as_array().unwrap().len(), 1);
            assert_eq!(records["records"][0]["complete"], true);
            assert_eq!(
                check(&outsider, "admin", "environment_weekly", &m),
                Err(FORBIDDEN)
            );
        }
        let layout_b = json!({"source_key":"test-sheet","layout":{"title":"Layout B"}});
        db.execute(
            "UPDATE environment_sources SET payload=?",
            [layout_b.to_string()],
        )
        .map_err(internal)?;
        config["revision"] = json!(1);
        config["items"][0]["area"]["zh"] = json!("Area B");
        check(&admin, "admin", "environment_template_save", &config)?;
        let old_query = json!({"department_id":"dept","inspection_date":"2024-02-29"});
        let old = check(&operator, "operator", "environment_get", &old_query)?;
        assert_eq!(old["source"], layout_a);
        assert_eq!(
            old["record"]["template_snapshot"][0]["area"]["zh"],
            "Area A"
        );
        body["inspection_date"] = json!("2024-03-10");
        assert_eq!(
            check(&admin, "admin", "environment_record_save", &body),
            Err(STALE)
        );
        body["template_revision"] = json!(2);
        let new = check(&admin, "admin", "environment_record_save", &body)?;
        assert_eq!(new["record"]["source_snapshot"], layout_b);
        assert_eq!(
            new["record"]["template_snapshot"][0]["area"]["zh"],
            "Area B"
        );
        body["inspection_date"] = json!("2024-03-11");
        body["confirmed"] = json!(false);
        let a = check(&operator, "operator", "environment_record_save", &body)?;
        body["inspection_date"] = json!("2024-03-12");
        let b = check(&operator, "operator", "environment_record_save", &body)?;
        let preview = json!({"start":"2024-02-29","end":"2024-03-12","departments":["dept"]});
        assert_eq!(
            bulk(
                &db,
                &operator,
                "operator",
                "environment_bulk_preview",
                &preview
            ),
            Err(FORBIDDEN)
        );
        let rows = bulk(&db, &admin, "admin", "environment_bulk_preview", &preview)?;
        assert_eq!(
            rows["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["eligible"] == true)
                .count(),
            2
        );
        body["revision"] = json!(1);
        body["results"][0]["note"] = json!("Changed after preview");
        check(&operator, "operator", "environment_record_save", &body)?;
        let mut approve = json!({"id":a["record"]["id"],"revision":1,"supervisor_name":"Named reviewer","client_request_id":Uuid::new_v4().to_string()});
        let applied = bulk(&db, &admin, "admin", "environment_bulk_approve", &approve)?;
        assert_eq!(
            bulk(&db, &admin, "admin", "environment_bulk_approve", &approve)?,
            applied
        );
        approve["id"] = b["record"]["id"].clone();
        approve["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(
            bulk(&db, &admin, "admin", "environment_bulk_approve", &approve),
            Err(STALE)
        );
        approve["id"] = old["record"]["id"].clone();
        approve["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(
            bulk(&db, &admin, "admin", "environment_bulk_approve", &approve),
            Err((400, "confirmation_incomplete"))
        );
        let audits: i64 = db
            .query_row("SELECT count(*) FROM environment_audit", [], |r| r.get(0))
            .map_err(internal)?;
        assert_eq!(audits, 9);
        Ok(())
    }
}
