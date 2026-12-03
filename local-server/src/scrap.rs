use crate::{
    access::{resource_permissions, Scope},
    internal,
    receipt::Receipt,
    text, Result,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

const INVALID: (u16, &str) = (400, "invalid_scrap");
const INVALID_QUOTE: (u16, &str) = (400, "invalid_scrap_quote");
const STALE: (u16, &str) = (409, "record_changed");
const DENIED: (u16, &str) = (403, "forbidden");
const DEFAULT_ITEMS: [&str; 10] = [
    "鐵屑",
    "鐵粒",
    "鐵花",
    "不良品",
    "調機品",
    "鐵皮/鐵牌/鐵線",
    "廠商下腳料",
    "白鐵",
    "鋁合金",
    "製程下腳料",
];
const DOC_FIELDS: [&str; 13] = [
    "application_date",
    "document_no",
    "vendor",
    "currency",
    "general_manager",
    "finance",
    "manager",
    "applicant",
    "executors",
    "actual_weight",
    "actual_price",
    "note",
    "source_filename",
];
const QUOTE_FIELDS: [&str; 5] = [
    "vendor",
    "document_no",
    "quote_date",
    "note",
    "source_filename",
];

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        11..=crate::SCHEMA_VERSION => return Ok(()),
        10 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/011_scrap.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 11)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}
fn decode(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(internal)
}
fn query(db: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Value> {
    db.query_row(sql, p, |r| r.get::<_, String>(0))
        .optional()
        .map_err(internal)?
        .map(|s| decode(&s))
        .transpose()
        .map(|v| v.unwrap_or_default())
}
fn list(db: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Vec<Value>> {
    let mut stmt = db.prepare(sql).map_err(internal)?;
    let rows = stmt
        .query_map(p, |r| r.get::<_, String>(0))
        .map_err(internal)?;
    rows.map(|r| decode(&r.map_err(internal)?)).collect()
}
pub(crate) fn month_valid(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() == 7
        && b.starts_with(b"20")
        && b[2..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && matches!(
            &b[5..],
            b"01"
                | b"02"
                | b"03"
                | b"04"
                | b"05"
                | b"06"
                | b"07"
                | b"08"
                | b"09"
                | b"10"
                | b"11"
                | b"12"
        )
}
pub(crate) fn currency_valid(v: &str) -> bool {
    matches!(v, "TWD" | "VND" | "MXN" | "USD" | "EUR" | "CNY" | "JPY")
}
fn currency_default(c: &str) -> &'static str {
    match c {
        "TW" => "TWD",
        "VM" => "VND",
        _ => "MXN",
    }
}
pub(crate) fn currency<'a>(doc: &'a Value, c: &str) -> &'a str {
    doc["currency"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| currency_default(c))
}
fn rev(v: &Value) -> i64 {
    v["revision"].as_i64().unwrap_or(0)
}
fn date_valid(db: &Connection, s: &str) -> Result<bool> {
    Ok(s.len() == 10
        && s.get(..7).is_some_and(month_valid)
        && db
            .query_row("SELECT coalesce(date(?1)=?1,0)", [s], |r| {
                r.get::<_, bool>(0)
            })
            .map_err(internal)?)
}
fn now(db: &Connection) -> Result<String> {
    db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })
    .map_err(internal)
}

