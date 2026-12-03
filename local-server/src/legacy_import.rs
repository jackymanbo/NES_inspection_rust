use crate::{backup, internal};
use chrono::{DateTime, Datelike, Months, NaiveDate};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::File,
    io::Read,
    path::Path,
};
use uuid::Uuid;

#[path = "legacy_authority.rs"]
mod authority;
#[path = "legacy_cadre.rs"]
mod cadre;
#[path = "legacy_calendar.rs"]
mod calendar;
#[path = "legacy_catalog.rs"]
mod catalog;
#[path = "legacy_crane.rs"]
mod crane;
#[path = "legacy_daily.rs"]
mod daily;
#[path = "legacy_environment.rs"]
mod environment;
#[path = "legacy_maintenance.rs"]
mod maintenance;
#[path = "legacy_plants.rs"]
mod plants;
#[path = "legacy_reference.rs"]
mod reference;
#[path = "legacy_scrap.rs"]
mod scrap;
#[path = "legacy_settings.rs"]
mod settings;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const TABLES: &[&str] = &[
    "scale_months",
    "fire_daily_records",
    "fire_attachment_records",
    "inspection_records",
    "maintenance_records",
    "cadre_month_templates",
    "cadre_daily_records",
];

pub fn migrate(db: &mut Connection) -> crate::Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    let version = tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?;
    match version {
        crate::SCHEMA_VERSION => return Ok(()),
        20..=32 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    if version == 20 {
        tx.execute_batch(include_str!("migrations/021_legacy_import.sql"))
            .map_err(internal)?;
    }
    if version < 22 {
        tx.execute_batch(include_str!("migrations/022_legacy_daily.sql"))
            .map_err(internal)?;
    }
    if version < 23 {
        tx.execute_batch(include_str!("migrations/023_legacy_catalog.sql"))
            .map_err(internal)?;
    }
    if version < 24 {
        tx.execute_batch(include_str!("migrations/024_legacy_reference.sql"))
            .map_err(internal)?;
    }
    if version < 25 {
        tx.execute_batch(include_str!("migrations/025_legacy_environment.sql"))
            .map_err(internal)?;
    }
    if version < 26 {
        tx.execute_batch(include_str!("migrations/026_legacy_scrap.sql"))
            .map_err(internal)?;
    }
    if version < 27 {
        tx.execute_batch(include_str!("migrations/027_legacy_calendar.sql"))
            .map_err(internal)?;
    }
    if version < 28 {
        tx.execute_batch(include_str!("migrations/028_legacy_history.sql"))
            .map_err(internal)?;
    }
    if version < 29 {
        tx.execute_batch(include_str!(
            "migrations/029_legacy_maintenance_archive.sql"
        ))
        .map_err(internal)?;
    }
    if version < 30 {
        tx.execute_batch(include_str!("migrations/030_record_department.sql"))
            .map_err(internal)?;
    }
    if version < 31 {
        tx.execute_batch(include_str!("migrations/031_daily_equipment_identity.sql"))
            .map_err(internal)?;
    }
    if version < 32 {
        tx.execute_batch(include_str!(
            "migrations/032_maintenance_equipment_identity.sql"
        ))
        .map_err(internal)?;
    }
    tx.execute_batch(include_str!(
        "migrations/033_equipment_transfer_history.sql"
    ))
    .map_err(internal)?;
    let invalid_owner: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM records r LEFT JOIN departments d ON d.id=r.owning_department_id AND d.country_id=r.country_id WHERE d.id IS NULL UNION ALL SELECT 1 FROM maintenance_records r LEFT JOIN departments d ON d.id=r.owning_department_id AND d.country_id=r.country_id WHERE d.id IS NULL)",
        [], |row| row.get(0),
    ).map_err(internal)?;
    if invalid_owner {
        return Err((500, "record_department_backfill_failed"));
    }
    let missing_equipment_identity: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM records r LEFT JOIN daily_equipment_identity e ON e.record_id=r.id WHERE e.record_id IS NULL UNION ALL SELECT 1 FROM maintenance_records r LEFT JOIN maintenance_equipment_identity e ON e.record_id=r.id WHERE e.record_id IS NULL)", [], |row| row.get(0)).map_err(internal)?;
    if missing_equipment_identity {
        return Err((500, "equipment_identity_backfill_failed"));
    }
    tx.pragma_update(None, "user_version", crate::SCHEMA_VERSION)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err("JSON input exceeds size limit".into());
    }
    Ok(bytes)
}
fn string<'a>(v: &'a Value, field: &str) -> Result<&'a str> {
    v[field]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing or invalid {field}").into())
}
fn timestamp(v: &Value, field: &str) -> Result<()> {
    DateTime::parse_from_rfc3339(string(v, field)?)
        .map_err(|_| format!("invalid timestamp in {field}"))?;
    Ok(())
}
fn date(v: &Value, field: &str, monthly: bool) -> Result<NaiveDate> {
    let raw = string(v, field)?;
    let parsed =
        NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| format!("invalid {field}"))?;
    if parsed.to_string() != raw
        || !(2000..=2099).contains(&parsed.year())
        || (monthly && parsed.day() != 1)
    {
        return Err(format!("invalid {field}").into());
    }
    Ok(parsed)
}
fn mapped<'a>(map: &'a Value, group: &str, source: &str) -> Result<&'a str> {
    map[group]
        .get(source)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing {group} mapping for source ID {source}").into())
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

