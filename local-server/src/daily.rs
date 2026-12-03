use crate::receipt::Receipt;
use crate::{access::Scope, daily_workflow, internal, photo, text, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path};
use uuid::Uuid;

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        3..=crate::SCHEMA_VERSION => return Ok(()),
        1 => tx
            .execute_batch(include_str!("migrations/002_daily_records.sql"))
            .map_err(internal)?,
        2 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/003_daily_lifecycle.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 3)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

#[cfg(test)]
pub fn list(db: &Connection, country: &str, actor: &str, dept: Option<&str>) -> Result<Vec<Value>> {
    list_scoped(db, country, actor, dept, None)
}
pub fn list_scoped(
    db: &Connection,
    country: &str,
    actor: &str,
    department: Option<&str>,
    managed_departments: Option<&str>,
) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT id,equipment_id,form_id,form_version,shift,created,actor,inspector_name,overall,status,reviewer,reviewed,is_draft,day,is_backfill,backfill_reason,reviewer_name,review_note,coalesce(legacy_inspected_at,created),owning_department_id,e.identity,EXISTS(SELECT 1 FROM equipment q WHERE q.id=r.equipment_id AND q.country_id=r.country_id AND nullif(json_extract(q.body,'$.archived_at'),'') IS NOT NULL) FROM records r JOIN daily_equipment_identity e ON e.record_id=r.id WHERE country_id=?1 AND (is_draft=0 OR actor=?2) AND ((?4 IS NOT NULL AND owning_department_id IN(SELECT value FROM json_each(?4))) OR (?4 IS NULL AND (?3 IS NULL OR owning_department_id=?3))) ORDER BY created DESC,r.rowid DESC").map_err(internal)?;
    let mut answer_query=db.prepare("SELECT item,value,note,photo IS NOT NULL AND photo<>'' FROM record_answers WHERE record_id=? ORDER BY position").map_err(internal)?;
    let mut rows = stmt
        .query(params![country, actor, department, managed_departments])
        .map_err(internal)?;
    let mut records = Vec::new();
    while let Some(row) = rows.next().map_err(internal)? {
        let s = |n| row.get::<_, String>(n).map_err(internal);
        let o = |n| row.get::<_, Option<String>>(n).map_err(internal);
        let id = s(0)?;
        let mut answers = Vec::new();
        let mut answer_rows = answer_query.query([&id]).map_err(internal)?;
        while let Some(a) = answer_rows.next().map_err(internal)? {
            let item: String = a.get(0).map_err(internal)?;
            let value: String = a.get(1).map_err(internal)?;
            let note: String = a.get(2).map_err(internal)?;
            let has_photo: bool = a.get(3).map_err(internal)?;
            answers.push(json!({"item":serde_json::from_str::<Value>(&item).map_err(internal)?,"value":value,"note":note,"has_photo":has_photo}));
        }
        let draft: bool = row.get(12).map_err(internal)?;
        let identity: Value = serde_json::from_str(&s(20)?).map_err(internal)?;
        let review = if !draft && s(9)? == "pending" {
            Some(daily_workflow::snapshot(db, &id)?)
        } else {
            None
        };
        let archived: bool = row.get(21).map_err(internal)?;
        let bulk_eligible =
            !archived && s(8)? == "normal" && review.as_ref().is_some_and(|(_, normal)| *normal);
        records.push(json!({"id":id,"equipment_id":s(1)?,"owning_department_id":s(19)?,"equipment_identity":identity,"form_id":s(2)?,"form_updated_at":s(3)?,"shift":s(4)?,"inspected_at":s(18)?,"actor":s(6)?,"inspector_name":s(7)?,"overall_status":if draft {String::from("draft")} else {s(8)?},"is_draft":draft,"inspection_date":s(13)?,"recorded_at":s(5)?,"is_backfill":row.get::<_,bool>(14).map_err(internal)?,"backfill_reason":s(15)?,"reviewer_name":o(16)?,"review_note":o(17)?,"review_version":review.map(|(digest, _)| digest),"bulk_review_eligible":bulk_eligible,"answers":answers,"approval_status":s(9)?,"reviewer":o(10)?,"reviewed_at":o(11)?}));
    }
    Ok(records)
}

