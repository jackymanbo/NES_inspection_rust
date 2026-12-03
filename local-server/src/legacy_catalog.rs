use super::{conflict, hash, string, timestamp, Result, Source};
use chrono::DateTime;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) const TABLES: &[&str] = &[
    "departments",
    "equipment_groups",
    "equipments",
    "inspection_forms",
    "equipment_form_assignments",
];

fn copy_fields(to: &mut Value, from: &Value, fields: &[&str]) {
    for field in fields {
        if let Some(v) = from.get(*field) {
            to[*field] = v.clone();
        }
    }
}
fn names(to: &mut Value, row: &Value) -> Result<()> {
    string(row, "name_zh")?;
    copy_fields(to, row, &["name_zh", "name_en", "name_es", "name_vi"]);
    Ok(())
}
fn named_status(body: &mut Value, row: &Value, key: &str, fallback: bool) -> Result<()> {
    body[key] = match row.get(key) {
        None => json!(fallback),
        Some(v) if v.is_boolean() => v.clone(),
        _ => return Err(format!("invalid {key}").into()),
    };
    Ok(())
}
fn equipment_department(db: &Connection, country: &str, id: &str) -> Result<String> {
    db.query_row(
        "SELECT department_id FROM equipment WHERE country_id=? AND id=?",
        params![country, id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| "mapped equipment is not in destination country".into())
}
fn form_kind(row: &Value) -> Result<&str> {
    let kind = string(row, "kind")?;
    if !matches!(kind, "daily" | "maintenance") {
        return Err("invalid catalog form kind".into());
    }
    Ok(kind)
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
    if table == "equipment_form_assignments" {
        let old_equip = string(row, "equipment_id")?;
        let kind = form_kind(row)?;
        let form = source.target(db, "forms", string(row, "form_id")?)?;
        let equip = source.target(db, "equipment", old_equip)?;
        equipment_department(db, source.country, &equip)?;
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM forms WHERE country_id=? AND id=? AND kind=?)",
            params![source.country, form, kind],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("assignment form is not in destination country or has wrong kind".into());
        }
        let stamp = string(row, "assigned_at")?;
        let assigned = DateTime::parse_from_rfc3339(stamp).map_err(|_| "invalid assigned_at")?;
        let actor = Uuid::parse_str(string(row, "assigned_by")?)
            .map_err(|_| "invalid source assigned_by")?;
        let key = json!([old_equip, kind]).to_string();
        let mapped = json!([equip, kind]).to_string();
        let digest = hash(&serde_json::to_vec(&(row, &form, &equip))?);
        if !seen.insert((table.to_string(), key.clone())) {
            return Err("duplicate source row".into());
        }
        if source.known_row(db, table, &key, &digest)? {
            return Ok(false);
        }
        db.execute(
            "INSERT INTO assignments(equipment_id,form_id,country_id,kind) VALUES(?,?,?,?)",
            params![equip, form, source.country, kind],
        )
        .map_err(|e| conflict(e, "equipment assignment"))?;
        if kind == "daily" {
            db.execute(
                "UPDATE calendar_assignment_eligibility SET eligible_at=? WHERE equipment_id=?",
                params![assigned.timestamp(), equip],
            )?;
        }
        source.track_row(db, table, &key, &mapped, &digest)?;
        db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![json!({"assigned_at":stamp,"assigned_by":actor.to_string(),"assignment_source":row["assignment_source"]}).to_string(),source.country,table,key])?;
        return Ok(true);
    }

    let key = string(row, "id")?;
    let id = Uuid::parse_str(key)
        .map_err(|_| "invalid legacy catalog ID")?
        .to_string();
    if id != key {
        return Err("legacy catalog ID must be a canonical UUID".into());
    }
    if !seen.insert((table.to_string(), id.clone())) {
        return Err("duplicate source row".into());
    }
    let group = match table {
        "departments" => "departments",
        "equipment_groups" => "groups",
        "equipments" => "equipment",
        "inspection_forms" => "forms",
        _ => return Err("unsupported legacy catalog table".into()),
    };
    if source.map[group]
        .get(key)
        .is_some_and(|v| v.as_str() != Some(key))
    {
        return Err(format!("{group} contains an explicit mapping to another ID; omit the catalog row to link to an existing target").into());
    }
    let dept = if matches!(table, "equipment_groups" | "equipments") {
        Some(source.target(db, "departments", string(row, "department_id")?)?)
    } else {
        None
    };
    let group_id = if table == "equipments" && !row["equipment_group_id"].is_null() {
        Some(source.target(db, "groups", string(row, "equipment_group_id")?)?)
    } else {
        None
    };
    let digest = hash(&serde_json::to_vec(&(row, &dept, &group_id))?);
    if source.known_row(db, table, &id, &digest)? {
        return Ok(false);
    }
    let mut body = json!({"id":id,"country_code":source.country});
    match table {
        "departments" => {
            names(&mut body, row)?;
            named_status(&mut body, row, "is_active", true)?;
            named_status(&mut body, row, "in_equipment_directory", false)?;
            copy_fields(&mut body, row, &["code", "created_at", "updated_at"]);
            db.execute(
                "INSERT INTO departments VALUES(?,?,?)",
                params![id, source.country, body.to_string()],
            )
            .map_err(|e| conflict(e, "department"))?;
        }
        "equipment_groups" => {
            names(&mut body, row)?;
            named_status(&mut body, row, "is_active", true)?;
            copy_fields(&mut body, row, &["group_code", "created_at", "updated_at"]);
            body["department_id"] = json!(dept);
            db.execute(
                "INSERT INTO equipment_groups VALUES(?,?,?,?)",
                params![id, source.country, dept, body.to_string()],
            )
            .map_err(|e| conflict(e, "equipment group"))?;
        }
        "equipments" => {
            names(&mut body, row)?;
            let code = string(row, "equipment_code")?;
            let status = string(row, "status")?;
            if !matches!(status, "active" | "inactive" | "disabled") {
                return Err("unsupported equipment status".into());
            }
            if !row["archived_at"].is_null() {
                timestamp(row, "archived_at")?;
            }
            copy_fields(
                &mut body,
                row,
                &[
                    "equipment_code",
                    "status",
                    "archived_at",
                    "created_at",
                    "updated_at",
                    "machine_no",
                    "property_no",
                    "location",
                    "specification",
                    "manufacturer",
                    "model",
                ],
            );
            body["department_id"] = json!(dept);
            body["equipment_group_id"] = json!(group_id);
            if let Some(g) = group_id {
                let raw: String = db.query_row("SELECT body FROM equipment_groups WHERE id=? AND country_id=? AND department_id=?",params![g,source.country,dept],|r|r.get(0)).optional()?.ok_or("mapped equipment group is not in the same department and country")?;
                body["equipment_groups"] = serde_json::from_str(&raw)?;
            }
            db.execute(
                "INSERT INTO equipment VALUES(?,?,?,?,?)",
                params![id, source.country, dept, code, body.to_string()],
            )
            .map_err(|e| conflict(e, "equipment"))?;
            if !row["created_at"].is_null() {
                let created = DateTime::parse_from_rfc3339(string(row, "created_at")?)
                    .map_err(|_| "invalid equipment created_at")?;
                db.execute(
                    "UPDATE calendar_equipment_eligibility SET eligible_at=? WHERE equipment_id=?",
                    params![created.timestamp(), id],
                )?;
            }
        }
        "inspection_forms" => {
            let kind = form_kind(row)?;
            string(row, "equipment_name")?;
            timestamp(row, "updated_at")?;
            let stamp = string(row, "updated_at")?;
            let items = row["items"]
                .as_array()
                .filter(|v| (1..=200).contains(&v.len()))
                .ok_or("invalid legacy form items")?;
            if items
                .iter()
                .any(|item| !item.is_object() || !item["name"].is_object())
            {
                return Err("invalid legacy form question name".into());
            }
            copy_fields(
                &mut body,
                row,
                &[
                    "kind",
                    "department",
                    "source_department",
                    "equipment_group",
                    "equipment_name",
                    "equipment_code",
                    "machine_no",
                    "property_no",
                    "items",
                    "source_filename",
                    "source_sheet",
                    "form_name",
                    "content_key",
                    "updated_at",
                ],
            );
            db.execute(
                "INSERT INTO forms VALUES(?,?,?)",
                params![id, source.country, kind],
            )
            .map_err(|e| conflict(e, "inspection form"))?;
            db.execute(
                "INSERT INTO form_versions VALUES(?,?,?,1)",
                params![id, stamp, body.to_string()],
            )?;
        }
        _ => unreachable!(),
    }
    source.track_row(db, table, &id, &id, &digest)?;
    Ok(true)
}