struct Source<'a> {
    country: &'a str,
    exported_at: &'a str,
    export_sha: &'a str,
    map: &'a Value,
}
impl Source<'_> {
    fn target(&self, db: &Connection, group: &str, id: &str) -> Result<String> {
        if self.map[group].get(id).is_some() {
            return Ok(mapped(self.map, group, id)?.to_owned());
        }
        let table = match group {
            "departments" => "departments",
            "groups" => "equipment_groups",
            "equipment" => "equipments",
            "forms" => "inspection_forms",
            _ => return Err("unsupported catalog mapping".into()),
        };
        db.query_row("SELECT mapped_key FROM legacy_import_rows WHERE source_country=? AND source_table=? AND source_key=?",params![self.country,table,id],|r|r.get(0))
            .optional()?.ok_or_else(||format!("missing {group} mapping or imported catalog row for source ID {id}").into())
    }

    fn account(&self, db: &Connection, source: &str) -> Result<String> {
        let account = if self.map["accounts"].get(source).is_some() {
            let mapped = mapped(self.map, "accounts", source)?.to_string();
            if authority::imported_code(db, source)?.is_some_and(|known| known != mapped) {
                return Err("explicit account link disagrees with imported identity".into());
            }
            mapped
        } else {
            authority::imported_code(db, source)?.ok_or_else(|| {
                format!("missing accounts mapping or imported account for source ID {source}")
            })?
        };
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE code=?)",
            [&account],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("mapped account not found in the destination".into());
        }
        Ok(account)
    }

    fn known_row(&self, db: &Connection, table: &str, key: &str, digest: &str) -> Result<bool> {
        let previous: Option<String> = db.query_row("SELECT row_sha256 FROM legacy_import_rows WHERE source_country=? AND source_table=? AND source_key=?",params![self.country,table,key],|r|r.get(0)).optional()?;
        match previous {
            None => Ok(false),
            Some(p) if p == digest => Ok(true),
            Some(_) => Err("source row or identity mapping differs from its earlier import".into()),
        }
    }
    fn track_row(
        &self,
        db: &Connection,
        table: &str,
        key: &str,
        target: &str,
        digest: &str,
    ) -> Result<()> {
        db.execute("INSERT INTO legacy_import_rows(source_country,source_table,source_key,mapped_key,row_sha256,export_sha256,exported_at) VALUES(?,?,?,?,?,?,?)",params![self.country,table,key,target,digest,self.export_sha,self.exported_at])?;
        Ok(())
    }

    fn insert(
        &self,
        db: &Connection,
        table: &str,
        row: &Value,
        seen: &mut BTreeSet<(String, String)>,
    ) -> Result<bool> {
        if string(row, "country_code")? != self.country {
            return Err("row belongs to another country".into());
        }
        let original_dept = string(row, "department_id")?;
        let dept = self.target(db, "departments", original_dept)?;
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM departments WHERE id=? AND country_id=?)",
            params![dept, self.country],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("mapped department not found in the destination country".into());
        }
        let scale = table == "scale_months";
        let daily = table == "fire_daily_records";
        let period = date(
            row,
            if scale {
                "month"
            } else if daily {
                "inspection_month"
            } else {
                "inspection_date"
            },
            scale || daily,
        )?;
        let month = period.format("%Y-%m").to_string();
        let source_key = if scale {
            json!([original_dept, period.to_string()]).to_string()
        } else {
            Uuid::parse_str(string(row, "id")?)
                .map_err(|_| "invalid fire id")?
                .to_string()
        };
        if !seen.insert((table.to_owned(), source_key.clone())) {
            return Err("duplicate source row".into());
        }
        let updated = self.account(db, string(row, "updated_by")?)?;
        let created = if scale {
            None
        } else {
            Some(self.account(db, string(row, "created_by")?)?)
        };
        let target_key = if scale {
            json!([dept, month]).to_string()
        } else {
            source_key.clone()
        };
        // Include mapped identities so reruns cannot silently reinterpret a row after changing the map.
        let row_sha = hash(&serde_json::to_vec(&json!([row, dept, updated, created]))?);
        if self.known_row(db, table, &source_key, &row_sha)? {
            return Ok(false);
        }
        timestamp(row, "updated_at")?;
        let updated_at = string(row, "updated_at")?;
        if scale {
            let revision = row["revision"]
                .as_i64()
                .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
                .ok_or("invalid scale revision")?;
            let last = period
                .checked_add_months(Months::new(1))
                .and_then(|d| d.pred_opt())
                .ok_or("invalid scale month")?;
            let zone = match self.country {
                "TW" => chrono_tz::Asia::Taipei,
                "VM" => chrono_tz::Asia::Ho_Chi_Minh,
                "MX" => chrono_tz::America::Mexico_City,
                _ => return Err("unsupported export country".into()),
            };
            let source_day = DateTime::parse_from_rfc3339(self.exported_at)?
                .with_timezone(&zone)
                .date_naive();
            if period > source_day {
                return Err("scale month is after the export date".into());
            }
            crate::scale::validate(
                &row["document"],
                &month,
                &source_day.to_string(),
                last.day() as u8,
            )
            .map_err(|e| e.1)?;
            db.execute(
                "INSERT INTO scale_months VALUES(?,?,?,?,?,?,?)",
                params![
                    self.country,
                    dept,
                    month,
                    row["document"].to_string(),
                    revision,
                    updated,
                    updated_at
                ],
            )
            .map_err(|e| conflict(e, "scale month"))?;
        } else {
            let date = period.to_string();
            let kind = if daily {
                1
            } else {
                row["form_type"]
                    .as_u64()
                    .filter(|t| matches!(t, 2 | 3))
                    .ok_or("invalid fire attachment type")?
            };
            let status = string(row, "status")?;
            if !matches!(status, "draft" | "submitted" | "confirmed") {
                return Err("invalid fire status".into());
            }
            timestamp(row, "created_at")?;
            if status == "confirmed" {
                timestamp(row, "confirmed_at")?;
                string(row, "manager_name")?;
                string(row, "manager_signature")?;
                string(row, "manager_disposition")?;
            } else if !row["confirmed_at"].is_null() {
                return Err("fire confirmation timestamp disagrees with status".into());
            }
            let area = string(row, "responsible_area")?;
            if area.chars().count() > 200 || string(row, "implementer_name")?.chars().count() > 100
            {
                return Err("invalid fire area or implementer".into());
            }
            let target_period = if daily { &month } else { &date };
            crate::fire::validate_legacy_entries(db, kind, row, target_period).map_err(|e| e.1)?;
            let mut payload = json!({"id":source_key,"country_code":self.country,"department_id":dept,"created_by":created,"updated_by":updated,"status":status,"form_type":kind,"responsible_area":area});
            for key in [
                "implementer_name",
                "entries",
                "created_at",
                "updated_at",
                "confirmed_at",
                "manager_name",
                "manager_signature",
                "manager_disposition",
                "owner_disposition",
                "owner_signature",
                "situation_report",
            ] {
                if let Some(v) = row.get(key) {
                    payload[key] = v.clone();
                }
            }
            payload[if daily {
                "inspection_month"
            } else {
                "inspection_date"
            }] = json!(date);
            db.execute(
                "INSERT INTO fire_records VALUES(?,?,?,?,?,?,?,1,?)",
                params![
                    source_key,
                    self.country,
                    dept,
                    kind,
                    target_period,
                    area,
                    status,
                    payload.to_string()
                ],
            )
            .map_err(|e| conflict(e, "fire record"))?;
        }
        self.track_row(db, table, &source_key, &target_key, &row_sha)?;
        Ok(true)
    }
}
fn insert_history(
    source: &Source<'_>,
    db: &Connection,
    table: &str,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    if string(row, "country_code")? != source.country {
        return Err("row belongs to another country".into());
    }
    let key = crate::legacy_history::source_key(&row["id"])?;
    if !seen.insert((table.to_string(), key.clone())) {
        return Err("duplicate legacy history ID".into());
    }
    let digest = hash(&serde_json::to_vec(row)?);
    if source.known_row(db, table, &key, &digest)? {
        return Ok(false);
    }
    use crate::legacy_history::{source_key, PLAN_TABLE, RECORD_TABLE};
    if table == PLAN_TABLE {
        for field in ["equipment_id", "assigned_department_id"] {
            if !row[field].is_null() {
                source_key(&row[field])?;
            }
        }
    } else if table == RECORD_TABLE {
        let plan_id = source_key(&row["plan_id"])?;
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM legacy_history WHERE country_id=? AND source_table=? AND source_key=?)",
            params![source.country, PLAN_TABLE, plan_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Err("missing same-country legacy maintenance plan".into());
        }
    }
    // The old maintenance table DDL is not part of this checkout. Preserve its
    // source payload; do not infer a local actor or merge it into active forms.
    let source_actor = match table {
        "audit_logs" => &row["account_id"],
        "import_jobs" => &row["imported_by"],
        _ => &Value::Null,
    };
    let actor = if source_actor.is_null() {
        None
    } else {
        let old = source_actor.as_str().ok_or("invalid history actor ID")?;
        if Uuid::parse_str(old)?.to_string() != old {
            return Err("noncanonical history actor ID".into());
        }
        if source.map["accounts"].get(old).is_some() || authority::imported_code(db, old)?.is_some()
        {
            Some(source.account(db, old)?)
        } else {
            None
        }
    };
    let (doc, excluded_photo_count) = crate::legacy_history::prepare(table, row)?;
    db.execute("INSERT INTO legacy_history(country_id,source_table,source_key,source_actor,actor_code,body,excluded_photo_count) VALUES(?,?,?,?,?,?,?)",params![source.country,table,key,source_actor.as_str(),actor,doc,excluded_photo_count])?;
    source.track_row(db, table, &key, &key, &digest)?;
    Ok(true)
}

