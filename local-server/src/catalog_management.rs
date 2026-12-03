use crate::{
    access::{resource_permissions, Scope},
    internal, Result,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

const DENIED: (u16, &str) = (403, "forbidden");
const FORM: (u16, &str) = (400, "invalid_form");
const EQUIPMENT: (u16, &str) = (400, "invalid_equipment");
const STALE: (u16, &str) = (409, "record_changed");
const FORM_STALE: (u16, &str) = (409, "form_changed");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        13..=crate::SCHEMA_VERSION => return Ok(()),
        12 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/013_catalog_management.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 13)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

fn uid() -> String {
    Uuid::new_v4().to_string()
}
fn decoded(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(internal)
}
fn label<'a>(b: &'a Value, k: &str) -> &'a str {
    b[k].as_str().unwrap_or_default().trim()
}
fn clean(b: &Value, k: &str, n: usize) -> String {
    label(b, k).chars().take(n).collect()
}
fn stamp(db: &Connection, old: Option<&str>) -> Result<String> {
    db.query_row("SELECT max(strftime('%Y-%m-%dT%H:%M:%fZ','now'),coalesce(strftime('%Y-%m-%dT%H:%M:%fZ',?,'+0.001 seconds'),''))",[old],|r|r.get(0)).map_err(internal)
}
fn audit(
    db: &Connection,
    s: &Scope,
    actor: &str,
    op: &str,
    id: &str,
    before: &Value,
    after: &Value,
) -> Result<()> {
    db.execute("INSERT INTO catalog_audit(country_id,actor,action,target,before_doc,after_doc) VALUES(?,?,?,?,?,?)",params![s.country,actor,op,id,(!before.is_null()).then(||before.to_string()),(!after.is_null()).then(||after.to_string())]).map_err(internal)?;
    Ok(())
}
fn permitted(
    db: &Connection,
    s: &Scope,
    actor: &str,
    dept: &str,
    res: &str,
    idx: usize,
) -> Result<()> {
    let allowed = delete_or_legacy(db, s, actor, dept, res, idx)?;
    if allowed {
        Ok(())
    } else {
        Err(DENIED)
    }
}
fn delete_or_legacy(
    db: &Connection,
    s: &Scope,
    actor: &str,
    dept: &str,
    resource: &str,
    index: usize,
) -> Result<bool> {
    if index == 4 {
        if let Some(rights) = crate::access_groups::effective(db, s, actor, dept, resource)? {
            return Ok(rights[4]);
        }
    }
    Ok(resource_permissions(db, s, actor, dept, resource, true)?[index.min(2)])
}
fn dept_name(db: &Connection, s: &Scope, id: &str) -> Result<String> {
    db.query_row("SELECT json_extract(body,'$.name_zh') FROM departments WHERE country_id=? AND id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1",params![s.country,id],|r|r.get(0)).optional().map_err(internal)?.ok_or((400,"invalid_department"))
}
fn dept_id(db: &Connection, s: &Scope, name: &str) -> Result<Option<String>> {
    if name.is_empty() {
        return if s.role == "admin" {
            Ok(None)
        } else {
            Err(DENIED)
        };
    }
    let mut q=db.prepare("SELECT id FROM departments WHERE country_id=? AND json_extract(body,'$.name_zh')=? AND coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1 LIMIT 2").map_err(internal)?;
    let matches = q
        .query_map(params![s.country, name], |r| r.get::<_, String>(0))
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    if matches.len() != 1 {
        return Err((400, "invalid_department"));
    }
    Ok(matches.into_iter().next())
}
fn form_permission(
    db: &Connection,
    s: &Scope,
    actor: &str,
    name: &str,
    kind: &str,
    idx: usize,
) -> Result<()> {
    if let Some(id) = dept_id(db, s, name)? {
        permitted(
            db,
            s,
            actor,
            &id,
            if kind == "daily" {
                "daily_settings"
            } else {
                "maintenance_settings"
            },
            idx,
        )?;
    }
    Ok(())
}
fn check_assigned_departments(
    db: &Connection,
    s: &Scope,
    actor: &str,
    form_id: &str,
    kind: &str,
    permission: usize,
) -> Result<()> {
    if s.role == "admin" && s.department.is_none() {
        return Ok(());
    }
    let resource = if kind == "daily" {
        "daily_settings"
    } else {
        "maintenance_settings"
    };
    let mut query=db.prepare("SELECT DISTINCT e.department_id FROM assignments a JOIN equipment e ON e.id=a.equipment_id WHERE a.form_id=? AND a.country_id=?").map_err(internal)?;
    for dept in query
        .query_map(params![form_id, s.country], |r| r.get::<_, String>(0))
        .map_err(internal)?
    {
        permitted(db, s, actor, &dept.map_err(internal)?, resource, permission)?;
    }
    Ok(())
}
fn equipment(db: &Connection, s: &Scope, id: &str) -> Result<(String, Value)> {
    let (dept, raw) = db
        .query_row(
            "SELECT department_id,body FROM equipment WHERE id=? AND country_id=?",
            params![id, s.country],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(internal)?
        .ok_or(DENIED)?;
    Ok((dept, decoded(raw)?))
}
fn form(db: &Connection, s: &Scope, id: &str) -> Result<(String, String, Value)> {
    let (kind,version,raw)=db.query_row("SELECT f.kind,v.version,v.body FROM forms f JOIN form_versions v ON v.form_id=f.id AND v.is_current=1 WHERE f.id=? AND f.country_id=?",params![id,s.country],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).optional().map_err(internal)?.ok_or(DENIED)?;
    Ok((kind, version, decoded(raw)?))
}
fn equipment_group(db: &Connection, s: &Scope, dept: &str, name: &str) -> Result<Value> {
    if name.is_empty() {
        return Ok(Value::Null);
    }
    if let Some(body)=db.query_row("SELECT body FROM equipment_groups WHERE country_id=? AND department_id=? AND json_extract(body,'$.name_zh')=? ORDER BY id LIMIT 1",params![s.country,dept,name],|r|r.get::<_,String>(0)).optional().map_err(internal)? {return decoded(body);}
    let id = uid();
    let group = json!({"id":id,"name_zh":name,"department_id":dept,"is_active":true});
    db.execute(
        "INSERT INTO equipment_groups VALUES(?,?,?,?)",
        params![id, s.country, dept, group.to_string()],
    )
    .map_err(internal)?;
    Ok(group)
}
fn equipment_change(db: &Connection, s: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    let supplied_id = b["id"].as_str();
    let old = supplied_id.map(|id| equipment(db, s, id)).transpose()?;
    let before = old.as_ref().map(|x| &x.1).unwrap_or(&Value::Null);
    if let Some((dept, _)) = &old {
        permitted(
            db,
            s,
            actor,
            dept,
            "equipment",
            if op == "equipment_set_active" && b["active"] == false {
                4
            } else {
                2
            },
        )?;
    }
    let id = supplied_id.map(str::to_owned).unwrap_or_else(uid);
    let mut after = before.clone();
    if op == "equipment_set_active" {
        if old.is_none() || b.get("expected_archived_at").is_none() {
            return Err(EQUIPMENT);
        }
        let active = b["active"].as_bool().ok_or(EQUIPMENT)?;
        if before["archived_at"] != b["expected_archived_at"] {
            return Err(STALE);
        }
        if active == before["archived_at"].is_null() {
            return Ok(json!({"success":1,"id":id}));
        }
        after["archived_at"] = if active {
            Value::Null
        } else {
            json!(stamp(db, before["updated_at"].as_str())?)
        };
        after["updated_at"] = json!(stamp(db, before["updated_at"].as_str())?);
        db.execute(
            "UPDATE equipment SET body=? WHERE id=?",
            params![after.to_string(), id],
        )
        .map_err(internal)?;
    } else {
        let dept = label(b, "department_id");
        dept_name(db, s, dept)?;
        permitted(
            db,
            s,
            actor,
            dept,
            "equipment",
            if old.is_some() { 2 } else { 1 },
        )?;
        if let Some((old_dept, _)) = &old {
            if old_dept != dept {
                return Err((409, "equipment_department_locked"));
            }
            if before["updated_at"] != b["expected_updated_at"] {
                return Err(STALE);
            }
        }
        let code = label(b, "equipment_code");
        let name = clean(b, "equipment_name", 200);
        if code.is_empty()
            || code.len() > 50
            || !code
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            || name.is_empty()
        {
            return Err(EQUIPMENT);
        }
        let duplicate: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM equipment WHERE country_id=? AND code=? AND id<>?)",
                params![s.country, code, id],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if duplicate {
            return Err((409, "duplicate_equipment"));
        }
        let group = equipment_group(db, s, dept, &clean(b, "equipment_group", 200))?;
        if after.is_null() {
            after = json!({"id":id,"department_id":dept,"archived_at":null});
        }

        after["equipment_code"] = json!(code);
        after["name_zh"] = json!(name);
        after["machine_no"] = json!(clean(b, "machine_no", 200));
        after["property_no"] = json!(clean(b, "property_no", 200));
        after["equipment_group_id"] = group["id"].clone();
        after["equipment_groups"] = group;
        if &after == before {
            return Ok(json!({"success":1,"id":id,"equipment":after}));
        }
        after["updated_at"] = json!(stamp(db, before["updated_at"].as_str())?);
        if old.is_some() {
            db.execute(
                "UPDATE equipment SET code=?,body=? WHERE id=?",
                params![code, after.to_string(), id],
            )
            .map_err(internal)?;
        } else {
            db.execute(
                "INSERT INTO equipment VALUES(?,?,?,?,?)",
                params![id, s.country, dept, code, after.to_string()],
            )
            .map_err(internal)?;
        }
    }
    audit(db, s, actor, op, &id, before, &after)?;
    Ok(json!({"success":1,"id":id,"equipment":after}))
}
fn equipment_import(db: &Connection, s: &Scope, actor: &str, b: &Value) -> Result<Value> {
    let rows = b["rows"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 1000)
        .ok_or((400, "invalid_rows"))?;
    let mut seen = BTreeSet::new();
    for row in rows {
        let dept = label(row, "department");
        let code = label(row, "equipment_code");
        if dept.is_empty() || dept.chars().count() > 200 || code.is_empty() || !seen.insert(code) {
            return Err(EQUIPMENT);
        }
        let known: Option<(String, String, String)> = db
            .query_row(
                "SELECT id,department_id,body FROM equipment WHERE country_id=? AND code=?",
                params![s.country, code],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(internal)?;
        let dept_id = match dept_id(db, s, dept) {
            Ok(Some(id)) => id,
            Err((400, "invalid_department")) if s.role == "admin" => {
                let any:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND json_extract(body,'$.name_zh')=?)",params![s.country,dept],|r|r.get(0)).map_err(internal)?;
                if any {
                    return Err((400, "invalid_department"));
                }
                let id = uid();
                let doc = json!({"id":id,"code":format!("imp_{}",id),"name_zh":dept,"is_active":true,"in_equipment_directory":true});
                db.execute(
                    "INSERT INTO departments VALUES(?,?,?)",
                    params![id, s.country, doc.to_string()],
                )
                .map_err(internal)?;
                audit(
                    db,
                    s,
                    actor,
                    "department_import_create",
                    &id,
                    &Value::Null,
                    &doc,
                )?;
                id
            }
            Err(e) => return Err(e),
            Ok(None) => return Err((400, "invalid_department")),
        };
        let mut payload = json!({"department_id":dept_id,"equipment_code":code,
            "equipment_name":label(row,"equipment_name"),"equipment_group":label(row,"equipment_group"),
            "machine_no":label(row,"machine_no"),"property_no":label(row,"property_no")});
        if let Some((id, before_dept, raw)) = known {
            if dept_id != before_dept {
                return Err((409, "equipment_department_locked"));
            }
            let before = decoded(raw)?;
            payload["id"] = json!(id);
            payload["expected_updated_at"] = before["updated_at"].clone();
            if let Some(group) = before["equipment_groups"]["name_zh"].as_str() {
                payload["equipment_group"] = json!(group);
            }
        }
        equipment_change(db, s, actor, "equipment_mapping_import", &payload)?;
    }
    audit(
        db,
        s,
        actor,
        "equipment_import_complete",
        "equipment",
        &Value::Null,
        &json!({"source_filename":clean(b,"filename",200),"rows":rows.len()}),
    )?;
    Ok(json!({"success":rows.len(),"errors":[]}))
}
fn assignment(db: &Connection, s: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    let dept = label(b, "department_id");
    let name = dept_name(db, s, dept)?;
    let ids = b["equipment_ids"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 1000)
        .ok_or(EQUIPMENT)?;
    let ids = ids
        .iter()
        .map(|v| v.as_str().filter(|s| !s.is_empty()).ok_or(EQUIPMENT))
        .collect::<Result<BTreeSet<_>>>()?;
    let target = if op == "assignment_save" {
        Some(label(b, "form_id"))
    } else {
        None
    };
    let kind = if let Some(id) = target {
        let (kind, version, doc) = form(db, s, id)?;
        if label(&doc, "department") != name || doc["items"].as_array().is_none_or(Vec::is_empty) {
            return Err(DENIED);
        }
        if b["form_updated_at"] != version {
            return Err(FORM_STALE);
        }
        kind
    } else {
        let kind = label(b, "kind");
        if !matches!(kind, "daily" | "maintenance") {
            return Err((400, "invalid_kind"));
        }
        kind.into()
    };
    let expected = b["expected_assignments"].as_object().ok_or(EQUIPMENT)?;
    for id in &ids {
        let (owner, e) = equipment(db, s, id)?;
        if owner != dept || target.is_some() && !e["archived_at"].is_null() {
            return Err(DENIED);
        }
        let before: Option<String> = db
            .query_row(
                "SELECT form_id FROM assignments WHERE equipment_id=? AND kind=?",
                params![id, kind],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal)?;
        permitted(
            db,
            s,
            actor,
            dept,
            "assignment",
            if target.is_none() {
                4
            } else if before.is_some() {
                2
            } else {
                1
            },
        )?;
        if expected.get(*id) != Some(&json!(before)) {
            return Err(STALE);
        }
        if before.as_deref() == target {
            continue;
        }
        if let Some(form) = target {
            db.execute("INSERT INTO assignments VALUES(?,?,?,?) ON CONFLICT(equipment_id,kind) DO UPDATE SET form_id=excluded.form_id",params![id,form,s.country,kind]).map_err(internal)?;
        } else {
            db.execute(
                "DELETE FROM assignments WHERE equipment_id=? AND kind=?",
                params![id, kind],
            )
            .map_err(internal)?;
        }
        audit(
            db,
            s,
            actor,
            op,
            id,
            &json!({"kind":kind,"form_id":before}),
            &json!({"kind":kind,"form_id":target}),
        )?;
    }
    Ok(json!({"success":ids.len()}))
}

