use crate::{access::Scope, internal, receipt::Receipt, text, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::HashSet;

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        5..=crate::SCHEMA_VERSION => return Ok(()),
        4 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/005_scale.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 5)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn permissions(db: &Connection, scope: &Scope, actor: &str, dept: &str) -> Result<[bool; 3]> {
    let active:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=? AND coalesce(json_extract(body,'$.is_active'),1)=1)",params![scope.country,dept],|r|r.get(0)).map_err(internal)?;
    if !active {
        return Ok([false; 3]);
    }
    if scope.role == "admin" {
        return Ok([true; 3]);
    }
    if let Some([view, create, edit, _, _]) =
        crate::access_groups::effective(db, scope, actor, dept, "scale")?
    {
        return Ok([view, create, edit]);
    }
    let grants=db.query_row("SELECT can_view,can_create,can_edit FROM resource_grants WHERE account_code=? AND country_id=? AND department_id=? AND resource='scale'",params![actor,scope.country,dept],|r|Ok([r.get(0)?,r.get(1)?,r.get(2)?])).optional().map_err(internal)?;
    Ok(grants.unwrap_or([scope.department.as_deref() == Some(dept); 3]))
}

fn get(db: &Connection, country: &str, dept: &str, month: &str) -> Result<Option<Value>> {
    let row=db.query_row("SELECT document,revision,updated_by,updated_at FROM scale_months WHERE country_id=? AND department_id=? AND month=?",params![country,dept,month],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))).optional().map_err(internal)?;
    row.map(|(doc,rev,actor,at)|Ok(json!({"country_code":country,"department_id":dept,"month":format!("{month}-01"),"document":serde_json::from_str::<Value>(&doc).map_err(internal)?,"revision":rev,"updated_by":actor,"updated_at":at}))).transpose()
}

fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}
fn decimal(raw: &str) -> Option<String> {
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    if whole.is_empty()
        || !whole.bytes().all(|n| n.is_ascii_digit())
        || (raw.contains('.')
            && (fraction.is_empty()
                || fraction.len() > 6
                || !fraction.bytes().all(|n| n.is_ascii_digit())))
    {
        return None;
    }
    Some(format!("{}{:0<6}", whole.trim_start_matches('0'), fraction))
}
pub(crate) fn validate(document: &Value, month: &str, today: &str, last: u8) -> Result<()> {
    let rows = document["rows"]
        .as_array()
        .filter(|r| (1..=30).contains(&r.len()))
        .ok_or((400, "invalid_scale"))?;
    let (min, max) = (
        decimal(string(document, "minimum")),
        decimal(string(document, "maximum")),
    );
    if !matches!((min,max),(Some(a),Some(b)) if (a.len(),&a)<=(b.len(),&b))
        || string(document, "weightId").chars().count() > 100
        || string(document, "notes").chars().count() > 4000
    {
        return Err((400, "invalid_scale"));
    }
    let mut scales = HashSet::new();
    for row in rows {
        let number = string(row, "number");
        let days = row["days"].as_object().ok_or((400, "invalid_scale"))?;
        if number.chars().count() > 100 {
            return Err((400, "invalid_scale"));
        }
        if !number.is_empty() && !scales.insert(number) {
            return Err((400, "duplicate_scale"));
        }
        for (key, entry) in days {
            let day = key
                .parse::<u8>()
                .ok()
                .filter(|d| (1..=last).contains(d) && d.to_string() == *key)
                .ok_or((400, "invalid_date"))?;
            if format!("{month}-{day:02}").as_str() > today {
                return Err((400, "invalid_date"));
            }
            if number.trim().is_empty() || string(document, "weightId").trim().is_empty() {
                return Err((400, "missing_identifiers"));
            }
            let value = string(entry, "value");
            if !matches!(value, "\u{25b3}" | "X") && decimal(value).is_none() {
                return Err((400, "invalid_reading"));
            }
            if !(1..=100).contains(&string(entry, "inspector").trim().chars().count()) {
                return Err((400, "missing_inspector"));
            }
        }
    }
    Ok(())
}