const PHOTO_DENIED: (u16, &str) = (403, "forbidden");
const PHOTO_UNAVAILABLE: (u16, &str) = (404, "photo_unavailable");
const DEPARTMENT_CHANGED: (u16, &str) = (409, "equipment_department_changed");

type StoredPhoto = (String, String);
enum SavePhoto {
    New(String, Vec<u8>),
    Retain(StoredPhoto),
}

fn checked_file_name(name: String, mime: String) -> Result<StoredPhoto> {
    let id = Uuid::parse_str(&name).map_err(internal)?;
    if id.to_string() != name || !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp")
    {
        return Err((500, "invalid_stored_photo"));
    }
    Ok((name, mime))
}

pub fn answer_photo(
    db: &Connection,
    dir: &Path,
    scope: &Scope,
    actor: &str,
    b: &Value,
) -> Result<Value> {
    let id = text(b, "record_id")?;
    let pos = b["position"]
        .as_u64()
        .filter(|n| *n < 200)
        .ok_or((400, "invalid_photo_position"))?;
    let (dept, file, mime): (String, Option<String>, Option<String>) = db.query_row(
        "SELECT r.owning_department_id,a.photo,a.mime FROM records r LEFT JOIN record_answers a ON a.record_id=r.id AND a.position=?4 WHERE r.country_id=?1 AND r.id=?2 AND (r.is_draft=0 OR r.actor=?3)",
        params![scope.country,id,actor,pos], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))
        .optional().map_err(internal)?.ok_or(PHOTO_DENIED)?;
    let managed = crate::access_groups::effective(db, scope, actor, &dept, "daily")?;
    if !managed.map_or_else(
        || scope.department.as_deref().is_none_or(|d| d == dept),
        |rights| rights[0],
    ) {
        return Err(PHOTO_DENIED);
    }
    let Some(file) = file.filter(|f| !f.is_empty()) else {
        return Err(PHOTO_UNAVAILABLE);
    };
    let (file, mime) = checked_file_name(file, mime.ok_or((500, "invalid_stored_photo"))?)?;
    let path = dir.join(file);
    if !path.is_file() {
        return Err(PHOTO_UNAVAILABLE);
    }
    Ok(json!({"photo":{"url":crate::reference_file::inline(&path,&mime)?}}))
}

struct DraftPhotoScope<'a> {
    country: &'a str,
    department: &'a str,
    actor: &'a str,
    equipment: &'a str,
    form: &'a str,
    version: &'a str,
    day: &'a str,
    shift: &'a str,
}
impl DraftPhotoScope<'_> {
    fn retain(
        &self,
        db: &Connection,
        dir: &Path,
        id: &str,
        position: usize,
    ) -> Result<StoredPhoto> {
        let stored:Option<StoredPhoto> = db.query_row(
            "SELECT a.photo,a.mime FROM records r JOIN record_answers a ON a.record_id=r.id WHERE r.id=?1 AND r.country_id=?2 AND r.actor=?3 AND r.equipment_id=?4 AND r.form_id=?5 AND r.form_version=?6 AND r.day=?7 AND r.shift=?8 AND (r.is_draft=1 OR r.status='rejected') AND a.position=?9 AND r.owning_department_id=?10 AND nullif(a.photo,'') IS NOT NULL",
            params![id,self.country,self.actor,self.equipment,self.form,self.version,self.day,self.shift,position,self.department],
            |r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
        let (name, mime) = stored.ok_or((409, "photo_reference_changed"))?;
        let photo = checked_file_name(name, mime)?;
        if !dir.join(&photo.0).is_file() {
            return Err((409, "photo_unavailable"));
        }
        Ok(photo)
    }
}