pub fn handle(db: &Connection, s: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    if !matches!(s.role.as_str(), "admin" | "supervisor") {
        return Err(DENIED);
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let result = match op {
        "equipment_save" | "equipment_set_active" => equipment_change(&tx, s, actor, op, b),
        "equipment_mapping_import" => equipment_import(&tx, s, actor, b),
        "assignment_save" | "assignment_remove" => assignment(&tx, s, actor, op, b),
        "form_save" | "form_delete" | "forms_import" => form_change(&tx, s, actor, op, b),
        _ => Err((404, "unsupported_action")),
    }?;
    tx.commit().map_err(internal)?;
    Ok(result)
}

const ITEM_LOCALES: [&str; 4] = ["zh", "en", "es", "vi"];
const ITEM_TEXT_FIELDS: [&str; 4] = ["name", "standard", "method", "cycle"];

fn same_item_text(a: &Value, b: &Value, field: &str) -> bool {
    ITEM_LOCALES
        .iter()
        .all(|lang| label(&a[field], lang) == label(&b[field], lang))
}

fn prior_schedule<'a>(old: &'a [Value], item: &Value) -> Option<&'a Value> {
    let mut matches = old.iter().filter(|x| same_item_text(x, item, "name"));
    let first = matches.next()?;
    matches
        .next()
        .is_none()
        .then(|| &first["schedule"])
        .filter(|value| value.is_array())
}