fn conflict(error: rusqlite::Error, entity: &str) -> String {
    if error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
        format!("existing or conflicting {entity}; destination was not overwritten")
    } else {
        format!("could not write {entity}: {error}")
    }
}

pub fn run(
    mode: &str,
    data: &Path,
    export: &Path,
    mapping: &Path,
    photo_root: Option<&Path>,
) -> Result<()> {
    let apply = match mode {
        "check" => false,
        "apply" => true,
        _ => return Err("use import-legacy-forms check or apply".into()),
    };
    let bytes = read(export, 128 * 1024 * 1024)?;
    let doc: Value = serde_json::from_slice(&bytes)?;
    let map: Value = serde_json::from_slice(&read(mapping, 8 * 1024 * 1024)?)?;
    let country = string(&doc, "country_code")?;
    if !matches!(country, "TW" | "VM" | "MX") || string(&map, "country_code")? != country {
        return Err("mapping and export country must agree".into());
    }
    timestamp(&doc, "exported_at")?;
    let source_sha = hash(&bytes);
    let source = Source {
        country,
        exported_at: string(&doc, "exported_at")?,
        export_sha: &source_sha,
        map: &map,
    };
    let ordered = catalog::TABLES
        .iter()
        .chain(authority::TABLES.iter())
        .chain(settings::TABLES.iter())
        .chain(std::iter::once(&plants::TABLE))
        .chain(TABLES.iter())
        .chain(environment::TABLES.iter())
        .chain(crane::TABLES.iter())
        .chain(scrap::TABLES.iter())
        .chain(calendar::TABLES.iter())
        .chain(crate::legacy_history::TABLES.iter())
        .copied()
        .collect::<Vec<_>>();
    let tables = doc["tables"]
        .as_object()
        .filter(|t| {
            ordered.iter().any(|k| t.contains_key(*k))
                || t.contains_key(reference::TABLE)
                || t.keys().any(|k| scrap::quote_table(k))
        })
        .ok_or("no supported legacy form tables in export")?;
    backup::require_working_data(data)?;
    backup::require_kind(data, true)?;
    backup::require_kind(&data.join(backup::DATABASE), false)?;
    let _lock = backup::lock(data)?;
    let mut db = Connection::open_with_flags(
        data.join(backup::DATABASE),
        OpenFlags::SQLITE_OPEN_READ_WRITE,
    )?;
    db.pragma_update(None, "foreign_keys", true)?;
    if db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? != crate::SCHEMA_VERSION
    {
        return Err(
            "initialize or upgrade the isolated destination with this release before importing"
                .into(),
        );
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    calendar::require_snapshot(tables)?;
    let mut seen = BTreeSet::new();
    let mut results = BTreeMap::new();
    let mut photos = daily::Photos::default();
    for &table in &ordered {
        let Some(rows) = tables.get(table) else {
            continue;
        };
        let rows = rows
            .as_array()
            .ok_or_else(|| format!("{table} must be an array"))?;
        let mut new = 0;
        for (index, row) in rows.iter().enumerate() {
            let result = if catalog::TABLES.contains(&table) {
                catalog::insert(&source, &tx, table, row, &mut seen)
            } else if authority::TABLES.contains(&table) {
                authority::insert(&source, &tx, table, row, &mut seen)
            } else if settings::TABLES.contains(&table) {
                settings::insert(&source, &tx, row, &mut seen)
            } else if table == plants::TABLE {
                plants::insert(&source, &tx, row, &mut seen)
            } else if crate::legacy_history::TABLES.contains(&table) {
                insert_history(&source, &tx, table, row, &mut seen)
            } else if calendar::TABLES.contains(&table) {
                calendar::insert(&source, &tx, table, row, &mut seen)
            } else if scrap::TABLES.contains(&table) {
                scrap::insert(&source, &tx, table, row, &mut seen)
            } else if crane::TABLES.contains(&table) {
                crane::insert(&source, &tx, table, row, &mut seen)
            } else if environment::TABLES.contains(&table) {
                environment::insert(&source, &tx, table, row, &mut seen)
            } else if matches!(table, "cadre_month_templates" | "cadre_daily_records") {
                cadre::insert(&source, &tx, table, row, &mut seen)
            } else if table == "maintenance_records" {
                maintenance::insert(&source, &tx, row, &mut seen)
            } else if table == "inspection_records" {
                if string(row, "country_code")? != country {
                    Err("row belongs to another country".into())
                } else {
                    daily::insert(&source, &tx, row, &mut seen, &mut photos)
                }
            } else {
                source.insert(&tx, table, row, &mut seen)
            };
            new += usize::from(result.map_err(|e| format!("{table} row {}: {e}", index + 1))?);
        }
        results.insert(table, json!({"new":new,"already_imported":rows.len()-new}));
    }
    if let Some(quote_import) = scrap::quotes(&source, &tx, tables)? {
        results.insert("scrap_quote_scopes", quote_import);
    }
    let mut photo_refs = reference::References::collect(&tx, country)?;
    if let Some(rows) = tables.get(reference::TABLE) {
        let rows = rows
            .as_array()
            .ok_or("inspection_reference_photos must be an array")?;
        let root = photo_root.map(Path::canonicalize).transpose()?;
        if let Some(path) = &root {
            backup::require_kind(path, true)?;
        }
        let mut counts = [0, 0];
        for (i, row) in rows.iter().enumerate() {
            if let Some(new) = photo_refs
                .insert(&source, &tx, row, root.as_deref(), &mut photos)
                .map_err(|e| format!("{} row {}: {e}", reference::TABLE, i + 1))?
            {
                counts[usize::from(!new)] += 1;
            }
        }
        results.insert(reference::TABLE,json!({"new":counts[0],"already_imported":counts[1],"deferred_not_linked_to_form":photo_refs.deferred()}));
    }
    let unresolved = photo_refs.unresolved(&tx, country)?;
    let mut installed = Vec::new();
    let install = photos.prepare(data, apply, &mut installed);
    // Before commit the file list only contains files created by this invocation. A failed
    // commit can have an ambiguous outcome, so retain verified files for deterministic replay.
    if let Err(err) = install {
        for path in installed {
            let _ = std::fs::remove_file(path);
        }
        return Err(err);
    }
    if apply {
        tx.commit()?;
    } else {
        tx.rollback()?;
    }
    let ignored: Vec<_> = tables
        .keys()
        .filter(|k| {
            !ordered.contains(&k.as_str())
                && k.as_str() != reference::TABLE
                && !scrap::quote_table(k)
        })
        .collect();
    println!(
        "{}",
        json!({"mode":mode,"country":country,"export_sha256":source_sha,"tables":results,"not_imported_tables":ignored,"missing_form_photo_ids":unresolved})
    );
    Ok(())
}
