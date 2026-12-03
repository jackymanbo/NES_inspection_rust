use crate::{
    access::{resource_permissions, Scope},
    internal,
    receipt::Receipt,
    Result,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use uuid::Uuid;

const INVALID: (u16, &str) = (400, "invalid_maintenance");
const DENIED: (u16, &str) = (403, "forbidden");
const STALE: (u16, &str) = (409, "record_changed");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        12..=crate::SCHEMA_VERSION => return Ok(()),
        11 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/012_maintenance.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 12)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn workspace(db: &Connection, scope: &Scope, actor: &str) -> Result<(Vec<Value>, Value)> {
    let mut departments = db
        .prepare("SELECT id FROM departments WHERE country_id=? ORDER BY id")
        .map_err(internal)?;
    let ids = departments
        .query_map([&scope.country], |r| r.get::<_, String>(0))
        .map_err(internal)?;
    let mut records = Vec::new();
    let mut permissions = serde_json::Map::new();
    let mut query = db.prepare("SELECT r.payload,i.identity,upper(coalesce(json_extract(v.body,'$.source_filename'),'')||' '||coalesce(json_extract(v.body,'$.form_name'),'')) FROM maintenance_records r JOIN maintenance_equipment_identity i ON i.record_id=r.id JOIN form_versions v ON v.form_id=r.form_id AND v.version=r.form_version WHERE r.country_id=? AND r.owning_department_id=? ORDER BY r.updated_at DESC,r.id").map_err(internal)?;
    for id in ids {
        let id = id.map_err(internal)?;
        let [view, create, edit, approve] =
            resource_permissions(db, scope, actor, &id, "maintenance", false)?;
        if !view {
            continue;
        }
        let edit_items =
            resource_permissions(db, scope, actor, &id, "maintenance_settings", true)?[2];
        permissions.insert(
            id.clone(),
            json!({"view":view,"create":create,"edit":edit,"approve":approve,"edit_items":edit_items}),
        );
        for row in query
            .query_map(params![scope.country, id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(internal)?
        {
            let (record, identity, source) = row.map_err(internal)?;
            let mut record: Value = serde_json::from_str(&record).map_err(internal)?;
            record["owning_department_id"] = json!(id);
            record["equipment_identity"] = serde_json::from_str(&identity).map_err(internal)?;
            record["is_oil_replacement"] =
                json!(source.contains("QR158-03") || source.contains("QR158_03"));
            records.push(record);
        }
    }
    Ok((records, Value::Object(permissions)))
}

fn field<'a>(b: &'a Value, k: &str) -> Result<&'a str> {
    b[k].as_str().ok_or(INVALID)
}
fn trimmed(b: &Value, k: &str, limit: usize) -> Result<String> {
    Ok(field(b, k)?.trim().chars().take(limit).collect())
}
fn date<'a>(db: &Connection, b: &'a Value, k: &str) -> Result<&'a str> {
    let d = field(b, k)?;
    if d.is_empty()
        || d.len() == 10
            && db
                .query_row("SELECT coalesce(date(?1,'+0 days')=?1,0)", [d], |r| {
                    r.get::<_, bool>(0)
                })
                .map_err(internal)?
    {
        Ok(d)
    } else {
        Err(INVALID)
    }
}