pub fn save(db: &Connection, dir: &Path, scope: &Scope, actor: &str, b: &Value) -> Result<Value> {
    let admin_batch = b["action"] == "admin_daily_normal";
    let batch_id = if admin_batch {
        if scope.role != "admin" {
            return Err((403, "forbidden"));
        }
        if b["confirmed"] != true
            || b["inspection_date"].as_str().is_none()
            || !["batch_id", "submission_key"].iter().all(|key| {
                b[key]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .is_some()
            })
        {
            return Err((400, "invalid_batch_entry"));
        }
        b["batch_id"].as_str()
    } else {
        None
    };
    let country = scope.country.as_str();
    let equipment = text(b, "equipment_id")?;
    let form = text(b, "form_id")?;
    let version = text(b, "form_updated_at")?;
    let inspector = text(b, "inspector_name")?.trim();
    let shift = text(b, "shift")?;
    let draft = if admin_batch {
        false
    } else {
        b["is_draft"].as_bool().ok_or((400, "invalid_record"))?
    };
    if inspector.is_empty() || inspector.chars().count() > 100 || !matches!(shift, "day" | "night")
    {
        return Err((400, "invalid_record"));
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let backfill = b["is_backfill"] == true;
    let box_day = b["inspection_date"].as_str();
    let today = daily_workflow::today(&tx)?;
    let day = box_day.unwrap_or(&today);
    let dept = crate::equipment_transfer::department_on(&tx, country, equipment, day)?;
    let managed = crate::access_groups::is_managed(&tx, scope, actor)?;
    let authorize = |department: &str| -> Result<[bool; 4]> {
        let permission = daily_workflow::authorization(&tx, scope, actor, department)?;
        if (managed && !permission[0])
            || (!managed
                && scope
                    .department
                    .as_deref()
                    .is_some_and(|home| home != department))
        {
            return Err((403, "forbidden"));
        }
        if backfill {
            if !matches!(scope.role.as_str(), "admin" | "supervisor") {
                return Err((403, "forbidden"));
            }
            let existing: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM records WHERE country_id=? AND equipment_id=? AND day=? AND shift=? AND owning_department_id=?)",
                params![country, equipment, box_day, shift, department], |r| r.get(0),
            ).map_err(internal)?;
            if (existing && !permission[2]) || (!existing && !permission[1]) {
                return Err((403, "forbidden"));
            }
        }
        Ok(permission)
    };
    let receipt = Receipt::from_body(
        country,
        actor,
        if admin_batch {
            "admin_daily_normal"
        } else {
            "record_save"
        },
        b,
    )?;
    if let Some(key) = &receipt {
        if let Some(result) = key.lookup(&tx)? {
            let id = result["id"].as_str().ok_or((500, "storage_error"))?;
            let (owner, saved_day): (String, String) = tx.query_row(
                "SELECT owning_department_id,day FROM records WHERE id=? AND country_id=? AND equipment_id=?",
                params![id,country,equipment], |row| Ok((row.get(0)?, row.get(1)?)),
            ).optional().map_err(internal)?.ok_or(DEPARTMENT_CHANGED)?;
            if owner
                != crate::equipment_transfer::department_on(&tx, country, equipment, &saved_day)?
            {
                return Err(DEPARTMENT_CHANGED);
            }
            authorize(&owner)?;
            return Ok(result);
        }
    }
    let [_, create, edit, _] = authorize(&dept)?;
    let department_available:bool=tx.query_row("SELECT coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1 FROM departments WHERE id=? AND country_id=?",params![dept,country],|r|r.get(0)).map_err(internal)?;
    if !department_available {
        return Err((403, "forbidden"));
    }
    if (backfill
        && (box_day.is_none() || day >= today.as_str() || !daily_workflow::valid_day(&tx, day)?))
        || (!backfill && b.get("inspection_date").is_some() && box_day != Some(today.as_str()))
    {
        return Err((409, "invalid_inspection_date"));
    }
    // Never create a replacement in a department other than the existing slot's owner.
    let historic_owner: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM records WHERE country_id=? AND equipment_id=? AND day=? AND shift=? AND owning_department_id<>?)",
        params![country,equipment,day,shift,dept], |row| row.get(0),
    ).map_err(internal)?;
    if historic_owner {
        return Err(DEPARTMENT_CHANGED);
    }
    if managed && !backfill {
        let has_draft:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE country_id=? AND equipment_id=? AND day=? AND shift=? AND actor=? AND is_draft=1)",params![country,equipment,day,shift,actor],|r|r.get(0)).map_err(internal)?;
        if (draft && has_draft && !edit) || ((!draft || !has_draft) && !create) {
            return Err((403, "forbidden"));
        }
    }
    let reason: String = if backfill {
        let reason = b["backfill_reason"].as_str().unwrap_or_default().trim();
        if reason.is_empty() {
            return Err((400, "backfill_reason_required"));
        }
        reason.chars().take(1000).collect()
    } else {
        String::new()
    };
    if admin_batch {
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE country_id=? AND equipment_id=? AND day=? AND shift=?)",params![country,equipment,day,shift],|r|r.get(0)).map_err(internal)?;
        if exists {
            return Err((409, "existing_inspection"));
        }
    }
    let (assigned, current, body)=tx.query_row("SELECT a.form_id,v.version,v.body FROM assignments a JOIN equipment e ON e.id=a.equipment_id JOIN form_versions v ON v.form_id=a.form_id AND v.is_current=1 WHERE a.country_id=? AND a.equipment_id=? AND a.kind='daily' AND json_extract(e.body,'$.archived_at') IS NULL AND coalesce(json_extract(e.body,'$.status'),'active')='active'",params![country,equipment], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).optional().map_err(internal)?.ok_or((409,"form_not_assigned"))?;
    if form != assigned {
        return Err((409, "form_not_assigned"));
    }
    if version != current {
        return Err((409, "form_changed"));
    }
    let body: Value = serde_json::from_str(&body).map_err(internal)?;
    let items = body["items"]
        .as_array()
        .ok_or((500, "invalid_form_items"))?;
    let mut answers = Vec::new();
    let mut overall = "normal";
    if let Some(batch_id) = batch_id {
        if !(1..=200).contains(&items.len()) {
            return Err((400, "invalid_record"));
        }
        for item in items {
            answers.push((item,"normal",format!("\u{7ba1}\u{7406}\u{54e1}\u{6279}\u{6b21}\u{586b}\u{5831}\u{6b63}\u{5e38} / {batch_id}"),None));
        }
    } else {
        let input = b["answers"]
            .as_array()
            .filter(|a| a.len() == items.len() && (1..=200).contains(&a.len()))
            .ok_or((400, "invalid_record"))?;
        let photo_scope = DraftPhotoScope {
            country,
            department: &dept,
            actor,
            equipment,
            form,
            version,
            day,
            shift,
        };
        for (position, (item, a)) in items.iter().zip(input).enumerate() {
            let value = text(a, "value")?;
            let note: String = text(a, "note")?.chars().take(5000).collect();
            if !(matches!(value, "normal" | "maintenance" | "disable")
                || (draft && value.is_empty()))
                || (!draft && value != "normal" && note.trim().is_empty())
            {
                return Err((400, "invalid_answer"));
            }
            if value != "normal" {
                overall = "abnormal";
            }
            let raw = text(a, "photo")?;
            let picture = if let Some(source) = a.get("retain_photo_from") {
                let id = source
                    .as_str()
                    .filter(|id| Uuid::parse_str(id).is_ok() && raw.is_empty())
                    .ok_or((400, "invalid_photo_reference"))?;
                Some(SavePhoto::Retain(
                    photo_scope.retain(&tx, dir, id, position)?,
                ))
            } else {
                photo(raw)?.map(|(mime, bytes)| SavePhoto::New(mime.to_owned(), bytes))
            };
            answers.push((item, value, note, picture));
        }
    }
    let id = Uuid::new_v4().to_string();
    let n=tx.execute("INSERT INTO records(id,country_id,equipment_id,form_id,form_version,day,shift,created,actor,inspector_name,overall,is_draft,is_backfill,backfill_reason,owning_department_id) SELECT ?,?,?,?,?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?,?,?,?,?,?,? WHERE NOT EXISTS (SELECT 1 FROM records WHERE equipment_id=? AND day=? AND shift=? AND is_draft=0 AND status<>'rejected')",params![id,country,equipment,form,version,day,shift,actor,inspector,overall,draft,backfill,reason,dept,equipment,day,shift]).map_err(internal)?;
    if n != 1 {
        return Err((409, "record_changed"));
    }
    let response = json!({"id":id,"record":{"id":id,"inspection_date":day,"is_backfill":backfill}});
    let mut writes = Vec::new();
    let result = (|| {
        for (position, (item, value, note, picture)) in answers.into_iter().enumerate() {
            let (file, mime) = match picture {
                Some(SavePhoto::New(content_type, bytes)) => {
                    let name = Uuid::new_v4().to_string();
                    let path = dir.join(&name);
                    let mut writer = fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .map_err(internal)?;
                    writes.push(path);
                    writer
                        .write_all(&bytes)
                        .and_then(|_| writer.sync_all())
                        .map_err(internal)?;
                    (Some(name), Some(content_type))
                }
                Some(SavePhoto::Retain((name, mime))) => (Some(name), Some(mime)),
                None => (None, None),
            };
            tx.execute(
                "INSERT INTO record_answers VALUES(?,?,?,?,?,?,?)",
                params![id, position, item.to_string(), value, note, file, mime],
            )
            .map_err(internal)?;
        }
        if backfill {
            daily_workflow::audit(
                &tx,
                &id,
                actor,
                "backfill_save",
                json!({"day":day,"shift":shift,"reason":reason,"is_draft":draft}),
            )?;
        }
        if let Some(batch_id) = batch_id {
            daily_workflow::audit(
                &tx,
                &id,
                actor,
                "admin_daily_normal",
                json!({"batch_id":batch_id,"day":day,"shift":shift,"inspector_name":inspector,"confirmed":true}),
            )?;
        }
        if let Some(key) = &receipt {
            key.save(&tx, &response)?;
        }
        tx.commit().map_err(internal)
    })();
    if result.is_err() {
        for path in writes {
            if let Err(err) = fs::remove_file(path) {
                internal(err);
            }
        }
    }
    result?;
    Ok(response)
}

