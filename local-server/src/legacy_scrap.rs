use super::{conflict, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(super) const TABLES: &[&str] = &[
    "scrap_department_merges",
    "scrap_detail_counters",
    "scrap_detail_numbers",
    "scrap_months",
];
const QUOTE_TABLES: [&str; 3] = [
    "scrap_quote_versions",
    "scrap_shared_quotes",
    "scrap_quote_sheets",
];
const LEDGER_QUOTE: &str = "scrap_quote_scope";
fn country(source: &Source<'_>, row: &Value) -> Result<()> {
    if string(row, "country_code")? != source.country {
        return Err("row belongs to another country".into());
    }
    Ok(())
}
fn month(row: &Value) -> Result<&str> {
    let m = string(row, "month")?;
    if !crate::scrap::month_valid(m) || !m.starts_with("20") {
        return Err("invalid scrap month".into());
    }
    Ok(m)
}
fn id<'a>(r: &'a Value, field: &str) -> Result<&'a str> {
    let raw = string(r, field)?;
    if Uuid::parse_str(raw)
        .map_err(|_| format!("invalid {field}"))?
        .to_string()
        != raw
    {
        return Err(format!("noncanonical {field}").into());
    }
    Ok(raw)
}
fn department(source: &Source<'_>, db: &Connection, row: &Value, field: &str) -> Result<String> {
    let d = source.target(db, "departments", string(row, field)?)?;
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=?)",
        params![source.country, d],
        |x| x.get::<_, bool>(0),
    )? {
        return Err("mapped scrap department not in destination country".into());
    }
    Ok(d)
}
fn positive(v: &Value, field: &str) -> Result<i64> {
    v[field]
        .as_i64()
        .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
        .ok_or_else(|| format!("invalid {field}").into())
}

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    table: &str,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    country(source, row)?;
    let c = source.country;
    let key = match table {
        "scrap_department_merges" => string(row, "primary_department")?,
        "scrap_detail_counters" => month(row)?,
        _ => id(row, "id")?,
    };
    if !seen.insert((table.to_string(), key.to_string())) {
        return Err("duplicate source row".into());
    }
    let mapped = match table {
        "scrap_department_merges" => vec![
            department(source, db, row, "primary_department")?,
            department(source, db, row, "secondary_department")?,
        ],
        "scrap_months" => {
            let mut v = vec![department(source, db, row, "department_id")?];
            if !row["merged_into"].is_null() {
                v.push(department(source, db, row, "merged_into")?);
            }
            v.push(source.account(db, string(row, "updated_by")?)?.to_owned());
            v
        }
        "scrap_detail_numbers" => vec![department(source, db, row, "department_id")?],
        _ => Vec::new(),
    };
    let digest = hash(&serde_json::to_vec(&(row, &mapped))?);
    if source.known_row(db, table, key, &digest)? {
        return Ok(false);
    }
    let mut target = key.to_string();
    match table {
        "scrap_department_merges" => {
            let [p, s] = mapped.as_slice() else {
                return Err("invalid scrap merge".into());
            };
            let overlap=db.query_row("SELECT EXISTS(SELECT 1 FROM scrap_department_merges WHERE country_id=?1 AND (primary_department IN (?2,?3) OR secondary_department IN (?2,?3)))",params![c,p,s],|r|r.get::<_,bool>(0))?;
            if p == s || overlap {
                return Err("overlapping or conflicting scrap department merge".into());
            }
            if !row["label"].is_object() {
                return Err("missing scrap merge label".into());
            }
            db.execute(
                "INSERT INTO scrap_department_merges VALUES(?,?,?)",
                params![c, p, s],
            )
            .map_err(|e| conflict(e, "scrap department merge"))?;
            target = p.clone();
        }
        "scrap_detail_counters" => {
            let n = positive(row, "last_number")?;
            db.execute(
                "INSERT INTO legacy_scrap_counter_floor VALUES(?,?,?)",
                params![c, key, n],
            )
            .map_err(|e| conflict(e, "scrap counter"))?;
        }
        "scrap_detail_numbers" => {
            let m = month(row)?;
            let n = positive(row, "serial")?;
            let group = row["group_key"]
                .as_array()
                .filter(|v| v.len() == 3 && v.iter().all(Value::is_string))
                .ok_or("invalid scrap group_key")?;
            let reference = string(row, "reference")?;
            if reference != format!("{c}-{}-{n:04}", m.replace('-', "")) {
                return Err("scrap detail reference disagrees with serial".into());
            }
            let floor:Option<i64>=db.query_row("SELECT last_number FROM legacy_scrap_counter_floor WHERE country_id=? AND month=?",params![c,m],|r|r.get(0)).optional()?;
            if !floor.is_some_and(|f| n <= f) {
                return Err("missing scrap counter or detail serial exceeds source counter".into());
            }
            db.execute(
                "INSERT INTO scrap_detail_numbers VALUES(?,?,?,?,?,?,?)",
                params![
                    key,
                    c,
                    mapped[0],
                    m,
                    serde_json::to_string(group)?,
                    n,
                    reference
                ],
            )
            .map_err(|e| conflict(e, "scrap detail number"))?;
        }
        "scrap_months" => {
            let m = month(row)?;
            let d = &mapped[0];
            let editor = mapped.last().ok_or("missing scrap editor")?;
            let merged = if mapped.len() == 3 {
                Some(mapped[1].as_str())
            } else {
                None
            };
            if let Some(p) = merged {
                if !db.query_row("SELECT EXISTS(SELECT 1 FROM scrap_department_merges WHERE country_id=? AND primary_department=? AND secondary_department=?)",params![c,p,d],|r|r.get::<_,bool>(0))? {return Err("scrap archive does not match declared department merge".into());}
            }
            timestamp(row, "updated_at")?;
            let rev = positive(row, "revision")?;
            let det = crate::scrap::legacy_details(&row["details"], false).map_err(|e| e.1)?;
            let cur = crate::scrap::currency(det, c);
            if !crate::scrap::currency_valid(cur) {
                return Err("invalid scrap currency".into());
            }
            crate::scrap::quotes(
                &row["quotes"],
                true,
                (400, "invalid imported monthly quotes"),
            )
            .map_err(|e| e.1)?;
            let lines = row["rows"]
                .as_array()
                .filter(|a| a.len() <= 500)
                .ok_or("invalid scrap monthly rows")?;
            let mut ids = BTreeSet::new();
            for line in lines {
                if !ids.insert(id(line, "id")?) {
                    return Err("duplicate scrap row ID".into());
                }
                let grp = json!([
                    string(line, "group_name")?,
                    string(line, "item")?,
                    line["scrap_no"].as_str().ok_or("invalid scrap_no")?
                ])
                .to_string();
                let weights = ["gross_weight", "tare_weight", "net_weight"].map(|key| {
                    crate::scrap::number(&line[key], 3, 100_000_000_000)
                        .ok_or("invalid scrap weight")
                });
                let [g, t, net] = weights;
                if g? - t? != net? {
                    return Err("scrap net weight does not match gross less tare".into());
                }
                let number = id(line, "detail_id")?;
                let r = string(line, "reference")?;
                let matched:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM scrap_detail_numbers n WHERE n.id=?1 AND n.country_id=?2 AND n.month=?3 AND n.group_key=?4 AND n.reference=?5 AND (n.department_id=?6 OR EXISTS(SELECT 1 FROM scrap_department_merges m WHERE m.country_id=?2 AND m.primary_department=?6 AND m.secondary_department=n.department_id)))",params![number,c,m,grp,r,d],|x|x.get(0))?;
                if !matched {
                    return Err("scrap row does not match an imported detail number".into());
                }
                string(line, "barrel_no")?;
                if !line["note"].is_string() {
                    return Err("invalid scrap note".into());
                }
            }
            let body = json!({"id":key,"country_code":c,"department_id":d,"merged_into":merged,"month":m,"revision":rev,"rows":lines,"quotes":row["quotes"],"details":det,"updated_at":row["updated_at"],"updated_by":editor});
            db.execute(
                "INSERT INTO scrap_months VALUES(?,?,?,?,?,?,?)",
                params![key, c, d, m, cur, rev, body.to_string()],
            )
            .map_err(|e| conflict(e, "scrap monthly document"))?;
        }
        _ => return Err("unsupported scrap source table".into()),
    }
    source.track_row(db, table, key, &target, &digest)?;
    if matches!(table, "scrap_department_merges" | "scrap_detail_numbers") {
        let detail = if table == "scrap_department_merges" {
            json!({"label":row["label"]})
        } else {
            json!({"created_at":row["created_at"]})
        };
        db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![detail.to_string(),c,table,key])?;
    }
    Ok(true)
}