// Store and compare integer ticks at the allowed precision; derive net weight on the server.
fn ticks(s: &str, digits: u32, bound: i64) -> Option<i64> {
    let (mantissa, exponent) = if let Some((a, b)) = s.split_once(['e', 'E']) {
        (a, b.parse::<i32>().ok()?)
    } else {
        (s, 0)
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|v| v.is_ascii_digit())
    {
        return None;
    }
    let n = format!("{whole}{fraction}").parse::<i64>().ok()?;
    let power = (digits as i32)
        .checked_add(exponent)?
        .checked_sub(fraction.len() as i32)?;
    let scaled = if power >= 0 {
        n.checked_mul(10i64.checked_pow(power as u32)?)?
    } else {
        let d = 10i64.checked_pow(power.checked_neg()? as u32)?;
        if n % d != 0 {
            return None;
        }
        n / d
    };
    (scaled <= bound).then_some(scaled)
}
pub(crate) fn number(v: &Value, digits: u32, bound: i64) -> Option<i64> {
    ticks(&v.as_number()?.to_string(), digits, bound)
}
fn as_json(n: i64, d: u32) -> Value {
    let p = 10i64.pow(d);
    if n % p == 0 {
        json!(n / p)
    } else {
        json!(n as f64 / p as f64)
    }
}
pub(crate) fn quotes(
    raw: &Value,
    empty: bool,
    err: (u16, &'static str),
) -> Result<Vec<(String, Option<i64>)>> {
    let arr = raw
        .as_array()
        .filter(|a| a.len() <= 100 && (empty || !a.is_empty()))
        .ok_or(err)?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for row in arr {
        let name = row["item"]
            .as_str()
            .filter(|s| !s.is_empty() && s.trim() == *s && s.chars().count() <= 100)
            .ok_or(err)?;
        if !seen.insert(name) {
            return Err(err);
        }
        let val = row.get("price").ok_or(err)?;
        out.push((
            name.to_owned(),
            if val.is_null() {
                None
            } else {
                Some(number(val, 4, 10_000_000_000).ok_or(err)?)
            },
        ));
    }
    Ok(out)
}
fn prices_json(items: impl IntoIterator<Item = (String, Option<i64>)>) -> Value {
    json!(items
        .into_iter()
        .map(|(item, price)| json!({"item":item,"price":price.map(|n|as_json(n,4))}))
        .collect::<Vec<_>>())
}
fn details<'a>(raw: &'a Value, allowed: &[&str], err: (u16, &'static str)) -> Result<&'a Value> {
    let fields = raw.as_object().ok_or(err)?;
    if fields.iter().any(|(k, v)| {
        !allowed.contains(&k.as_str()) || v.as_str().is_none_or(|s| s.chars().count() > 2000)
    }) {
        return Err(err);
    }
    Ok(raw)
}

pub(crate) fn legacy_details(raw: &Value, sheet: bool) -> Result<&Value> {
    details(
        raw,
        if sheet { &QUOTE_FIELDS } else { &DOC_FIELDS },
        if sheet { INVALID_QUOTE } else { INVALID },
    )
}
pub fn department_access(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    id: &str,
) -> Result<(String, [bool; 4])> {
    if !matches!(scope.role.as_str(), "admin" | "supervisor") {
        return Ok((id.into(), [false; 4]));
    }
    let c = &scope.country;
    let pair:Option<(String,String)>=db.query_row("SELECT primary_department,secondary_department FROM scrap_department_merges WHERE country_id=?1 AND (primary_department=?2 OR secondary_department=?2)",params![c,id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
    let mut members = vec![id.to_owned()];
    let primary = if let Some((a, b)) = pair {
        members = vec![a.clone(), b];
        a
    } else {
        id.into()
    };
    let is_active:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE id=? AND country_id=? AND coalesce(json_extract(body,'$.is_active'),1)=1)",params![primary,c],|r|r.get(0)).map_err(internal)?;
    if !is_active {
        return Ok((primary, [false; 4]));
    }
    let mut out = [false; 4];
    for dept in members {
        let [view, create, edit, _] =
            resource_permissions(db, scope, actor, &dept, "scrap", false)?;
        let delete:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM scrap_delete_grants WHERE account_code=? AND country_id=? AND department_id=?)",params![actor,c,dept],|r|r.get(0)).map_err(internal)?;
        out[0] |= view;
        out[1] |= create;
        out[2] |= edit;
        let delete = crate::access_groups::effective(db, scope, actor, &dept, "scrap")?
            .map_or(delete, |rights| rights[4]);
        out[3] |= view && (scope.role == "admin" || delete);
    }
    Ok((primary, out))
}
pub fn workspace(db: &Connection, scope: &Scope, actor: &str) -> Result<(Vec<Value>, Value)> {
    if !matches!(scope.role.as_str(), "admin" | "supervisor") {
        return Ok((Vec::new(), json!({})));
    }
    let c = scope.country.as_str();
    let mut departments = Vec::new();
    let mut rights = json!({});
    let mut seen = HashSet::new();
    for id in list(
        db,
        "SELECT json_quote(id) FROM departments WHERE country_id=? ORDER BY id",
        [c],
    )? {
        let (primary, [view, create, edit, delete]) =
            department_access(db, scope, actor, id.as_str().unwrap_or_default())?;
        if !view || !seen.insert(primary.clone()) {
            continue;
        }
        let body = query(
            db,
            "SELECT body FROM departments WHERE id=? AND country_id=?",
            params![primary, c],
        )?;
        rights[&primary] = json!({"view":view,"create":create,"edit":edit,"delete":delete});
        departments.push(body);
    }
    Ok((departments, rights))
}
fn sheet(db: &Connection, c: &str, m: &str, cur: &str) -> Result<Value> {
    let v = query(
        db,
        "SELECT payload FROM scrap_quote_sheets WHERE country_id=? AND month=? AND currency=?",
        params![c, m, cur],
    )?;
    Ok(if v.is_null() {
        json!({"month":m,"currency":cur,"revision":0,"details":{},"quotes":[]})
    } else {
        v
    })
}
fn current_doc(db: &Connection, c: &str, d: &str, m: &str) -> Result<Value> {
    query(
        db,
        "SELECT payload FROM scrap_months WHERE country_id=? AND department_id=? AND month=?",
        params![c, d, m],
    )
}
fn audit(
    db: &Connection,
    c: &str,
    actor: &str,
    action: &str,
    target: &str,
    before: &Value,
    after: &Value,
    stamp: &str,
) -> Result<()> {
    db.execute("INSERT INTO scrap_audit(country_id,actor,operation,target,revision,changed_at,before_json,after_json) VALUES(?,?,?,?,?,?,?,?)",params![c,actor,action,target,rev(after),stamp,(!before.is_null()).then(||before.to_string()),after.to_string()]).map_err(internal)?;
    Ok(())
}
fn refreshed(raw: &Value, price: &BTreeMap<String, Option<i64>>, append: bool) -> Result<Value> {
    let mut out = quotes(raw, true, INVALID)?;
    let mut seen = HashSet::new();
    for row in &mut out {
        row.1 = price.get(&row.0).copied().flatten();
        seen.insert(row.0.clone());
    }
    if append {
        for (name, val) in price {
            if seen.insert(name.clone()) {
                out.push((name.clone(), *val));
            }
        }
        if seen.insert("製程下腳料".into()) {
            out.push(("製程下腳料".into(), None));
        }
    }
    Ok(prices_json(out))
}
fn find_number(db: &Connection, c: &str, d: &str, m: &str, key: &str) -> Result<(String, String)> {
    if let Some(row)=db.query_row("SELECT id,reference FROM scrap_detail_numbers WHERE country_id=? AND department_id=? AND month=? AND group_key=?",params![c,d,m,key],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?{return Ok(row);}
    let serial:i64=db.query_row("SELECT max(coalesce((SELECT max(serial) FROM scrap_detail_numbers WHERE country_id=?1 AND month=?2),0),coalesce((SELECT last_number FROM legacy_scrap_counter_floor WHERE country_id=?1 AND month=?2),0))+1",params![c,m],|r|r.get(0)).map_err(internal)?;
    let id = Uuid::new_v4().to_string();
    let reference = format!("{c}-{}-{serial:04}", m.replace('-', ""));
    db.execute(
        "INSERT INTO scrap_detail_numbers VALUES(?,?,?,?,?,?,?)",
        params![id, c, d, m, key, serial, reference],
    )
    .map_err(internal)?;
    Ok((id, reference))
}
fn normalized_rows(
    db: &Connection,
    c: &str,
    d: &str,
    m: &str,
    b: &Value,
    old: &Value,
    available: &HashSet<&str>,
    rights: [bool; 4],
) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut ids = HashSet::new();
    let existing = old["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| Some((row["id"].as_str()?, row)))
        .collect::<HashMap<_, _>>();
    for row in b
        .as_array()
        .filter(|rows| rows.len() <= 500)
        .ok_or(INVALID)?
    {
        let id = row["id"]
            .as_str()
            .filter(|id| Uuid::parse_str(id).is_ok_and(|uid| uid.to_string() == *id))
            .ok_or(INVALID)?;
        if !ids.insert(id) {
            return Err(INVALID);
        }
        let mut clean = json!({"id":id});
        for field in ["group_name", "item", "barrel_no", "scrap_no", "note"] {
            let v = row[field]
                .as_str()
                .filter(|s| s.chars().count() <= 500)
                .ok_or(INVALID)?;
            clean[field] = json!(v);
        }
        if clean["group_name"].as_str().unwrap().trim().is_empty()
            || clean["barrel_no"].as_str().unwrap().trim().is_empty()
            || !available.contains(clean["item"].as_str().unwrap())
        {
            return Err(INVALID);
        }
        let gross = number(&row["gross_weight"], 3, 100_000_000_000).ok_or(INVALID)?;
        let tare = number(&row["tare_weight"], 3, 100_000_000_000).ok_or(INVALID)?;
        if gross < tare {
            return Err(INVALID);
        }
        clean["gross_weight"] = as_json(gross, 3);
        clean["tare_weight"] = as_json(tare, 3);
        if let Some(w) = row.get("welfare_committee") {
            if !matches!(w.as_str(), Some("yes" | "no")) {
                return Err(INVALID);
            }
            clean["welfare_committee"] = w.clone();
        }
        if let Some(prior) = existing.get(id) {
            let mut comparable = (*prior).clone();
            for k in ["net_weight", "reference", "detail_id", "legacy_reference"] {
                comparable.as_object_mut().unwrap().remove(k);
            }
            if !rights[2] && comparable != clean {
                return Err(DENIED);
            }
            if let Some(v) = prior.get("legacy_reference") {
                clean["legacy_reference"] = v.clone();
            }
        } else if !rights[1] {
            return Err(DENIED);
        }
        let key = json!([clean["group_name"], clean["item"], clean["scrap_no"]]).to_string();
        let same = existing.get(id).filter(|prior| {
            ["group_name", "item", "scrap_no"]
                .iter()
                .all(|k| prior[*k] == clean[*k])
        });
        let keep = if let Some(prior) = same {
            db.query_row("SELECT id,reference FROM scrap_detail_numbers WHERE id=? AND country_id=? AND month=? AND group_key=?",params![prior["detail_id"].as_str(),c,m,key],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?
        } else {
            None
        };
        let (detail, reference) = match keep {
            Some(v) => v,
            None => find_number(db, c, d, m, &key)?,
        };

        clean["detail_id"] = json!(detail);
        clean["reference"] = json!(reference);
        clean["net_weight"] = as_json(gross - tare, 3);
        out.push(clean);
    }
    if !rights[3] && existing.keys().any(|id| !ids.contains(id)) {
        return Err(DENIED);
    }
    Ok(out)
}
fn save_doc(db: &Connection, c: &str, d: &str, m: &str, cur: &str, v: &Value) -> Result<()> {
    db.execute("INSERT INTO scrap_months VALUES(?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET currency=excluded.currency,revision=excluded.revision,payload=excluded.payload",params![v["id"].as_str(),c,d,m,cur,rev(v),v.to_string()]).map_err(internal)?;
    Ok(())
}

pub fn handle(db: &Connection, scope: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    if !matches!(scope.role.as_str(), "admin" | "supervisor") {
        return Err(DENIED);
    }
    let c = scope.country.as_str();
    let month = text(b, "month")?;
    let quote_op = matches!(op, "scrap_quotes_get" | "scrap_quotes_save");
    if !month_valid(month) {
        return Err(if quote_op { INVALID_QUOTE } else { INVALID });
    }
    if quote_op {
        let cur = text(b, "currency")?;
        if !currency_valid(cur) {
            return Err(INVALID_QUOTE);
        }
        if scope.role != "admin" {
            if op == "scrap_quotes_save" {
                return Err(DENIED);
            }
            let departments = list(
                db,
                "SELECT json_quote(id) FROM departments WHERE country_id=?",
                [c],
            )?;
            let mut visible = false;
            for d in departments {
                if department_access(db, scope, actor, d.as_str().unwrap_or_default())?.1[0] {
                    visible = true;
                    break;
                }
            }
            if !visible {
                return Err(DENIED);
            }
        }
        if op == "scrap_quotes_get" {
            return Ok(json!({"sheet":sheet(db,c,month,cur)?}));
        }
        let tx =
            Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
        let receipt = Receipt::from_body(c, actor, op, b)?;
        if let Some(replay) = receipt
            .as_ref()
            .map(|r| r.lookup(&tx))
            .transpose()?
            .flatten()
        {
            return Ok(replay);
        }
        let prev = sheet(&tx, c, month, cur)?;
        if b["revision"].as_i64() != Some(rev(&prev)) {
            return Err(STALE);
        }
        let fields = details(&b["details"], &QUOTE_FIELDS, INVALID_QUOTE)?;
        if let Some(d) = fields["quote_date"].as_str().filter(|s| !s.is_empty()) {
            if !d.starts_with(month) || !date_valid(&tx, d)? {
                return Err(INVALID_QUOTE);
            }
        }
        let price = quotes(&b["quotes"], false, INVALID_QUOTE)?
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        if quotes(&prev["quotes"], true, INVALID_QUOTE)?
            .iter()
            .any(|(k, _)| !price.contains_key(k))
        {
            return Err(INVALID_QUOTE);
        }
        let stamp = now(&tx)?;
        let new = json!({"month":month,"currency":cur,"details":fields,"quotes":prices_json(price.clone()),"revision":rev(&prev)+1,"updated_at":stamp,"updated_by":actor});
        tx.execute("INSERT INTO scrap_quote_sheets VALUES(?,?,?,?,?) ON CONFLICT(country_id,month,currency) DO UPDATE SET revision=excluded.revision,payload=excluded.payload",params![c,month,cur,rev(&new),new.to_string()]).map_err(internal)?;
        audit(
            &tx,
            c,
            actor,
            op,
            &format!("quote/{month}/{cur}"),
            &prev,
            &new,
            &stamp,
        )?;
        for prior in list(
            &tx,
            "SELECT payload FROM scrap_months WHERE country_id=? AND month=? AND currency=? AND json_extract(payload,'$.merged_into') IS NULL",
            params![c, month, cur],
        )? {
            let prices = refreshed(&prior["quotes"], &price, false)?;
            if prices == prior["quotes"] {
                continue;
            }
            let dept = prior["department_id"]
                .as_str()
                .ok_or((500, "storage_error"))?;
            let mut updated = prior.clone();
            updated["quotes"] = prices;
            updated["revision"] = json!(rev(&prior) + 1);
            updated["updated_at"] = json!(stamp);
            updated["updated_by"] = json!(actor);
            save_doc(&tx, c, dept, month, cur, &updated)?;
            audit(
                &tx,
                c,
                actor,
                "scrap_quote_sync",
                &format!("doc/{dept}/{month}"),
                &prior,
                &updated,
                &stamp,
            )?;
        }
        let response = json!({"sheet":new});
        if let Some(r) = receipt {
            r.save(&tx, &response)?;
        }
        tx.commit().map_err(internal)?;
        return Ok(response);
    }
    let (dept, rights) = department_access(db, scope, actor, text(b, "department_id")?)?;
    if !rights[0] {
        return Err(DENIED);
    }
    let d = dept.as_str();
    if op == "scrap_get" {
        let mut record = current_doc(db, c, d, month)?;
        if record.is_null() {
            let prior=query(db,"SELECT payload FROM scrap_months WHERE country_id=? AND department_id=? AND month<? ORDER BY month DESC LIMIT 1",params![c,d,month])?;
            let items: Vec<(String, Option<i64>)> = if prior.is_null() {
                DEFAULT_ITEMS
                    .iter()
                    .map(|s| (s.to_string(), None))
                    .collect()
            } else {
                quotes(&prior["quotes"], true, INVALID)?
            };
            let stamp = now(db)?;
            record = json!({"department_id":d,"month":month,"revision":0,"rows":[],"quotes":prices_json(items),"details":{"currency":currency_default(c),"application_date":&stamp[..10]}});
        }
        let common = sheet(db, c, month, currency(&record["details"], c))?;
        let price = quotes(&common["quotes"], true, INVALID_QUOTE)?
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        record["quotes"] = refreshed(&record["quotes"], &price, true)?;
        record["quote_revision"] = common["revision"].clone();
        record["quote_details"] = common["details"].clone();
        let groups=list(db,"SELECT body FROM equipment_groups WHERE country_id=? AND department_id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 ORDER BY id",params![c,d])?;
        return Ok(json!({"record":record,"equipment":[],"groups":groups}));
    }
    if !rights[1..].iter().any(|granted| *granted) {
        return Err(DENIED);
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let receipt = Receipt::from_body(c, actor, op, b)?;
    if let Some(replay) = receipt
        .as_ref()
        .map(|r| r.lookup(&tx))
        .transpose()?
        .flatten()
    {
        return Ok(replay);
    }
    let old = current_doc(&tx, c, d, month)?;
    if b["revision"].as_i64() != Some(rev(&old)) {
        return Err(STALE);
    }
    let det = details(&b["details"], &DOC_FIELDS, INVALID)?;
    let cur = currency(det, c);
    if !currency_valid(cur) {
        return Err(INVALID);
    }
    if let Some(day) = det["application_date"].as_str().filter(|s| !s.is_empty()) {
        if !date_valid(&tx, day)? {
            return Err(INVALID);
        }
    }
    for f in ["actual_weight", "actual_price"] {
        if let Some(s) = det[f].as_str().filter(|s| !s.is_empty()) {
            if s.contains(['e', 'E']) || ticks(s, 4, 9_999_999_999_999).is_none() {
                return Err(INVALID);
            }
        }
    }
    let shared = sheet(&tx, c, month, cur)?;
    if b["quote_revision"].as_i64() != Some(rev(&shared)) {
        return Err(STALE);
    }
    let price = quotes(&shared["quotes"], true, INVALID_QUOTE)?
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let quoted = quotes(&b["quotes"], false, INVALID)?;
    if quoted
        .iter()
        .any(|(k, v)| price.get(k).copied().flatten() != *v)
    {
        return Err((400, "shared_quote_only"));
    }
    let allowed_items = quoted.iter().map(|(k, _)| k.as_str()).collect();
    if old.is_null() && !rights[1]
        || !old.is_null()
            && !rights[2]
            && (*det != old["details"] || quotes(&old["quotes"], true, INVALID)? != quoted)
    {
        return Err(DENIED);
    }
    let rows = normalized_rows(&tx, c, d, month, &b["rows"], &old, &allowed_items, rights)?;
    let id = old["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let stamp = now(&tx)?;
    let new = json!({"id":id,"country_code":c,"department_id":d,"month":month,"revision":rev(&old)+1,"rows":rows,"quotes":prices_json(quoted),"details":det,"updated_at":stamp,"updated_by":actor});
    save_doc(&tx, c, d, month, cur, &new)?;
    audit(
        &tx,
        c,
        actor,
        op,
        &format!("doc/{d}/{month}"),
        &old,
        &new,
        &stamp,
    )?;
    let mut record = new;
    record["quote_revision"] = shared["revision"].clone();
    record["quote_details"] = shared["details"].clone();
    let response = json!({"record":record});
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
    fn scrap_quote_and_document_lifecycle() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch("INSERT INTO accounts VALUES('admin','admin','fixture'),('reader','supervisor','fixture');").map_err(internal)?;
        crate::catalog::migrate(&mut db)?;
        crate::daily::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        crate::scale::migrate(&mut db)?;
        crate::cadre::migrate(&mut db)?;
        crate::fire::migrate(&mut db)?;
        crate::crane::migrate(&mut db)?;
        crate::crane_reference::migrate(&mut db)?;
        crate::environment::migrate(&mut db)?;
        migrate(&mut db)?;
        migrate(&mut db)?;
        db.execute_batch(include_str!("migrations/026_legacy_scrap.sql"))
            .map_err(internal)?;
        db.execute_batch("PRAGMA foreign_keys=ON;INSERT INTO departments VALUES('merge-dept','TW','{}'),('other','TW','{}');INSERT INTO scrap_department_merges VALUES('TW','dept','merge-dept');").map_err(internal)?;
        let admin = Scope {
            country: "TW".into(),
            department: None,
            role: "admin".into(),
        };
        let reader = Scope {
            country: "TW".into(),
            department: Some("merge-dept".into()),
            role: "supervisor".into(),
        };
        let overseas = Scope {
            country: "MX".into(),
            department: None,
            role: "admin".into(),
        };
        let q = |scope: &Scope, actor: &str, op: &str, p: &Value| handle(&db, scope, actor, op, p);
        let mut price = json!({"month":"2024-02","currency":"TWD","revision":0,"quotes":[{"item":"鋼鐵","price":2.1251}],"details":{"quote_date":"2024-02-29"},"client_request_id":Uuid::new_v4().to_string()});
        assert_eq!(
            q(&reader, "reader", "scrap_quotes_save", &price),
            Err(DENIED)
        );
        let first = q(&admin, "admin", "scrap_quotes_save", &price)?;
        assert_eq!(q(&admin, "admin", "scrap_quotes_save", &price)?, first);
        price.as_object_mut().unwrap().remove("client_request_id");
        assert_eq!(
            q(&overseas, "admin", "scrap_quotes_get", &price)?["sheet"]["revision"],
            0
        );
        let monthly = json!({"month":"2024-02","department_id":"merge-dept"});
        assert_eq!(
            q(&reader, "reader", "scrap_get", &monthly)?["record"]["department_id"],
            "dept"
        );
        assert_eq!(
            q(
                &reader,
                "reader",
                "scrap_get",
                &json!({"month":"2024-02","department_id":"other"})
            ),
            Err(DENIED)
        );
        let row = json!({"id":Uuid::new_v4().to_string(),"group_name":"Test group","item":"鋼鐵","barrel_no":"B01","scrap_no":"S-01","note":"Synthetic test","welfare_committee":"yes","gross_weight":12.500,"tare_weight":2.500,"net_weight":5000,"reference":"Forged"});
        let mut body = json!({"department_id":"merge-dept","month":"2024-02","revision":0,"quote_revision":1,"rows":[row],"quotes":[{"item":"鋼鐵","price":2.1251}],"details":{"currency":"TWD","application_date":"2024-02-29"},"client_request_id":Uuid::new_v4().to_string()});
        body["quotes"][0]["price"] = json!(3);
        assert_eq!(
            q(&reader, "reader", "scrap_save", &body),
            Err((400, "shared_quote_only"))
        );
        body["quotes"][0]["price"] = json!(2.1251);
        body["rows"][0]["tare_weight"] = json!(12.501);
        assert_eq!(q(&reader, "reader", "scrap_save", &body), Err(INVALID));
        body["rows"][0]["tare_weight"] = json!(2.500);
        let saved = q(&reader, "reader", "scrap_save", &body)?;
        let saved_row = &saved["record"]["rows"][0];
        assert_eq!(saved_row["net_weight"], 10);
        assert_eq!(saved_row["reference"], "TW-202402-0001");
        assert_eq!(q(&reader, "reader", "scrap_save", &body)?, saved);
        body.as_object_mut().unwrap().remove("client_request_id");
        body["revision"] = json!(1);
        body["rows"] = json!([]);
        assert_eq!(q(&reader, "reader", "scrap_save", &body), Err(DENIED));
        body["rows"] = json!([row]);
        body["rows"][0]["gross_weight"] = json!(2.5);
        let zero = q(&reader, "reader", "scrap_save", &body)?;
        assert_eq!(
            zero["record"]["rows"][0]["reference"],
            saved_row["reference"]
        );
        assert_eq!(zero["record"]["rows"][0]["net_weight"], 0);
        price["revision"] = json!(1);
        price["quotes"][0]["price"] = json!(2.7777);
        q(&admin, "admin", "scrap_quotes_save", &price)?;
        assert_eq!(q(&reader, "reader", "scrap_save", &body), Err(STALE));
        let from_primary = q(
            &reader,
            "reader",
            "scrap_get",
            &json!({"month":"2024-02","department_id":"dept"}),
        )?;
        assert_eq!(from_primary, q(&reader, "reader", "scrap_get", &monthly)?);
        assert_eq!(from_primary["record"]["revision"], 3);
        assert_eq!(from_primary["record"]["quote_revision"], 2);
        assert_eq!(from_primary["record"]["quotes"][0]["price"], 2.7777);
        price["currency"] = json!("USD");
        assert_eq!(
            q(&admin, "admin", "scrap_quotes_get", &price)?["sheet"]["revision"],
            0
        );
        let assignments: i64 = db
            .query_row("SELECT count(*) FROM scrap_detail_numbers", [], |r| {
                r.get(0)
            })
            .map_err(internal)?;
        assert_eq!(assignments, 1);
        assert_eq!(ticks("12.1234", 3, 100_000), None);
        assert_eq!(ticks("1e-3", 3, 10), Some(1));
        Ok(())
    }
}