pub fn review(db: &Connection, scope: &Scope, actor: &str, b: &Value) -> Result<Value> {
    if !matches!(scope.role.as_str(), "supervisor" | "admin") {
        return Err((403, "forbidden"));
    }
    let approve = b["approve"].as_bool().ok_or((400, "invalid_status"))?;
    let status = if approve { "approved" } else { "rejected" };
    let country = scope.country.as_str();
    let record = text(b, "id")?;
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let (dept,draft,old_status,overall,archived):(String,bool,String,String,bool)=tx.query_row("SELECT r.owning_department_id,r.is_draft,r.status,r.overall,nullif(json_extract(e.body,'$.archived_at'),'') IS NOT NULL FROM records r JOIN equipment e ON e.id=r.equipment_id WHERE r.id=? AND r.country_id=?",params![record,country],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(internal)?.ok_or((403,"forbidden"))?;
    if (!crate::access_groups::is_managed(&tx, scope, actor)?
        && scope.department.as_deref().is_some_and(|home| home != dept))
        || !daily_workflow::authorization(&tx, scope, actor, &dept)?[3]
    {
        return Err((403, "forbidden"));
    }
    let receipt = Receipt::from_body(country, actor, "record_approve", b)?;
    if let Some(key) = &receipt {
        if let Some(saved) = key.lookup(&tx)? {
            return Ok(saved);
        }
    }
    if draft || old_status != "pending" {
        return Err((409, "record_changed"));
    }
    let name = b["reviewer_name"].as_str().unwrap_or_default().trim();
    let note = b["review_note"].as_str().unwrap_or_default().trim();
    if b["review_confirmed"] != true
        || name.is_empty()
        || note.is_empty()
        || name.chars().count() > 100
        || note.chars().count() > 2000
    {
        return Err((400, "review_required"));
    }
    let normal_only = b["normal_only"] == true;
    if normal_only {
        let (digest, qualified) = daily_workflow::snapshot(&tx, record)?;
        if !approve || archived || overall != "normal" || !qualified {
            return Err((409, "not_qualified"));
        }
        if b["review_version"] != digest {
            return Err((409, "record_changed"));
        }
    }
    tx.execute("UPDATE records SET status=?,reviewer=?,reviewed=strftime('%Y-%m-%dT%H:%M:%fZ','now'),reviewer_name=?,review_note=? WHERE id=?",params![status,actor,name,note,record]).map_err(internal)?;
    daily_workflow::audit(
        &tx,
        record,
        actor,
        status,
        json!({"reviewer_name":name,"review_note":note,"normal_only":normal_only}),
    )?;
    let response = json!({"ok":true,"status":status});
    if let Some(key) = &receipt {
        key.save(&tx, &response)?;
    }
    tx.commit().map_err(internal)?;
    Ok(response)
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    #[test]
    fn backfill_uses_transfer_history_instead_of_current_equipment_department() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch(
            "INSERT INTO accounts VALUES ('old-lead','supervisor','unused'),('operator','operator','unused'),('supervisor','supervisor','unused');",
        ).map_err(internal)?;
        crate::init(&mut db)?;
        let today = daily_workflow::today(&db)?;
        let before: String = db
            .query_row("SELECT date(?,'-1 day')", [&today], |r| r.get(0))
            .map_err(internal)?;
        db.execute_batch(
            "INSERT INTO departments VALUES ('new-dept','TW','{}');
             INSERT INTO resource_grants VALUES('old-lead','TW','dept','daily',1,1,1,1);
             INSERT INTO resource_grants VALUES('supervisor','TW','new-dept','daily',1,1,1,1);
             UPDATE equipment SET department_id='new-dept',body=json_set(body,'$.department_id','new-dept') WHERE id='eq';",
        ).map_err(internal)?;
        db.execute("INSERT INTO equipment_transfer_history(country_id,equipment_id,effective_on,source_department_id,destination_department_id,initiated_by) VALUES('TW','eq',?,'dept','new-dept','old-lead')", [&today]).map_err(internal)?;
        let old = Scope {
            country: "TW".into(),
            department: Some("dept".into()),
            role: "supervisor".into(),
        };
        let new = Scope {
            department: Some("new-dept".into()),
            country: old.country.clone(),
            role: old.role.clone(),
        };
        let photos = Path::new("unused-no-photo-test-path");
        let mut input = json!({"action":"record_save","equipment_id":"eq","form_id":"daily","form_updated_at":"v1","shift":"night","inspector_name":"Lead","is_draft":false,"is_backfill":true,"backfill_reason":"late entry","inspection_date":before,"answers":[{"value":"normal","note":"","photo":""}],"client_request_id":Uuid::new_v4().to_string()});
        assert_eq!(
            save(&db, photos, &new, "supervisor", &input),
            Err((403, "forbidden"))
        );
        let old_record = save(&db, photos, &old, "old-lead", &input)?;
        assert_eq!(save(&db, photos, &old, "old-lead", &input)?, old_record);
        input["is_backfill"] = json!(false);
        input["inspection_date"] = json!(today);
        input["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(
            save(&db, photos, &old, "old-lead", &input),
            Err((403, "forbidden"))
        );
        let new_record = save(&db, photos, &new, "supervisor", &input)?;
        for (id, expected) in [(&old_record["id"], "dept"), (&new_record["id"], "new-dept")] {
            let owner: String = db
                .query_row(
                    "SELECT owning_department_id FROM records WHERE id=?",
                    [id.as_str()],
                    |r| r.get(0),
                )
                .map_err(internal)?;
            assert_eq!(owner, expected);
        }
        assert!(db
            .execute(
                "UPDATE equipment_transfer_history SET effective_on='2000-01-01'",
                []
            )
            .is_err());
        assert!(db
            .execute("DELETE FROM equipment_transfer_history", [])
            .is_err());
        Ok(())
    }

    #[test]
    fn draft_replay_rejection_resubmission_and_approved_guard() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch(
            "INSERT INTO accounts VALUES ('a','operator','unused'),('b','supervisor','unused'),('operator','operator','unused'),('supervisor','supervisor','unused');",
        )
        .map_err(internal)?;
        crate::init(&mut db)?;
        db.execute(
            "INSERT INTO resource_grants VALUES('b','TW','dept','daily',1,1,1,1)",
            [],
        )
        .map_err(internal)?;
        let operator = Scope::resolve(&db, "a", "TW")?;
        let lead = Scope::resolve(&db, "b", "TW")?;
        let photos = Path::new("unused-no-photo-test-path");
        let mut b = json!({"action":"record_save","equipment_id":"eq","form_id":"daily","form_updated_at":"v1","shift":"day","inspector_name":"a","is_draft":true,"answers":[{"value":"","note":"partial","photo":""}],"client_request_id":Uuid::new_v4().to_string()});
        let draft = save(&db, photos, &operator, "a", &b)?;
        assert_eq!(save(&db, photos, &operator, "a", &b)?, draft);
        assert_eq!(list(&db, "TW", "a", None)?[0]["is_draft"], true);
        assert!(list(&db, "TW", "b", None)?.is_empty());
        assert_eq!(
            review(&db, &lead, "b", &json!({"id":draft["id"],"approve":true})),
            Err((409, "record_changed"))
        );
        b["is_draft"] = json!(false);
        assert_eq!(
            save(&db, photos, &operator, "a", &b),
            Err((409, "request_id_reused"))
        );
        b["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(
            save(&db, photos, &operator, "a", &b),
            Err((400, "invalid_answer"))
        );
        b["answers"][0]["value"] = json!("normal");
        let pending = save(&db, photos, &operator, "a", &b)?;
        let reject = json!({"id":pending["id"],"approve":false,"reviewer_name":"Lead","review_note":"Rejected","review_confirmed":true,"client_request_id":Uuid::new_v4().to_string()});
        assert_eq!(
            review(&db, &lead, "b", &reject)?,
            review(&db, &lead, "b", &reject)?
        );
        b["client_request_id"] = json!(Uuid::new_v4().to_string());
        let replacement = save(&db, photos, &operator, "a", &b)?;
        assert_ne!(pending["id"], replacement["id"]);
        review(
            &db,
            &lead,
            "b",
            &json!({"id":replacement["id"],"approve":true,"reviewer_name":"Lead","review_note":"Approved","review_confirmed":true}),
        )?;
        assert_eq!(save(&db, photos, &operator, "a", &b)?, replacement);
        b["client_request_id"] = json!(Uuid::new_v4().to_string());
        b["answers"][0]["note"] = json!("unsent changes");
        assert_eq!(
            save(&db, photos, &operator, "a", &b),
            Err((409, "record_changed"))
        );
        let visible = list(&db, "TW", "b", None)?;
        assert_eq!(visible.len(), 2);
        assert!(visible.iter().any(|r| r["id"] == replacement["id"]
            && r["approval_status"] == "approved"
            && r["answers"][0]["note"] == "partial"));
        assert!(visible
            .iter()
            .any(|r| r["id"] == pending["id"] && r["approval_status"] == "rejected"));
        Ok(())
    }
}
