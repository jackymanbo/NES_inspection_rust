use crate::{access::Scope, internal, Result};
use rusqlite::{params, types::ValueRef, Connection, Transaction};
use serde_json::{json, Map, Value};

const TOO_LARGE: (u16, &str) = (413, "export_too_large");
const MAX_BYTES: usize = 24 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;
const INVALID_PAGE: (u16, &str) = (400, "invalid_export_page");
const MAX_OFFSET: i64 = 9_007_199_254_740_991 - 500;

#[derive(Clone, Copy)]
struct ExportPage {
    offset: i64,
    limit: i64,
}

impl ExportPage {
    fn from_request(table: &str, body: &Value) -> Result<Option<Self>> {
        if body.get("offset").is_none() && body.get("limit").is_none() {
            return Ok(None);
        }
        if table == "all" {
            return Err(INVALID_PAGE);
        }
        let number = |key, default, valid: std::ops::RangeInclusive<i64>| {
            body.get(key)
                .map_or(Some(default), Value::as_i64)
                .filter(|value| valid.contains(value))
                .ok_or(INVALID_PAGE)
        };
        Ok(Some(Self {
            offset: number("offset", 0, 0..=MAX_OFFSET)?,
            limit: number("limit", 500, 1..=500)?,
        }))
    }
}

struct Dataset {
    key: &'static str,
    sql: &'static str,
}
macro_rules! scoped {
    ($key:literal) => {
        scoped!($key, $key)
    };
    ($key:literal,$table:literal) => {
        Dataset {
            key: $key,
            sql: concat!(
                "SELECT t.* FROM ",
                $table,
                " t WHERE t.country_id=?1 ORDER BY t.rowid"
            ),
        }
    };
}
macro_rules! linked {
    ($table:literal,$fk:literal,$parent:literal) => {
        Dataset {
            key: $table,
            sql: concat!(
                "SELECT t.* FROM ",
                $table,
                " t JOIN ",
                $parent,
                " p ON p.id=t.",
                $fk,
                " WHERE p.country_id=?1 ORDER BY t.rowid"
            ),
        }
    };
}
// Only tables and columns approved for an unscoped country administrator. Never
// catalogue config, authentication hashes, session state, or replay receipts.
const DATASETS: &[Dataset] = &[
    scoped!("departments"),
    scoped!("equipment_groups"),
    scoped!("equipments", "equipment"),
    scoped!("inspection_forms", "forms"),
    linked!("form_versions", "form_id", "forms"),
    scoped!("equipment_form_assignments", "assignments"),
    scoped!("inspection_records", "records"),
    linked!("record_answers", "record_id", "records"),
    scoped!("maintenance_records"),
    scoped!("cadre_month_templates", "cadre_templates"),
    scoped!("cadre_daily_records", "cadre_records"),
    scoped!("scale_months"),
    Dataset {
        key: "fire_daily_records",
        sql: "SELECT t.* FROM fire_records t WHERE t.country_id=?1 AND kind=1 ORDER BY t.rowid",
    },
    Dataset {
        key: "fire_attachment_records",
        sql: "SELECT t.* FROM fire_records t WHERE t.country_id=?1 AND kind IN(2,3) ORDER BY t.rowid",
    },
    scoped!("crane_monthly_templates", "crane_templates"),
    scoped!("crane_inspection_records", "crane_records"),
    scoped!("environment_defaults", "legacy_environment_defaults"),
    scoped!("environment_sources"),
    scoped!("environment_templates"),
    scoped!("environment_records"),
    scoped!("scrap_months"),
    scoped!("scrap_quote_sheets"),
    scoped!("scrap_department_merges"),
    scoped!("scrap_detail_numbers"),
    scoped!("legacy_scrap_counter_floor"),
    scoped!("company_calendars"),
    scoped!("company_calendar_days"),
    scoped!("calendar_auto_stops"),
    scoped!("manufacturing_plants"),
    scoped!("manufacturing_plant_departments"),
    scoped!("navigation_settings"),
    scoped!("inspection_reference_photos", "form_reference_photos"),
    scoped!("crane_photos"),
    scoped!("environment_photos"),
    Dataset {
        key: "legacy_form_photo_objects",
        sql: "SELECT id,country_id,uploader,original_name,mime,size_bytes,sha256,created_at FROM legacy_form_photo_objects WHERE country_id=?1 ORDER BY rowid",
    },
    Dataset {
        key: "operator_accounts",
        sql: "SELECT code AS account_code,full_name,role,is_active,must_change_password,home_country AS country_code FROM accounts WHERE home_country=?1 ORDER BY code",
    },
    scoped!("operator_account_country_access", "country_grants"),
    scoped!("access_groups"),
    scoped!("access_group_departments"),
    scoped!("account_access_policies", "access_policies"),
    scoped!("access_group_members", "access_memberships"),
    scoped!("resource_grants"),
    scoped!("scrap_delete_grants"),
    Dataset {
        key: "audit_logs",
        sql: "SELECT source_key AS source_id,source_actor AS source_actor_id,actor_code AS local_account_code,body AS record,excluded_photo_count FROM legacy_history WHERE country_id=?1 AND source_table='audit_logs' ORDER BY seq",
    },
    Dataset {
        key: "import_jobs",
        sql: "SELECT source_key AS source_id,source_actor AS source_actor_id,actor_code AS local_account_code,body AS record,excluded_photo_count FROM legacy_history WHERE country_id=?1 AND source_table='import_jobs' ORDER BY seq",
    },
    Dataset {
        key: crate::legacy_history::PLAN_TABLE,
        sql: "SELECT source_key AS source_id,body AS record FROM legacy_history WHERE country_id=?1 AND source_table='preventive_maintenance_plans' ORDER BY seq",
    },
    Dataset {
        key: crate::legacy_history::RECORD_TABLE,
        sql: "SELECT source_key AS source_id,body AS record FROM legacy_history WHERE country_id=?1 AND source_table='preventive_maintenance_records' ORDER BY seq",
    },
    Dataset {
        key: "legacy_import_rows",
        sql: "SELECT source_table,source_key,mapped_key,row_sha256,export_sha256,exported_at,imported_at,source_detail FROM legacy_import_rows WHERE source_country=?1 ORDER BY rowid",
    },
    Dataset {
        key: "account_audit",
        sql: "SELECT id,actor,target,country_id,operation,CASE WHEN operation='country_access' THEN NULL ELSE detail END AS detail,changed_at FROM account_audit WHERE country_id=?1 ORDER BY id",
    },
    scoped!("access_audit"),
    scoped!("catalog_audit"),
    scoped!("company_calendar_audit"),
    scoped!("manufacturing_audit"),
    scoped!("scale_audit"),
    scoped!("cadre_audit"),
    scoped!("crane_template_audit"),
    scoped!("environment_audit"),
    scoped!("scrap_audit"),
    linked!("daily_audit", "record_id", "records"),
    linked!("fire_audit", "record_id", "fire_records"),
    linked!("crane_audit", "record_id", "crane_records"),
    linked!("maintenance_audit", "record_id", "maintenance_records"),
];

