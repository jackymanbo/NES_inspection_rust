use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

// Tables selected by backend/admin-tools.ts. Empty is distinct from not exported.
const UI_TABLES: &[&str] = &[
    "scrap_months",
    "environment_sources",
    "environment_defaults",
    "environment_templates",
    "environment_records",
    "crane_monthly_templates",
    "company_calendars",
    "company_calendar_days",
    "calendar_auto_stops",
    "crane_inspection_records",
    "cadre_month_templates",
    "cadre_daily_records",
    "departments",
    "equipment_groups",
    "equipments",
    "inspection_forms",
    "equipment_form_assignments",
    "inspection_records",
    "maintenance_records",
    "inspection_reference_photos",
    "operator_accounts",
    "audit_logs",
    "import_jobs",
];
const SUPPLEMENTAL: &[&str] = &[
    "manufacturing_plants",
    "preventive_maintenance_plans",
    "preventive_maintenance_records",
    "scale_months",
    "fire_daily_records",
    "fire_attachment_records",
    "scrap_shared_quotes",
    "scrap_quote_versions",
    "scrap_quote_sheets",
    "scrap_department_merges",
    "scrap_detail_numbers",
    "scrap_detail_counters",
    "operator_account_country_access",
    "access_groups",
    "account_access_policies",
    "access_group_members",
    "navigation_settings",
];

fn safe_segment(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub(crate) fn resolve_photo(root: &Path, key: &str) -> Result<Option<PathBuf>> {
    let mut path = root.to_path_buf();
    let parts = key.split('/').collect::<Vec<_>>();
    if !parts.iter().all(|s| safe_segment(s)) || key.len() > 512 {
        return Err("invalid photo object path in export".into());
    }
    for (i, part) in parts.iter().enumerate() {
        path.push(part);
        let m = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        #[cfg(windows)]
        let is_link = {
            use std::os::windows::fs::MetadataExt;
            m.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let is_link = m.is_symlink();
        if is_link
            || (if i + 1 == parts.len() {
                !m.is_file()
            } else {
                !m.is_dir()
            })
        {
            return Err("unsafe photo source entry in export".into());
        }
    }
    Ok(Some(path))
}

fn fingerprint_photo(root: &Path, key: &str) -> Result<Option<(u64, String)>> {
    let Some(path) = resolve_photo(root, key)? else {
        return Ok(None);
    };
    let mut sha = Sha256::new();
    let size = io::copy(&mut fs::File::open(path)?, &mut sha)?;
    Ok(Some((size, format!("{:x}", sha.finalize()))))
}

fn preflight(source: &[u8], photos: &Path) -> Result<Value> {
    let document: Value = serde_json::from_slice(source)?;
    let country = document["country_code"]
        .as_str()
        .filter(|s| matches!(*s, "TW" | "VM" | "MX"))
        .ok_or("invalid legacy country_code")?;
    let exported_at = document["exported_at"]
        .as_str()
        .ok_or("missing exported_at")?;
    chrono::DateTime::parse_from_rfc3339(exported_at).map_err(|_| "invalid exported_at")?;
    let tables = document["tables"]
        .as_object()
        .filter(|t| !t.is_empty())
        .ok_or("missing exported table rows")?;
    let mut counts = BTreeMap::new();
    let mut keys = BTreeMap::new();
    let mut account_count = 0;
    for (table, rows) in tables {
        if !safe_segment(table) {
            return Err("invalid table identifier".into());
        }
        let rows = rows.as_array().ok_or("table value must be a row array")?;
        counts.insert(table, rows.len());
        let mut ids = BTreeSet::new();
        for row in rows {
            let row = row.as_object().ok_or("invalid row in legacy export")?;
            if row
                .get("country_code")
                .is_some_and(|v| !v.is_null() && v.as_str() != Some(country))
            {
                return Err(format!("row belongs to another country: {table}").into());
            }
            if let Some(id) = row.get("id").filter(|v| !v.is_null()) {
                if !ids.insert(id.to_string()) {
                    return Err(format!("duplicate row ID in {table}").into());
                }
            }
            if table == "operator_accounts" {
                account_count += 1;
            }
            if table == "inspection_reference_photos" {
                collect_photo(row, &mut keys)?;
            }
        }
    }
    let photo_root = photos.canonicalize()?;
    if !photo_root.is_dir() {
        return Err("photo source must be a directory".into());
    }
    let mut matches = BTreeMap::new();
    let mut missing = Vec::new();
    let mut wrong_size = Vec::new();
    for (key, expected_size) in keys {
        match fingerprint_photo(&photo_root, &key)? {
            None => missing.push(key),
            Some((bytes, sha256)) => {
                if expected_size.is_some_and(|n| n != bytes) {
                    wrong_size.push(key.clone());
                }
                matches.insert(key, json!({"bytes": bytes, "sha256": sha256}));
            }
        }
    }
    let absent = |list: &[&str]| {
        list.iter()
            .filter(|t| !tables.contains_key(**t))
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
    };
    Ok(
        json!({"mode":"preflight_only", "country":country, "exported_at":exported_at,
        "source_sha256":format!("{:x}",Sha256::digest(source)), "tables":counts,
        "missing_export_tables":absent(UI_TABLES), "missing_supplemental_tables":absent(SUPPLEMENTAL),
        "accounts_requiring_reset_plan":account_count, "crane_department_comparison":crane_departments(tables),
        "reference_photo_index":{
            "files":matches, "missing":missing, "size_mismatch":wrong_size
        }, "sqlite_written":false}),
    )
}

fn crane_departments(tables: &Map<String, Value>) -> Option<Value> {
    fn text<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
        row[key].as_str().filter(|s| !s.trim().is_empty())
    }
    let catalog: BTreeMap<_, _> = tables
        .get("equipments")?
        .as_array()?
        .iter()
        .filter_map(|row| Some((text(row, "id")?, text(row, "department_id")?)))
        .collect();
    let (mut same, mut different, mut unresolved) = (0, 0, 0);
    for row in tables.get("crane_inspection_records")?.as_array()? {
        let historical = text(row, "department_id");
        let current = text(row, "equipment_id").and_then(|id| catalog.get(id));
        match (historical, current) {
            (Some(earlier), Some(&now)) if earlier == now => same += 1,
            (Some(_), Some(_)) => different += 1,
            _ => unresolved += 1,
        }
    }
    Some(json!({"same":same,"different":different,"unresolved":unresolved}))
}

fn collect_photo(row: &Map<String, Value>, keys: &mut BTreeMap<String, Option<u64>>) -> Result<()> {
    let key = row
        .get("object_path")
        .and_then(Value::as_str)
        .ok_or("photo index row missing object_path")?;
    let size = row.get("size_bytes").and_then(Value::as_u64);
    if keys.insert(key.to_string(), size).is_some() {
        return Err("duplicate photo object path in export".into());
    }
    Ok(())
}

pub fn run(source: &Path, photos: &Path) -> Result<()> {
    const MAX_BYTES: u64 = 128 * 1024 * 1024;
    let mut input = Vec::new();
    fs::File::open(source)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut input)?;
    if input.len() as u64 > MAX_BYTES {
        return Err("legacy export exceeds the 128 MiB preflight limit".into());
    }
    let result = preflight(&input, photos)?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    for name in ["missing", "size_mismatch"] {
        if result["reference_photo_index"][name]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            return Err("legacy export contains missing or size-mismatched photo files".into());
        }
    }
    Ok(())
}