fn retained_photo<'a>(
    old: &'a [Value],
    incoming: &[Value],
    item: &Value,
) -> Result<Option<&'a Value>> {
    let mut exact = old
        .iter()
        .filter(|x| {
            ITEM_TEXT_FIELDS
                .iter()
                .all(|field| same_item_text(x, item, field))
        })
        .peekable();
    if exact.peek().is_some() {
        let mut ids = exact
            .filter_map(|x| x.get("reference_photo_id"))
            .filter(|x| x.is_string());
        let first = ids.next();
        if ids.any(|id| Some(id) != first) {
            return Err((409, "ambiguous_reference_photo"));
        }
        return Ok(first);
    }
    // A translation or standard can change on import. Match by title only if
    // it identifies exactly one item both before and after the import.
    let title = label(&item["name"], "zh");
    if incoming
        .iter()
        .filter(|x| clean(&x["name"], "zh", 5000) == title)
        .count()
        != 1
    {
        return Ok(None);
    }
    let mut named = old.iter().filter(|x| label(&x["name"], "zh") == title);
    let first = named.next();
    Ok(if named.next().is_none() {
        first
            .and_then(|x| x.get("reference_photo_id"))
            .filter(|x| x.is_string())
    } else {
        None
    })
}
fn normalize_items(
    raw: &Value,
    old: &[Value],
    may_attach: impl Fn(&Value) -> Result<bool>,
) -> Result<Value> {
    let rows = raw
        .as_array()
        .filter(|s| !s.is_empty() && s.len() <= 200)
        .ok_or(FORM)?;
    let mut items = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        if !row.is_object() {
            return Err(FORM);
        }
        let mut item = json!({"order":i+1});
        for key in ITEM_TEXT_FIELDS {
            let mut out = serde_json::Map::new();
            for lang in ITEM_LOCALES {
                out.insert(lang.into(), json!(clean(&row[key], lang, 5000)));
            }
            item[key] = Value::Object(out);
        }
        if label(&item["name"], "zh").is_empty() {
            return Err((400, "missing_item"));
        }
        if let Some(photo) = row.get("reference_photo_id") {
            if !photo.is_null()
                && !old
                    .iter()
                    .any(|x| x["reference_photo_id"] == *photo && photo.is_string())
                && !may_attach(photo)?
            {
                return Err(DENIED);
            }
            item["reference_photo_id"] = photo.clone();
        } else if let Some(photo) = retained_photo(old, rows, &item)? {
            item["reference_photo_id"] = photo.clone();
        }
        if let Some(schedule) = row.get("schedule").or_else(|| prior_schedule(old, &item)) {
            let entries = schedule
                .as_array()
                .filter(|a| a.len() <= 600)
                .ok_or((400, "invalid_schedule"))?;
            let mut clean = Vec::with_capacity(entries.len());
            for entry in entries {
                let month = entry["month"]
                    .as_u64()
                    .filter(|n| (1..=12).contains(n))
                    .ok_or((400, "invalid_schedule"))?;
                let cycle = label(entry, "cycle_code");
                if !matches!(cycle, "W" | "M" | "Q" | "Y") {
                    return Err((400, "invalid_schedule"));
                }
                clean.push(json!({"month":month,"cycle_code":cycle}));
            }
            item["schedule"] = json!(clean);
        }
        items.push(item);
    }
    Ok(json!(items))
}
fn find_named_form(
    db: &Connection,
    s: &Scope,
    kind: &str,
    dept: &str,
    name: &str,
) -> Result<Option<String>> {
    let mut q=db.prepare("SELECT f.id FROM forms f JOIN form_versions v ON v.form_id=f.id AND v.is_current=1 WHERE f.country_id=? AND f.kind=? AND coalesce(json_extract(v.body,'$.department'),'')=? AND json_extract(v.body,'$.form_name')=? LIMIT 2").map_err(internal)?;
    let found = q
        .query_map(params![s.country, kind, dept, name], |r| {
            r.get::<_, String>(0)
        })
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    if found.len() > 1 {
        return Err(FORM_STALE);
    }
    Ok(found.into_iter().next())
}
fn save_form(
    db: &Connection,
    s: &Scope,
    actor: &str,
    op: &str,
    raw: &Value,
    filename: &str,
    previewed: bool,
) -> Result<Value> {
    let kind = label(raw, "kind");
    let dept = label(raw, "department");
    if !matches!(kind, "daily" | "maintenance") || label(raw, "equipment_name").is_empty() {
        return Err(FORM);
    }
    let source_name = ["form_name", "source_sheet", "equipment_name"]
        .iter()
        .map(|key| label(raw, key))
        .find(|x| !x.is_empty())
        .ok_or(FORM)?;
    let mut name: String = source_name
        .chars()
        .take(180)
        .map(|x| if "\\/:*?\"<>|".contains(x) { '_' } else { x })
        .collect();
    if !name.to_ascii_lowercase().ends_with(".csv") {
        name.push_str(".csv");
    }
    let duplicate = find_named_form(db, s, kind, dept, &name)?;
    let explicit = if op == "form_save" || previewed {
        raw["id"].as_str().filter(|id| !id.is_empty())
    } else {
        None
    };
    if explicit.is_some() && duplicate.as_deref().is_some_and(|id| Some(id) != explicit) {
        return Err(FORM_STALE);
    }
    if (op == "form_save" || previewed) && explicit.is_none() && duplicate.is_some() {
        return Err(FORM_STALE);
    }
    let existing = explicit.or(duplicate.as_deref());
    form_permission(
        db,
        s,
        actor,
        dept,
        kind,
        if existing.is_some() { 2 } else { 1 },
    )?;
    let old = existing.map(|id| form(db, s, id)).transpose()?;
    let before = old.as_ref().map(|x| &x.2).unwrap_or(&Value::Null);
    let id = existing.map(str::to_owned).unwrap_or_else(uid);
    if let Some((old_kind, version, old_doc)) = &old {
        if old_kind != kind {
            return Err(FORM);
        }
        form_permission(db, s, actor, label(old_doc, "department"), kind, 2)?;
        check_assigned_departments(db, s, actor, &id, kind, 2)?;
        if explicit.is_some() && raw["updated_at"] != version.as_str() {
            return Err(FORM_STALE);
        }
        if label(old_doc, "department") != dept {
            let assigned: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM assignments WHERE form_id=?)",
                    [&id],
                    |r| r.get(0),
                )
                .map_err(internal)?;
            if assigned {
                return Err(FORM_STALE);
            }
        }
    }
    let items = normalize_items(
        &raw["items"],
        before["items"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default(),
        |key| crate::form_reference::may_attach(db, s, actor, &id, key),
    )?;
    let mut after = json!({"id":id,"kind":kind,"form_name":name,"department":dept,"items":items});
    for (key, limit) in [
        ("equipment_group", 200),
        ("equipment_name", 200),
        ("machine_no", 200),
        ("property_no", 200),
        ("source_department", 200),
        ("source_filename", 200),
        ("source_sheet", 100),
    ] {
        after[key] = json!(clean(raw, key, limit));
    }
    if label(&after, "source_filename").is_empty() {
        after["source_filename"] = json!(filename.chars().take(200).collect::<String>());
    }
    if old.is_some()
        && after
            .as_object()
            .is_some_and(|keys| keys.iter().all(|(k, v)| before[k] == *v))
    {
        return Ok(before.clone());
    }
    let changed = stamp(db, old.as_ref().map(|(_, version, _)| version.as_str()))?;
    after["updated_at"] = json!(changed);
    after["updated_by"] = json!(actor);
    if old.is_some() {
        db.execute(
            "UPDATE form_versions SET is_current=0 WHERE form_id=? AND is_current=1",
            [&id],
        )
        .map_err(internal)?;
    } else {
        db.execute(
            "INSERT INTO forms VALUES(?,?,?)",
            params![id, s.country, kind],
        )
        .map_err(internal)?;
    }
    db.execute(
        "INSERT INTO form_versions VALUES(?,?,?,1)",
        params![id, changed, after.to_string()],
    )
    .map_err(internal)?;
    audit(db, s, actor, op, &id, before, &after)?;
    Ok(after)
}
fn form_change(db: &Connection, s: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    if op == "form_delete" {
        let id = label(b, "id");
        let (kind, version, before) = form(db, s, id)?;
        form_permission(db, s, actor, label(&before, "department"), &kind, 4)?;
        check_assigned_departments(db, s, actor, id, &kind, 4)?;
        if b["expected_updated_at"] != version {
            return Err(FORM_STALE);
        }
        db.execute(
            "DELETE FROM assignments WHERE form_id=? AND country_id=?",
            params![id, s.country],
        )
        .map_err(internal)?;
        db.execute(
            "UPDATE form_versions SET is_current=0 WHERE form_id=? AND is_current=1",
            [id],
        )
        .map_err(internal)?;
        audit(db, s, actor, op, id, &before, &Value::Null)?;
        return Ok(json!({"success":1}));
    }
    if op == "form_save" {
        return Ok(json!({"success":1,"form":save_form(db,s,actor,op,&b["form"],"",false)?}));
    }
    let rows = b["forms"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 500)
        .ok_or((400, "invalid_rows"))?;
    let mut ids = BTreeSet::new();
    for row in rows {
        let saved = save_form(
            db,
            s,
            actor,
            op,
            row,
            label(b, "filename"),
            b["previewed"] == true,
        )?;
        if !ids.insert(label(&saved, "id").to_owned()) {
            return Err(FORM_STALE);
        }
    }
    Ok(json!({"success":rows.len()}))
}