#[derive(Default)]
struct QuoteScope<'a> {
    version: Option<&'a Value>,
    metadata: Option<&'a Value>,
    prices: BTreeMap<&'a str, &'a Value>,
}
pub(super) fn quote_table(key: &str) -> bool {
    QUOTE_TABLES.contains(&key)
}
pub(super) fn quotes(
    source: &Source<'_>,
    db: &Connection,
    tables: &Map<String, Value>,
) -> Result<Option<Value>> {
    if !QUOTE_TABLES.iter().any(|k| tables.contains_key(*k)) {
        return Ok(None);
    }
    let mut scopes: BTreeMap<(&str, &str), QuoteScope<'_>> = BTreeMap::new();
    for table in QUOTE_TABLES {
        let rows=tables.get(table).and_then(Value::as_array).ok_or("quote import requires versions, shared quotes and sheets arrays (use [] for a known-empty table)")?;
        for row in rows {
            country(source, row)?;
            let period = month(row)?;
            let currency = string(row, "currency")?;
            if !crate::scrap::currency_valid(currency) {
                return Err("invalid quote currency".into());
            }
            let scope = scopes.entry((period, currency)).or_default();
            let duplicate = match table {
                "scrap_quote_versions" => scope.version.replace(row).is_some(),
                "scrap_quote_sheets" => scope.metadata.replace(row).is_some(),
                _ => scope.prices.insert(string(row, "item")?, row).is_some(),
            };
            if duplicate {
                return Err("duplicate quote source row".into());
            }
        }
    }
    let mut new = 0;
    let mut replay = 0;
    for ((m, cur), scope) in scopes {
        let version = scope
            .version
            .ok_or("shared quote scope is missing its source revision")?;
        let rev = positive(version, "revision")?;
        let key = json!([m, cur]).to_string();
        let metadata = scope.metadata;
        let properties = metadata.map(|r| &r["details"]);
        let empty = json!({});
        let details =
            crate::scrap::legacy_details(properties.unwrap_or(&empty), true).map_err(|e| e.1)?;
        let mapped = metadata
            .and_then(|r| r["updated_by"].as_str())
            .map(|a| source.account(db, a))
            .transpose()?;
        if let Some(r) = metadata {
            timestamp(r, "updated_at")?;
        }
        let prices = json!(scope
            .prices
            .iter()
            .map(|(k, v)| json!({"item":k,"price":v["price"]}))
            .collect::<Vec<_>>());
        if scope.prices.values().any(|v| v.get("price").is_none()) {
            return Err("missing shared quote price field".into());
        }
        crate::scrap::quotes(&prices, true, (400, "invalid shared quote price"))
            .map_err(|e| e.1)?;
        let digest = hash(&serde_json::to_vec(&(
            version,
            metadata,
            &scope.prices,
            &mapped,
        ))?);
        if source.known_row(db, LEDGER_QUOTE, &key, &digest)? {
            replay += 1;
            continue;
        }
        let c = source.country;
        let sheet = json!({"country_code":c,"month":m,"currency":cur,"revision":rev,"quotes":prices,"details":details,
                        "updated_by":mapped,"updated_at":metadata.map(|r|&r["updated_at"])});
        db.execute(
            "INSERT INTO scrap_quote_sheets VALUES(?,?,?,?,?)",
            params![c, m, cur, rev, sheet.to_string()],
        )
        .map_err(|e| conflict(e, "scrap quote scope"))?;
        source.track_row(db, LEDGER_QUOTE, &key, &key, &digest)?;
        new += 1;
    }
    Ok(Some(
        json!({"new_scopes":new,"already_imported_scopes":replay}),
    ))
}