const STATUS_DATASETS: &[&str] = &[
    "departments",
    "equipment_groups",
    "equipments",
    "inspection_forms",
    "equipment_form_assignments",
    "inspection_records",
    "maintenance_records",
    "cadre_daily_records",
    "crane_inspection_records",
    "environment_records",
    "fire_daily_records",
    "fire_attachment_records",
    "scale_months",
    "scrap_months",
    "scrap_quote_sheets",
];

fn dataset_count(db: &Connection, dataset: &Dataset, country: &str) -> Result<i64> {
    let sql = format!("SELECT count(*) FROM ({})", dataset.sql);
    db.query_row(&sql, [country], |row| row.get(0))
        .map_err(internal)
}

fn database_status(db: &Connection, scope: &Scope) -> Result<Value> {
    let tx = Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Deferred)
        .map_err(internal)?;
    let schema_version: i64 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(internal)?;
    let mut counts = Map::new();
    for key in STATUS_DATASETS {
        let dataset = DATASETS
            .iter()
            .find(|d| d.key == *key)
            .ok_or((500, "status_dataset_missing"))?;
        counts.insert(
            (*key).to_string(),
            json!(dataset_count(&tx, dataset, &scope.country)?),
        );
    }
    tx.commit().map_err(internal)?;
    Ok(
        json!({"connected":true,"provider":"SQLite","schema_version":schema_version,"country_code":scope.country,
        "checked_at":chrono::Utc::now().to_rfc3339(),"counts":counts}),
    )
}