pub fn extend_workspace(db: &Connection, s: &Scope, actor: &str, w: &mut Value) -> Result<()> {
    if !matches!(s.role.as_str(), "admin" | "supervisor") {
        return Ok(());
    }
    let mut capabilities = serde_json::Map::new();
    for dept in w["departments"].as_array().into_iter().flatten() {
        let id = label(dept, "id");
        let mut flags = serde_json::Map::new();
        if dept["in_equipment_directory"] == false {
            continue;
        }
        for resource in [
            "equipment",
            "assignment",
            "daily_settings",
            "maintenance_settings",
        ] {
            let [view, create, edit, _] = resource_permissions(db, s, actor, id, resource, true)?;
            if view {
                flags.insert(
                    resource.into(),
                    json!({"view":view,"create":create,"edit":edit,"delete":delete_or_legacy(db,s,actor,id,resource,4)?}),
                );
            }
        }
        if !flags.is_empty() {
            capabilities.insert(id.into(), Value::Object(flags));
        }
    }
    w["catalog_permissions"] = Value::Object(capabilities);
    let departments = w["departments"].as_array().cloned().unwrap_or_default();
    let known = w["forms"].as_array_mut().ok_or((500, "storage_error"))?;
    let mut query=db.prepare("SELECT v.body FROM forms f JOIN form_versions v ON v.form_id=f.id AND v.is_current=1 WHERE f.country_id=? ORDER BY f.id").map_err(internal)?;
    for raw in query
        .query_map([&s.country], |r| r.get::<_, String>(0))
        .map_err(internal)?
    {
        let f = decoded(raw.map_err(internal)?)?;
        let found = departments
            .iter()
            .find(|d| label(d, "name_zh") == label(&f, "department"));
        if let Some(d) = found {
            let id = label(d, "id");
            let res = if f["kind"] == "daily" {
                "daily_settings"
            } else {
                "maintenance_settings"
            };
            if (resource_permissions(db, s, actor, id, res, true)?[0]
                || resource_permissions(db, s, actor, id, "assignment", true)?[0])
                && !known.iter().any(|other| other["id"] == f["id"])
            {
                known.push(f);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn normalize_items(raw: &Value, old: &[Value]) -> Result<Value> {
        super::normalize_items(raw, old, |_| Ok(false))
    }

    #[test]
    fn form_items_keep_unambiguous_existing_metadata_after_reorder() -> Result<()> {
        let a = json!({"name":{"zh":"Checks A","en":"A"},"reference_photo_id":"existing-photo","schedule":[{"month":2,"cycle_code":"M"}]});
        let b = json!({"name":{"zh":"Checks B"}});
        let after = normalize_items(&json!([b,{"name":a["name"]}]), &[a.clone(), b.clone()])?;
        assert_eq!(after[1]["reference_photo_id"], a["reference_photo_id"]);
        assert_eq!(after[1]["schedule"], a["schedule"]);
        assert_eq!(after[1]["order"], 2);
        assert!(after[0].get("reference_photo_id").is_none());
        assert_eq!(
            normalize_items(
                &json!([{"name":a["name"]}]),
                &[
                    a.clone(),
                    json!({"name":a["name"],"reference_photo_id":"another-photo"})
                ]
            ),
            Err((409, "ambiguous_reference_photo"))
        );
        assert_eq!(
            normalize_items(
                &json!([{"name":a["name"],"reference_photo_id":"new-unowned-photo"}]),
                &[a.clone()]
            ),
            Err(DENIED)
        );
        let removed =
            normalize_items(&json!([{"name":a["name"],"reference_photo_id":null}]), &[a])?;
        assert_eq!(removed[0].get("reference_photo_id"), Some(&Value::Null));
        Ok(())
    }
}