pub fn handle(db: &Connection, scope: &Scope, actor: &str, b: &Value, save: bool) -> Result<Value> {
    let dept = text(b, "department_id")?;
    let month = text(b, "month")?;
    if month.len() != 7
        || !month.is_ascii()
        || month.as_bytes()[4] != b'-'
        || !month[..4].bytes().all(|x| x.is_ascii_digit())
        || !matches!(
            &month[5..],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
    {
        return Err((400, "invalid_date"));
    }
    let [view, create, edit] = permissions(db, scope, actor, dept)?;
    if !view {
        return Err((403, "forbidden"));
    }
    let country = &scope.country;
    if !save {
        let current = get(db, country, dept, month)?;
        let mut template = None;
        if current.is_none() {
            let raw=db.query_row("SELECT document FROM scale_months WHERE country_id=? AND department_id=? AND month<? ORDER BY month DESC LIMIT 1",params![country,dept,month],|r|r.get::<_,String>(0)).optional().map_err(internal)?;
            if let Some(raw) = raw {
                let mut doc: Value = serde_json::from_str(&raw).map_err(internal)?;
                let old = doc["rows"]
                    .as_array()
                    .ok_or((500, "invalid_stored_scale"))?;
                doc["rows"] = json!(old
                    .iter()
                    .map(|r| json!({"number":r["number"],"days":{}}))
                    .collect::<Vec<_>>());
                for key in ["notes", "supervisor", "custodian"] {
                    doc[key] = json!("");
                }
                template = Some(doc);
            }
        }
        return Ok(json!({"record":current,"template":template}));
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let receipt = Receipt::from_body(country, actor, "scale_save", b)?;
    let old = get(&tx, country, dept, month)?;
    if !(if old.is_some() { edit } else { create }) {
        return Err((403, "forbidden"));
    }
    if let Some(key) = &receipt {
        if let Some(response) = key.lookup(&tx)? {
            return Ok(response);
        }
    }
    let offset = match country.as_str() {
        "TW" => "+8 hours",
        "VM" => "+7 hours",
        "MX" => "-6 hours",
        _ => return Err((400, "country_required")),
    };
    let today: String = tx
        .query_row("SELECT date('now',?)", [offset], |r| r.get(0))
        .map_err(internal)?;
    if month < "2000-01" || month > &today[..7] {
        return Err((400, "invalid_date"));
    }
    let last: u8 = tx
        .query_row(
            "SELECT cast(strftime('%d',date(?||'-01','+1 month','-1 day')) as integer)",
            [month],
            |r| r.get(0),
        )
        .map_err(internal)?;
    let rev = old
        .as_ref()
        .and_then(|r| r["revision"].as_i64())
        .unwrap_or(0);
    if b["revision"].as_i64() != Some(rev) {
        return Err((409, "record_changed"));
    }
    validate(&b["document"], month, &today, last)?;
    let doc = b["document"].to_string();
    tx.execute("INSERT INTO scale_months VALUES(?,?,?,?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now')) ON CONFLICT(country_id,department_id,month) DO UPDATE SET document=excluded.document,revision=excluded.revision,updated_by=excluded.updated_by,updated_at=excluded.updated_at",params![country,dept,month,doc,rev+1,actor]).map_err(internal)?;
    tx.execute("INSERT INTO scale_audit(country_id,department_id,month,actor,revision,before_doc,after_doc,changed_at) SELECT country_id,department_id,month,updated_by,revision,?1,document,updated_at FROM scale_months WHERE country_id=?2 AND department_id=?3 AND month=?4",params![old.map(|r|r["document"].to_string()),country,dept,month]).map_err(internal)?;
    let response = json!({"record":get(&tx,country,dept,month)?});
    if let Some(key) = &receipt {
        key.save(&tx, &response)?;
    }
    tx.commit().map_err(internal)?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_validates_revision_and_scoped_writes_transactionally() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch("INSERT INTO accounts VALUES('operator','operator','test');")
            .map_err(internal)?;
        crate::catalog::migrate(&mut db)?;
        crate::daily::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        migrate(&mut db)?;
        let scope = Scope::resolve(&db, "operator", "TW")?;
        let mut body = json!({"country_code":"TW","department_id":"dept","month":"2024-02","revision":0,"client_request_id":"2abe6acc-3952-4d5f-a1b5-b3f75fc7c9fd","document":{"weightId":"W1","minimum":"1.995","maximum":"2.000","rows":[{"number":"S1","days":{"29":{"value":"1.990","inspector":"Inspect"}}}]}});
        let first = handle(&db, &scope, "operator", &body, true)?;
        assert_eq!(handle(&db, &scope, "operator", &body, true)?, first);
        assert_eq!(first["record"]["revision"], 1);
        let audit: i64 = db
            .query_row("SELECT count(*) FROM scale_audit", [], |r| r.get(0))
            .map_err(internal)?;
        assert_eq!(audit, 1);
        body["document"]["notes"] = json!("changed");
        assert_eq!(
            handle(&db, &scope, "operator", &body, true),
            Err((409, "request_id_reused"))
        );
        body.as_object_mut().unwrap().remove("client_request_id");
        body["revision"] = json!(1);
        body["document"]["rows"][0]["days"]["30"] = json!({"value":"2","inspector":"Inspect"});
        assert_eq!(
            handle(&db, &scope, "operator", &body, true),
            Err((400, "invalid_date"))
        );
        db.execute(
            "INSERT INTO resource_grants VALUES('operator','TW','dept','scale',1,0,0)",
            [],
        )
        .map_err(internal)?;
        assert_eq!(
            handle(&db, &scope, "operator", &body, true),
            Err((403, "forbidden"))
        );
        assert_eq!(
            handle(&db, &scope, "operator", &body, false)?["record"],
            first["record"]
        );
        Ok(())
    }
}