pub fn save(db: &Connection, scope: &Scope, actor: &str, b: &Value) -> Result<Value> {
    let raw_id = field(b, "id")?;
    let id = Uuid::parse_str(raw_id)
        .ok()
        .filter(|v| {
            raw_id.len() == 36
                && v.get_version_num() == 4
                && v.get_variant() == uuid::Variant::RFC4122
        })
        .ok_or(INVALID)?
        .to_string();
    let equipment = field(b, "equipment_id")?;
    let form = field(b, "form_id")?;
    let status = field(b, "status")?;
    let confirm = match status {
        "draft" => false,
        "confirmed" => true,
        _ => return Err(INVALID),
    };
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let current_dept: String = tx.query_row("SELECT department_id FROM equipment WHERE id=? AND country_id=? AND nullif(json_extract(body,'$.archived_at'),'') IS NULL",params![equipment,scope.country],|r|r.get(0)).optional().map_err(internal)?.ok_or(DENIED)?;
    let (old, owner) = tx
        .query_row(
            "SELECT payload,form_version,owning_department_id FROM maintenance_records WHERE id=? AND country_id=?",
            params![id, scope.country],
            |r| Ok((Some((r.get::<_, String>(0)?, r.get::<_, String>(1)?)), r.get::<_, String>(2)?)),
        )
        .optional()
        .map_err(internal)?
        .unwrap_or((None, current_dept));
    let [view, create, edit, approve] =
        resource_permissions(&tx, scope, actor, &owner, "maintenance", false)?;
    if !view {
        return Err(DENIED);
    }
    let before: Value = match &old {
        Some((payload, _)) => serde_json::from_str(payload).map_err(internal)?,
        None => Value::Null,
    };
    if old.is_some()
        && (before["equipment_id"] != equipment
            || before["form_id"] != form
            || scope.role == "operator" && before["created_by"] != actor)
    {
        return Err(DENIED);
    }
    let review_only = old.is_some() && !edit && confirm && approve;
    if confirm && !approve {
        return Err(DENIED);
    }
    let receipt = Receipt::from_body(&scope.country, actor, "maintenance_save", b)?;
    if let Some(saved) = receipt
        .as_ref()
        .map(|r| r.lookup(&tx))
        .transpose()?
        .flatten()
    {
        if !create && !edit && !review_only {
            return Err(DENIED);
        }
        return Ok(saved);
    }
    if if old.is_some() {
        !edit && !review_only
    } else {
        !create
    } {
        return Err(DENIED);
    }
    if before["status"] == "confirmed" || before["updated_at"] != b["updated_at"] {
        return Err(STALE);
    }
    let year = b["year"]
        .as_i64()
        .filter(|y| (2000..=2100).contains(y))
        .ok_or(INVALID)?;
    let performer = trimmed(b, "performer_name", 100)?;
    if performer.is_empty() {
        return Err(INVALID);
    }
    let input = b["rows"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 500)
        .ok_or(INVALID)?;
    let (version, doc) = if review_only {
        if before["year"] != b["year"]
            || before["performer_name"] != b["performer_name"]
            || before["rows"] != b["rows"]
        {
            return Err(DENIED);
        }
        (old.as_ref().ok_or(DENIED)?.1.clone(), Value::Null)
    } else {
        let assigned: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM assignments WHERE equipment_id=? AND country_id=? AND kind='maintenance' AND form_id=?)",params![equipment,scope.country,form],|r|r.get(0)).map_err(internal)?;
        if !assigned {
            return Err((409, "form_not_assigned"));
        }
        let pinned = old.as_ref().map(|(_, v)| v);
        let (version, body): (String, String) = tx.query_row("SELECT version,body FROM form_versions WHERE form_id=?1 AND (version=?2 OR (?2 IS NULL AND is_current=1))",params![form,pinned],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or((409,"form_changed"))?;
        if pinned.is_none() && b["form_updated_at"] != version {
            return Err((409, "form_changed"));
        }
        (version, serde_json::from_str(&body).map_err(internal)?)
    };
    let (today,now): (String,String) = tx.query_row("SELECT date('now','+8 hours'),max(strftime('%Y-%m-%dT%H:%M:%fZ','now'),coalesce(strftime('%Y-%m-%dT%H:%M:%fZ',?,'+0.001 seconds'),''))",[before["updated_at"].as_str()],|r|Ok((r.get(0)?,r.get(1)?))).map_err(internal)?;
    let mut rows = Vec::with_capacity(input.len());
    for r in input {
        let index = r["item_index"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .ok_or(INVALID)?;
        let item = if review_only {
            r["item"].clone()
        } else {
            doc["items"]
                .as_array()
                .and_then(|v| v.get(index))
                .filter(|v| v.is_object())
                .cloned()
                .ok_or(INVALID)?
        };
        let cycle = field(r, "cycle_code")?;
        if !matches!(cycle, "W" | "M" | "Q" | "Y" | "E") {
            return Err(INVALID);
        }
        let cycle_text = trimmed(r, "cycle_text", 500)?;
        let start = date(&tx, r, "planned_start")?;
        let end = date(&tx, r, "planned_end")?;
        let done = date(&tx, r, "completed_date")?;
        if cycle_text.is_empty()
            || !start.is_empty() && start.get(..4).and_then(|y| y.parse::<i64>().ok()) != Some(year)
            || !start.is_empty() && !end.is_empty() && end < start
            || done > today.as_str()
            || confirm && (start.is_empty() || end.is_empty() || done.is_empty())
        {
            return Err(INVALID);
        }
        rows.push(json!({"item_index":index,"item":item,"cycle_code":cycle,"cycle_text":cycle_text,"planned_start":start,"planned_end":end,"completed_date":done,"note":trimmed(r,"note",2000)?}));
    }
    let created_by = before["created_by"].as_str().unwrap_or(actor);
    let record = json!({"id":id,"country_code":scope.country,"equipment_id":equipment,"form_id":form,"form_updated_at":version,"form_name":if old.is_some(){&before["form_name"]} else {&doc["form_name"]},"year":year,"rows":rows,"performer_name":performer,"status":status,"created_by":created_by,"updated_by":actor,"updated_at":now,"confirmed_at":confirm.then_some(&now)});
    let payload = record.to_string();
    if old.is_some() {
        tx.execute(
            "UPDATE maintenance_records SET year=?,status=?,updated_at=?,payload=? WHERE id=?",
            params![year, status, now, payload, id],
        )
        .map_err(internal)?;
    } else {
        if tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM maintenance_records WHERE id=?)",
                [&id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(internal)?
        {
            return Err(STALE);
        }
        tx.execute("INSERT INTO maintenance_records(id,country_id,equipment_id,form_id,form_version,year,status,created_by,updated_at,payload) VALUES(?,?,?,?,?,?,?,?,?,?)",params![id,scope.country,equipment,form,version,year,status,created_by,now,payload]).map_err(internal)?;
    }
    tx.execute("INSERT INTO maintenance_audit(record_id,actor,changed_at,before_doc,after_doc) VALUES(?,?,?,?,?)",params![id,actor,now,old.map(|(s,_)|s),payload]).map_err(internal)?;
    let response = json!({"record":record});
    if let Some(receipt) = receipt {
        receipt.save(&tx, &response)?;
    }
    tx.commit().map_err(internal)?;
    Ok(response)
}

pub fn save_oil_items(db: &Connection, scope: &Scope, actor: &str, b: &Value) -> Result<Value> {
    let id = field(b, "form_id")?;
    let expected = field(b, "form_updated_at")?;
    let items = b["items"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 500)
        .ok_or(INVALID)?;
    if !matches!(scope.role.as_str(), "admin" | "supervisor") {
        return Err(DENIED);
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let (version, raw): (String,String) = tx.query_row("SELECT v.version,v.body FROM forms f JOIN form_versions v ON v.form_id=f.id AND v.is_current=1 WHERE f.id=? AND f.country_id=? AND f.kind='maintenance'",params![id,scope.country],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or(DENIED)?;
    let mut form: Value = serde_json::from_str(&raw).map_err(internal)?;
    let is_oil = ["form_name", "source_filename"].iter().any(|key| {
        let s = form[key].as_str().unwrap_or_default().to_ascii_uppercase();
        s.contains("QR158-03") || s.contains("QR158_03")
    });
    if !is_oil {
        return Err(DENIED);
    }
    {
        let mut stmt = tx.prepare("SELECT DISTINCT e.department_id FROM assignments a JOIN equipment e ON e.id=a.equipment_id WHERE a.form_id=? AND a.country_id=? AND a.kind='maintenance'").map_err(internal)?;
        let mut assigned = false;
        for dept in stmt
            .query_map(params![id, scope.country], |r| r.get::<_, String>(0))
            .map_err(internal)?
        {
            assigned = true;
            let dept = dept.map_err(internal)?;
            if !resource_permissions(&tx, scope, actor, &dept, "maintenance_settings", true)?[2] {
                return Err(DENIED);
            }
        }
        if !assigned {
            return Err(DENIED);
        }
    }
    if expected != version {
        return Err((409, "form_changed"));
    }
    let old = form["items"].as_array().ok_or(INVALID)?;
    if items.len() < old.len() {
        return Err(INVALID);
    }
    let mut updated = Vec::with_capacity(items.len());
    for (i, row) in items.iter().enumerate() {
        let prior = old.get(i);
        let mut item = prior.cloned().unwrap_or_else(|| json!({"schedule":[]}));
        let mut cycle_changed = false;
        for key in ["name", "standard", "method", "cycle"] {
            let mut labels = serde_json::Map::new();
            for lang in ["zh", "en", "es", "vi"] {
                let s = row[key][lang]
                    .as_str()
                    .filter(|s| s.chars().count() <= 2000)
                    .ok_or(INVALID)?;
                if lang == "zh"
                    && (key == "name" || key == "cycle" && prior.is_none())
                    && s.trim().is_empty()
                {
                    return Err(INVALID);
                }
                if key == "cycle"
                    && s != prior
                        .and_then(|p| p[key][lang].as_str())
                        .unwrap_or_default()
                {
                    cycle_changed = true;
                }
                labels.insert(lang.to_owned(), json!(s));
            }
            item[key] = Value::Object(labels);
        }
        if cycle_changed {
            item["schedule"] = json!([]);
        }
        updated.push(item);
    }
    let stamp: String = tx.query_row("SELECT max(strftime('%Y-%m-%dT%H:%M:%fZ','now'),coalesce(strftime('%Y-%m-%dT%H:%M:%fZ',?,'+0.001 seconds'),''))",[&version],|r|r.get(0)).map_err(internal)?;
    form["items"] = json!(updated);
    form["updated_at"] = json!(stamp);
    tx.execute(
        "UPDATE form_versions SET is_current=0 WHERE form_id=? AND version=?",
        params![id, version],
    )
    .map_err(internal)?;
    tx.execute(
        "INSERT INTO form_versions VALUES(?,?,?,1)",
        params![id, stamp, form.to_string()],
    )
    .map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok(json!({"form":form}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintenance_roles_snapshots_and_receipts() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch("INSERT INTO accounts VALUES ('worker','operator','unused'),('reviewer','supervisor','unused'),('other','supervisor','unused'),('operator','operator','unused'),('supervisor','supervisor','unused');").map_err(internal)?;
        crate::init(&mut db)?;
        db.execute_batch(r#"
        INSERT OR REPLACE INTO country_grants VALUES ('worker','TW','dept','operator'),('reviewer','TW',NULL,'supervisor'),('other','TW',NULL,'supervisor');
        INSERT INTO resource_grants VALUES ('reviewer','TW','dept','maintenance',1,0,0,1);
        INSERT INTO forms VALUES ('pm','TW','maintenance');
        INSERT INTO form_versions VALUES ('pm','v1','{"form_name":"Annual PM","items":[{"name":{"zh":"source snapshot"}}]}',1);
        "#).map_err(internal)?;
        let worker = Scope::resolve(&db, "worker", "TW")?;
        let reviewer = Scope::resolve(&db, "reviewer", "TW")?;
        let other = Scope::resolve(&db, "other", "TW")?;
        let mut body = json!({"action":"maintenance_save","id":Uuid::new_v4().to_string(),"equipment_id":"eq","form_id":"pm","form_updated_at":"v1","year":2020,"status":"draft","performer_name":"Worker","rows":[{"item_index":0,"item":{"name":{"zh":"forged"}},"cycle_code":"M","cycle_text":"monthly","planned_start":"2020-01-01","planned_end":"2020-01-31","completed_date":"2020-01-05","note":"checked"}],"client_request_id":Uuid::new_v4().to_string()});
        assert_eq!(
            save(&db, &worker, "worker", &body),
            Err((409, "form_not_assigned"))
        );
        db.execute_batch("INSERT INTO assignments VALUES ('eq','pm','TW','maintenance'); UPDATE equipment SET body=json_set(body,'$.archived_at','2020-01-01') WHERE id='eq';").map_err(internal)?;
        assert_eq!(save(&db, &worker, "worker", &body), Err(DENIED));
        db.execute_batch(
            "UPDATE equipment SET body=json_remove(body,'$.archived_at') WHERE id='eq';",
        )
        .map_err(internal)?;
        body["rows"][0]["completed_date"] = json!("2100-01-01");
        assert_eq!(save(&db, &worker, "worker", &body), Err(INVALID));
        body["rows"][0]["completed_date"] = json!("2020-02-30");
        assert_eq!(save(&db, &worker, "worker", &body), Err(INVALID));
        body["rows"][0]["completed_date"] = json!("2020-01-05");
        let draft = save(&db, &worker, "worker", &body)?;
        assert_eq!(
            draft["record"]["rows"][0]["item"]["name"]["zh"],
            "source snapshot"
        );
        assert_eq!(save(&db, &worker, "worker", &body)?, draft);
        body["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(save(&db, &worker, "worker", &body), Err(STALE));
        db.execute_batch(r#"UPDATE form_versions SET is_current=0 WHERE form_id='pm'; INSERT INTO form_versions VALUES ('pm','v2','{"form_name":"Changed PM","items":[{"name":{"zh":"new labels"}}]}',1);"#).map_err(internal)?;
        body["updated_at"] = draft["record"]["updated_at"].clone();
        let updated = save(&db, &worker, "worker", &body)?;
        assert_eq!(updated["record"]["rows"], draft["record"]["rows"]);
        assert_ne!(
            updated["record"]["updated_at"],
            draft["record"]["updated_at"]
        );
        assert!(workspace(&db, &other, "other")?.0.is_empty());
        let [mut actual]: [Value; 1] = workspace(&db, &reviewer, "reviewer")?
            .0
            .try_into()
            .expect("one visible maintenance record");
        assert_eq!(actual["equipment_identity"]["equipment_code"], "TEST-01");
        assert_eq!(actual["owning_department_id"], "dept");
        assert_eq!(actual["is_oil_replacement"], false);
        for key in [
            "equipment_identity",
            "owning_department_id",
            "is_oil_replacement",
        ] {
            actual.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(actual, updated["record"]);
        let mut confirm = updated["record"].clone();
        confirm["status"] = json!("confirmed");
        confirm["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(save(&db, &worker, "worker", &confirm), Err(DENIED));
        confirm["performer_name"] = json!("Other");
        assert_eq!(save(&db, &reviewer, "reviewer", &confirm), Err(DENIED));
        confirm["performer_name"] = json!("Worker");
        let saved = save(&db, &reviewer, "reviewer", &confirm)?;
        assert_eq!(saved["record"]["status"], "confirmed");
        assert_eq!(save(&db, &reviewer, "reviewer", &confirm)?, saved);
        confirm["client_request_id"] = json!(Uuid::new_v4().to_string());
        assert_eq!(save(&db, &reviewer, "reviewer", &confirm), Err(STALE));
        migrate(&mut db)?;
        let [mut actual]: [Value; 1] = workspace(&db, &reviewer, "reviewer")?
            .0
            .try_into()
            .expect("one visible maintenance record");
        assert_eq!(actual["equipment_identity"]["equipment_code"], "TEST-01");
        assert_eq!(actual["owning_department_id"], "dept");
        assert_eq!(actual["is_oil_replacement"], false);
        for key in [
            "equipment_identity",
            "owning_department_id",
            "is_oil_replacement",
        ] {
            actual.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(actual, saved["record"]);
        Ok(())
    }
}
