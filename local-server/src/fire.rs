use crate::{access::Scope, internal, receipt::Receipt, text, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::HashSet;
use uuid::Uuid;

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        7..=crate::SCHEMA_VERSION => return Ok(()),
        6 => (),
        _ => return Err((500, "unsupported_schema_version")),
    };
    tx.execute_batch(include_str!("migrations/007_fire.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 7)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Daily = 1,
    AttachmentTwo = 2,
    AttachmentThree = 3,
}
impl Kind {
    fn attachment(v: &Value) -> Result<Self> {
        match v.as_u64().or_else(|| v.as_str()?.parse().ok()) {
            Some(2) => Ok(Self::AttachmentTwo),
            Some(3) => Ok(Self::AttachmentThree),
            _ => Err((400, "invalid_fire_attachment")),
        }
    }
    fn invalid(self) -> (u16, &'static str) {
        (
            400,
            if self == Self::Daily {
                "invalid_fire_daily"
            } else {
                "invalid_fire_attachment"
            },
        )
    }
    fn incomplete(self) -> (u16, &'static str) {
        (
            400,
            if self == Self::Daily {
                "fire_daily_incomplete"
            } else {
                "fire_attachment_incomplete"
            },
        )
    }
    fn locked(self) -> (u16, &'static str) {
        (
            409,
            if self == Self::Daily {
                "fire_daily_locked"
            } else {
                "fire_attachment_locked"
            },
        )
    }
    fn duplicate(self) -> (u16, &'static str) {
        (
            409,
            if self == Self::Daily {
                "fire_daily_exists"
            } else {
                "fire_attachment_exists"
            },
        )
    }
    fn review_required(self) -> (u16, &'static str) {
        (
            400,
            if self == Self::Daily {
                "fire_daily_review_required"
            } else {
                "fire_attachment_review_required"
            },
        )
    }
}
fn value<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn clean(v: &Value, k: &str, limit: usize) -> String {
    value(v, k).trim().chars().take(limit).collect()
}
fn decode(x: &str) -> Result<Value> {
    serde_json::from_str(x).map_err(internal)
}
fn identifier(v: &Value) -> Option<String> {
    let x = v.as_str()?;
    let parsed = Uuid::parse_str(x).ok()?;
    if !(1..=8).contains(&parsed.get_version_num())
        || parsed.get_variant() != uuid::Variant::RFC4122
        || x.len() != 36
    {
        return None;
    }
    Some(parsed.to_string())
}
fn manager(scope: &Scope) -> bool {
    matches!(scope.role.as_str(), "admin" | "supervisor")
}
fn month_valid(s: &str) -> bool {
    s.len() == 7
        && s.is_ascii()
        && s.as_bytes()[..4].iter().all(u8::is_ascii_digit)
        && s.as_bytes()[4] == b'-'
        && matches!(
            &s[5..],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
}

pub fn permissions(db: &Connection, scope: &Scope, actor: &str, dept: &str) -> Result<[bool; 4]> {
    let active:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=? AND coalesce(json_extract(body,'$.is_active'),1)=1)",params![scope.country,dept],|r|r.get(0)).map_err(internal)?;
    if !active {
        return Ok([false; 4]);
    }
    if scope.role == "admin" {
        return Ok([true; 4]);
    }
    if let Some([view, create, edit, approve, _]) =
        crate::access_groups::effective(db, scope, actor, dept, "environment")?
    {
        return Ok([view, create, edit, approve]);
    }
    let grant=db.query_row("SELECT can_view,can_create,can_edit,can_approve FROM resource_grants WHERE account_code=? AND country_id=? AND department_id=? AND resource='environment'",params![actor,scope.country,dept],|r|Ok([r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?])).optional().map_err(internal)?;
    let own = scope.department.as_deref() == Some(dept);
    let mut rights = grant.unwrap_or([
        own || (scope.role == "supervisor" && scope.department.is_none()),
        own,
        own,
        own,
    ]);
    rights[3] &= manager(scope);
    Ok(rights)
}

fn saved(row: Option<(String, i64)>) -> Result<Option<(Value, i64)>> {
    row.map(|(doc, rev)| Ok((decode(&doc)?, rev))).transpose()
}
fn by_key(
    db: &Connection,
    c: &str,
    d: &str,
    k: Kind,
    period: &str,
    area: &str,
) -> Result<Option<(Value, i64)>> {
    saved(db.query_row("SELECT payload,revision FROM fire_records WHERE country_id=? AND department_id=? AND kind=? AND period=? AND area=?",params![c,d,k as u8,period,area],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?)
}
fn by_id(db: &Connection, c: &str, k: Kind, id: &str) -> Result<Option<(Value, i64)>> {
    saved(
        db.query_row(
            "SELECT payload,revision FROM fire_records WHERE country_id=? AND kind=? AND id=?",
            params![c, k as u8, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(internal)?,
    )
}
const FIELDS: [&str; 5] = [
    "fire_use",
    "electrical_wiring",
    "cigarette",
    "shutdown_fire",
    "combustibles",
];
pub(crate) fn validate_legacy_entries(
    db: &Connection,
    kind: u64,
    row: &Value,
    period: &str,
) -> Result<()> {
    let kind = if kind == 1 {
        Kind::Daily
    } else {
        Kind::attachment(&json!(kind))?
    };
    entries(db, kind, row, period, false).map(|_| ())
}

fn entries(db: &Connection, k: Kind, r: &Value, period: &str, submitted: bool) -> Result<Value> {
    let today: String = db
        .query_row("SELECT date('now','+8 hours')", [], |r| r.get(0))
        .map_err(internal)?;
    let (size, through) = if k == Kind::Daily {
        if !month_valid(period) || period > &today[..7] {
            return Err(k.invalid());
        }
        let days: u8 = db
            .query_row(
                "SELECT CAST(strftime('%d',date(?||'-01','+1 month','-1 day')) AS INTEGER)",
                [period],
                |r| r.get(0),
            )
            .map_err(internal)?;
        let through = if period == &today[..7] {
            today[8..].parse::<u8>().map_err(internal)?
        } else {
            days
        };
        (days, through)
    } else {
        if period.len() != 10
            || !period.is_ascii()
            || !month_valid(&period[..7])
            || period > today.as_str()
            || !db
                .query_row("SELECT coalesce(date(?1)=?1,0)", [period], |r| {
                    r.get::<_, bool>(0)
                })
                .map_err(internal)?
        {
            return Err(k.invalid());
        }
        (9, 9)
    };
    let rows = r["entries"]
        .as_array()
        .filter(|v| v.len() == size as usize)
        .ok_or(k.invalid())?;
    let mut output = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let n = (i + 1) as u64;
        let index = if k == Kind::Daily { "day" } else { "item" };
        if row[index]
            .as_u64()
            .or_else(|| row[index].as_str()?.parse().ok())
            != Some(n)
        {
            return Err(k.invalid());
        }
        let mut sanitized = json!({"note":clean(row,"note",1000)});
        sanitized[index] = json!(n);
        let fields = if k == Kind::Daily {
            FIELDS.as_slice()
        } else {
            &["status"]
        };
        for &field in fields {
            let v = row[field].as_str().ok_or(k.invalid())?;
            if !matches!(v, "" | "O" | "V" | "X") && !(k != Kind::Daily && v == "NA") {
                return Err(k.invalid());
            }
            if submitted && n <= u64::from(through) && v.is_empty() {
                return Err(k.incomplete());
            }
            sanitized[field] = json!(v);
        }
        output.push(sanitized);
    }
    Ok(json!(output))
}
fn batch_entry(
    db: &Connection,
    b: &Value,
    period: &str,
    old: Option<&Value>,
    actual: &Value,
    name: &str,
    status: &str,
) -> Result<()> {
    let dates = b["batch_dates"]
        .as_array()
        .filter(|x| (1..=31).contains(&x.len()))
        .ok_or((400, "invalid_fire_daily"))?;
    let today: String = db
        .query_row("SELECT date('now','+8 hours')", [], |r| r.get(0))
        .map_err(internal)?;
    let actual = actual.as_array().ok_or((400, "invalid_fire_daily"))?;
    let mut days = HashSet::new();
    for date in dates {
        let date = date
            .as_str()
            .filter(|s| {
                s.is_ascii()
                    && s.len() == 10
                    && s.starts_with(period)
                    && s.as_bytes()[7] == b'-'
                    && *s <= today.as_str()
            })
            .ok_or((400, "invalid_fire_daily"))?;
        let day = date[8..]
            .parse::<usize>()
            .ok()
            .filter(|d| (1..=actual.len()).contains(d) && format!("{d:02}") == date[8..])
            .ok_or((400, "invalid_fire_daily"))?;
        if !days.insert(day) {
            return Err((400, "invalid_fire_daily"));
        }
    }
    if old.is_some_and(|o| {
        !value(o, "implementer_name").is_empty() && value(o, "implementer_name") != name
    }) {
        return Err((409, "not_qualified"));
    }
    let mut changed = false;
    let required = if period == &today[..7] {
        today[8..].parse::<usize>().map_err(internal)?
    } else {
        actual.len()
    };
    let mut ready = true;
    for (i, row) in actual.iter().enumerate() {
        let selected = days.contains(&(i + 1));
        let prior = old.map(|o| &o["entries"][i]).unwrap_or(&Value::Null);
        if value(prior, "note") != value(row, "note") {
            return Err((409, "not_qualified"));
        }
        for field in FIELDS {
            let before = value(prior, field);
            if selected && before == "X" {
                return Err((409, "not_qualified"));
            }
            let expected = if selected && before.is_empty() {
                changed = true;
                "O"
            } else {
                before
            };
            if value(row, field) != expected {
                return Err((409, "not_qualified"));
            }
            if i < required && !matches!(expected, "O" | "V") {
                ready = false;
            }
        }
    }
    if !changed || ready != (status == "submitted") {
        return Err((409, "not_qualified"));
    }
    Ok(())
}

fn batch_review(db: &Connection, row: &Value) -> Result<()> {
    let period = &value(row, "inspection_month")[..7];
    let today: String = db
        .query_row("SELECT date('now','+8 hours')", [], |r| r.get(0))
        .map_err(internal)?;
    let rows = entries(db, Kind::Daily, row, period, true)?;
    let rows = rows.as_array().ok_or((409, "not_qualified"))?;
    let required = if period == &today[..7] {
        today[8..].parse::<usize>().map_err(internal)?
    } else {
        rows.len()
    };
    if rows
        .iter()
        .take(required)
        .any(|r| FIELDS.iter().any(|k| !matches!(value(r, k), "O" | "V")))
    {
        return Err((409, "not_qualified"));
    }
    Ok(())
}

fn now(db: &Connection, old: &str) -> Result<String> {
    db.query_row("SELECT max(strftime('%Y-%m-%dT%H:%M:%fZ','now'),coalesce(strftime('%Y-%m-%dT%H:%M:%fZ',?,'+0.001 seconds'),''))",[old],|r|r.get(0)).map_err(internal)
}
fn write(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    k: Kind,
    period: &str,
    op: &str,
    old: Option<&(Value, i64)>,
    next: &Value,
) -> Result<()> {
    let rev = old.map(|x| x.1 + 1).unwrap_or(1);
    db.execute("INSERT INTO fire_records VALUES(?,?,?,?,?,?,?, ?,?) ON CONFLICT(id) DO UPDATE SET status=excluded.status,revision=excluded.revision,payload=excluded.payload",params![value(next,"id"),scope.country,value(next,"department_id"),k as u8,period,value(next,"responsible_area"),value(next,"status"),rev,next.to_string()]).map_err(internal)?;
    db.execute("INSERT INTO fire_audit(record_id,actor,operation,revision,before_json,after_json,changed_at) VALUES(?,?,?,?,?,?,?)",params![value(next,"id"),actor,op,rev,old.map(|v|v.0.to_string()),next.to_string(),value(next,"updated_at")]).map_err(internal)?;
    Ok(())
}

pub fn handle(db: &Connection, scope: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    if matches!(
        op,
        "fire_daily_list"
            | "fire_attachment_list"
            | "fire_attachment_dashboard_list"
            | "fire_approval_history"
    ) {
        return list(db, scope, actor, op, b);
    }
    let daily = op.starts_with("fire_daily_");
    let is_review = op.ends_with("_review");
    if (daily || is_review) && !manager(scope) {
        return Err((403, "forbidden"));
    }
    let r = if is_review { b } else { &b["record"] };
    let k = if daily {
        Kind::Daily
    } else {
        Kind::attachment(b.get("form_type").unwrap_or(&r["form_type"]))?
    };
    let id = identifier(&r["id"]).ok_or(k.invalid())?;
    let c = &scope.country;
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let receipt = Receipt::from_body(c, actor, op, b)?;
    let saved = if is_review {
        let old = by_id(&tx, c, k, &id)?.ok_or((403, "forbidden"))?;
        let dept = text(&old.0, "department_id")?;
        if !permissions(&tx, scope, actor, dept)?[3] {
            return Err((403, "forbidden"));
        }
        if let Some(key) = &receipt {
            if let Some(v) = key.lookup(&tx)? {
                return Ok(v);
            }
        }
        if old.0["status"] != "submitted" || old.0["updated_at"] != b["updated_at"] {
            return Err((409, "record_changed"));
        }
        let name = clean(b, "manager_name", 100);
        let disposition = clean(b, "manager_disposition", 2000);
        let signature = clean(b, "manager_signature", 100);
        let decision = value(b, "decision");
        if name.is_empty()
            || disposition.is_empty()
            || signature.is_empty()
            || !matches!(decision, "confirm" | "return")
        {
            return Err(k.review_required());
        }
        let confirmed = decision == "confirm";
        if daily && b["batch_review"] == true {
            if !confirmed {
                return Err((400, "invalid_fire_daily"));
            }
            batch_review(&tx, &old.0)?;
        }
        let time = now(&tx, value(&old.0, "updated_at"))?;
        let mut changed = old.0.clone();
        changed["manager_name"] = json!(name);
        changed["manager_disposition"] = json!(disposition);
        changed["manager_signature"] = json!(signature);
        changed["status"] = json!(if confirmed { "confirmed" } else { "draft" });
        changed["confirmed_at"] = json!(confirmed.then_some(&time));
        changed["updated_at"] = json!(time);
        changed["updated_by"] = json!(actor);
        changed["last_client_request_id"] = b["client_request_id"].clone();
        let period = if daily {
            &value(&changed, "inspection_month")[..7]
        } else {
            value(&changed, "inspection_date")
        };
        write(
            &tx,
            scope,
            actor,
            k,
            period,
            if confirmed { "confirmed" } else { "returned" },
            Some(&old),
            &changed,
        )?;
        changed
    } else {
        let dept = text(r, "department_id")?;
        let area = clean(r, "responsible_area", 200);
        let name = clean(r, "implementer_name", 100);
        let period = if daily {
            text(r, "inspection_month")?
        } else {
            text(r, "inspection_date")?
        };
        if area.is_empty() || name.is_empty() {
            return Err(k.invalid());
        }
        let [view, create, edit, _] = permissions(&tx, scope, actor, dept)?;
        let old = by_key(&tx, c, dept, k, period, &area)?;
        if !view || !(if old.is_some() { edit } else { create }) {
            return Err((403, "forbidden"));
        }
        if let Some(key) = &receipt {
            if let Some(v) = key.lookup(&tx)? {
                return Ok(v);
            }
        }
        if let Some((prior, _)) = &old {
            if prior["id"] != id {
                return Err(k.duplicate());
            }
            if prior["status"] != "draft" {
                return Err(k.locked());
            }
            if prior["updated_at"] != r["updated_at"] {
                return Err((409, "record_changed"));
            }
        } else if tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM fire_records WHERE id=?)",
                [&id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(internal)?
        {
            return Err(k.duplicate());
        }
        let submitted = r["status"] == "submitted";
        let status = if submitted { "submitted" } else { "draft" };
        let entries = entries(&tx, k, r, period, submitted)?;
        if daily && b.get("batch_dates").is_some() {
            batch_entry(
                &tx,
                b,
                period,
                old.as_ref().map(|x| &x.0),
                &entries,
                &name,
                status,
            )?;
        }
        let time = now(
            &tx,
            old.as_ref()
                .map(|v| value(&v.0, "updated_at"))
                .unwrap_or(""),
        )?;
        let mut next=old.as_ref().map(|v|v.0.clone()).unwrap_or(json!({"id":id,"country_code":c,"department_id":dept,"responsible_area":area,"manager_name":"","manager_disposition":"","manager_signature":"","owner_disposition":"","owner_signature":"","created_at":time,"created_by":actor,"confirmed_at":null}));
        if daily {
            next["inspection_month"] = json!(format!("{period}-01"));
        } else {
            next["inspection_date"] = json!(period);
            next["form_type"] = json!(k as u8);
            next["situation_report"] = json!(clean(r, "situation_report", 2000));
        }
        next["entries"] = entries;
        next["implementer_name"] = json!(name);
        next["status"] = json!(status);
        next["updated_by"] = json!(actor);
        next["updated_at"] = json!(time);
        next["last_client_request_id"] = b["client_request_id"].clone();
        write(&tx, scope, actor, k, period, status, old.as_ref(), &next)?;
        next
    };
    let response = json!({"record":saved});
    if let Some(key) = &receipt {
        key.save(&tx, &response)?;
    }
    tx.commit().map_err(internal)?;
    Ok(response)
}
fn list(db: &Connection, scope: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    let dashboard = op == "fire_attachment_dashboard_list";
    let managed = crate::access_groups::is_managed(db, scope, actor)?;
    let history = op == "fire_approval_history";
    let kind = if op == "fire_daily_list" {
        Some(Kind::Daily)
    } else if history {
        None
    } else {
        Some(Kind::attachment(&b["form_type"])?)
    };
    let id = if matches!(op, "fire_daily_list" | "fire_attachment_list") && b.get("id").is_some() {
        Some(identifier(&b["id"]).ok_or(kind.unwrap().invalid())?)
    } else {
        None
    };
    let month = b["month"].as_str().filter(|m| month_valid(m));
    let mut d=db.prepare("SELECT id,body FROM departments WHERE country_id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 ORDER BY id").map_err(internal)?;
    let mut departments = Vec::new();
    let mut visible = HashSet::new();
    for row in d
        .query_map([&scope.country], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(internal)?
    {
        let (id, body) = row.map_err(internal)?;
        let [view, create, edit, _] = permissions(db, scope, actor, &id)?;
        if view || dashboard && !managed && b["dashboard_scoped"] != true {
            let mut doc = decode(&body)?;
            if dashboard {
                doc["can_edit"] = json!(create || edit);
            }
            departments.push(doc);
            visible.insert(id);
        }
    }
    let limit = if history {
        1000
    } else if dashboard || month.is_some() {
        5000
    } else {
        300
    };
    let mut stmt=db.prepare("SELECT payload,department_id,kind FROM fire_records WHERE country_id=?1 AND (?2 IS NULL OR kind=?2) AND (?3 IS NULL OR substr(period,1,7)=?3) AND (?4=0 OR status='confirmed') AND (?5 IS NULL OR id=?5) ORDER BY CASE WHEN ?4 THEN json_extract(payload,'$.confirmed_at') ELSE period END DESC,json_extract(payload,'$.updated_at') DESC,id").map_err(internal)?;
    let mut records = Vec::new();
    let mut truncated = false;
    for row in stmt
        .query_map(
            params![scope.country, kind.map(|k| k as u8), month, history, id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, u8>(2)?,
                ))
            },
        )
        .map_err(internal)?
    {
        let (raw, dept, k) = row.map_err(internal)?;
        if !visible.contains(&dept) {
            continue;
        }
        if records.len() == limit {
            truncated = true;
            break;
        }
        let row = decode(&raw)?;
        if dashboard {
            let statuses = row["entries"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| json!({"status":r["status"]}))
                .collect::<Vec<_>>();
            records.push(json!({"department_id":dept,"form_type":k,"inspection_date":row["inspection_date"],"responsible_area":row["responsible_area"],"status":row["status"],"entries":statuses}));
        } else if history {
            let mut summary = json!({"id":row["id"],"department_id":dept,"form_type":k,"responsible_area":row["responsible_area"],"implementer_name":row["implementer_name"],"manager_name":row["manager_name"],"manager_signature":row["manager_signature"],"confirmed_at":row["confirmed_at"]});
            let key = if k == 1 {
                "inspection_month"
            } else {
                "inspection_date"
            };
            summary[key] = row[key].clone();
            records.push(summary);
        } else {
            records.push(row);
        }
    }
    Ok(json!({"departments":departments,"records":records,"truncated":truncated}))
}