fn sql_value(value: ValueRef<'_>, name: &str) -> Result<Value> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(n) if !(-9_007_199_254_740_991..=9_007_199_254_740_991).contains(&n) => {
            json!(n.to_string())
        }
        ValueRef::Integer(n) => json!(n),
        ValueRef::Real(n) => json!(n),
        ValueRef::Text(raw) => {
            let s = std::str::from_utf8(raw).map_err(internal)?;
            let json_column = matches!(
                name,
                "body"
                    | "record"
                    | "item"
                    | "items"
                    | "payload"
                    | "document"
                    | "detail"
                    | "source_detail"
                    | "config"
                    | "permissions"
                    | "scope"
                    | "group_key"
                    | "before_json"
                    | "after_json"
                    | "before_doc"
                    | "after_doc"
                    | "before_body"
                    | "after_body"
                    | "previous"
                    | "next"
            );
            // Some audit schemas also use these names for plain text. Parse
            // objects/arrays only; dates, dates encoded as numbers, and IDs stay text.
            if (json_column || name == "name")
                && matches!(s.trim_start().as_bytes().first(), Some(b'{' | b'['))
            {
                serde_json::from_str(s).unwrap_or_else(|_| json!(s))
            } else {
                json!(s)
            }
        }
        ValueRef::Blob(_) => return Err((500, "unexpected_export_blob")),
    })
}

pub(crate) fn action(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    cmd: &str,
    b: &Value,
) -> Result<Value> {
    if scope.role != "admin" || scope.department.is_some() {
        return Err((403, "forbidden"));
    }
    if cmd == "database_status" {
        return database_status(db, scope);
    }
    if cmd == "admin_export_tables" {
        return Ok(
            json!({"tables":DATASETS.iter().map(|d|json!({"id":d.key})).collect::<Vec<_>>()}),
        );
    }
    let key = b["table"].as_str().ok_or((400, "invalid_export_table"))?;
    let page = ExportPage::from_request(key, b)?;
    let selected = if key == "all" {
        DATASETS
    } else {
        std::slice::from_ref(
            DATASETS
                .iter()
                .find(|d| d.key == key)
                .ok_or((400, "invalid_export_table"))?,
        )
    };
    let tx = Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)
        .map_err(internal)?;
    let mut byte_count = 0;
    let mut row_count = 0;
    let mut tables = Map::new();
    let mut headers = Map::new();
    let mut more = false;
    let mut total = None;
    for d in selected {
        let paged_sql;
        let (sql, bindings) = if let Some(page) = page {
            total = Some(dataset_count(&tx, d, &scope.country)?);
            paged_sql = format!("{} LIMIT ?2 OFFSET ?3", d.sql);
            (&*paged_sql, Some((page.limit + 1, page.offset)))
        } else {
            (d.sql, None)
        };
        let mut stmt = tx.prepare(sql).map_err(internal)?;
        let names = stmt
            .column_names()
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        let mut rows = match bindings {
            Some((limit, offset)) => stmt.query(params![&scope.country, limit, offset]),
            None => stmt.query([&scope.country]),
        }
        .map_err(internal)?;
        let mut data = Vec::new();
        while let Some(row) = rows.next().map_err(internal)? {
            if page.is_some_and(|page| data.len() == page.limit as usize) {
                more = true;
                break;
            }
            if row_count >= MAX_ROWS {
                return Err(TOO_LARGE);
            }
            let mut entry = Map::new();
            for (index, name) in names.iter().enumerate() {
                entry.insert(
                    name.clone(),
                    sql_value(row.get_ref(index).map_err(internal)?, name)?,
                );
            }
            let mut entry = Value::Object(entry);
            // A workbook or untrusted text field can carry an embedded data URL;
            // photos must remain local, and known credentials must not be exported.
            crate::legacy_history::clean_archive(&mut entry, &mut 0)
                .map_err(|_| (409, "export_requires_sanitized_data"))?;
            byte_count += entry.to_string().len() + 1;
            if byte_count > MAX_BYTES {
                return Err(TOO_LARGE);
            }
            row_count += 1;
            data.push(entry);
        }
        tables.insert(d.key.to_string(), json!(data));
        headers.insert(d.key.to_string(), json!(names));
    }
    let stamped = chrono::Utc::now().to_rfc3339();
    let pagination = page.map(|p| {
        json!({"offset":p.offset,"limit":p.limit,"total":total,
        "next_offset":more.then_some(p.offset+p.limit)})
    });
    let mut audit = json!({"table":key,"row_count":row_count});
    if let Some(page) = &pagination {
        audit["page"] = page.clone();
    }

    // Like the original, log the start of a paged export. Logging every
    // subsequent page would continually append to the audit table being exported.
    if page.is_none_or(|page| page.offset == 0) {
        crate::manufacturing::audit(
            &tx,
            &scope.country,
            actor,
            "data_export",
            key,
            &Value::Null,
            &audit,
        )?;
    }
    tx.commit().map_err(internal)?;
    let mut snapshot = json!({"format":"nes-local-export-v1","schema_version":crate::SCHEMA_VERSION,"country_code":scope.country,"exported_at":stamped,"row_count":row_count,"tables":tables,"columns":headers});
    if let Some(page) = pagination {
        snapshot["page"] = page;
    }
    Ok(snapshot)
}
