use crate::{access::Scope, internal, receipt::Receipt, text, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use uuid::Uuid;

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        6..=crate::SCHEMA_VERSION => return Ok(()),
        5 => (),
        _ => return Err((500, "unsupported_schema_version")),
    };
    tx.execute_batch(include_str!("migrations/006_cadre.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 6)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn rights(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    dept: &str,
    resource: &str,
) -> Result<[bool; 4]> {
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=? AND coalesce(json_extract(body,'$.is_active'),1)=1)",params![scope.country,dept],|r|r.get(0)).map_err(internal)?;
    if !exists {
        return Ok([false; 4]);
    }
    if scope.role == "admin" {
        return Ok([true; 4]);
    }
    if let Some([view, create, edit, approve, _]) =
        crate::access_groups::effective(db, scope, actor, dept, resource)?
    {
        return Ok([view, create, edit, approve]);
    }
    let grant=db.query_row("SELECT can_view,can_create,can_edit,can_approve FROM resource_grants WHERE account_code=? AND country_id=? AND department_id=? AND resource=?",params![actor,scope.country,dept,resource],|r|Ok([r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?])).optional().map_err(internal)?;
    let mut result = grant.unwrap_or([scope.department.as_deref() == Some(dept); 4]);
    if scope.role != "supervisor" {
        result[1..].fill(false);
    }
    Ok(result)
}

fn default_items() -> Result<Value> {
    decode(include_str!("cadre_defaults.json"))
}
fn decode(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(internal)
}
fn month_valid(s: &str) -> bool {
    s.len() == 7
        && s.is_ascii()
        && s.starts_with("20")
        && s.as_bytes()[2..4].iter().all(u8::is_ascii_digit)
        && s.as_bytes()[4] == b'-'
        && matches!(
            &s[5..],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
}
fn template(db: &Connection, c: &str, d: &str, m: &str) -> Result<Option<Value>> {
    let row=db.query_row("SELECT items,revision FROM cadre_templates WHERE country_id=? AND department_id=? AND month=?",params![c,d,m],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional().map_err(internal)?;
    row.map(|(items, rev)| Ok(json!({"items":decode(&items)?,"revision":rev})))
        .transpose()
}
fn prior(db: &Connection, c: &str, d: &str, day: &str) -> Result<Option<Value>> {
    let row = db
        .query_row(
            "SELECT payload FROM cadre_records WHERE country_id=? AND department_id=? AND day=?",
            params![c, d, day],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(internal)?;
    row.map(|json| decode(&json)).transpose()
}
fn revision(v: Option<&Value>) -> i64 {
    v.and_then(|r| r["revision"].as_i64()).unwrap_or(0)
}
fn string(v: &Value, k: &str) -> String {
    v[k].as_str()
        .map(str::to_owned)
        .or_else(|| v[k].is_number().then(|| v[k].to_string()))
        .unwrap_or_default()
}
fn audit(
    db: &Connection,
    c: &str,
    d: &str,
    actor: &str,
    op: &str,
    key: &str,
    old: Option<&Value>,
    new: &Value,
    at: &str,
) -> Result<()> {
    db.execute("INSERT INTO cadre_audit(country_id,department_id,actor,operation,target,before_json,after_json,changed_at) VALUES(?,?,?,?,?,?,?,?)",params![c,d,actor,op,key,old.map(Value::to_string),new.to_string(),at]).map_err(internal)?;
    Ok(())
}
pub fn handle(db: &Connection, scope: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    let d = text(b, "department_id")?;
    let c = scope.country.as_str();
    let resource = if op == "cadre_template_save" {
        "cadre_settings"
    } else {
        "cadre"
    };
    let [view, create, edit, approve] = rights(db, scope, actor, d, resource)?;
    if !view {
        return Err((403, "forbidden"));
    }
    if op == "cadre_month" {
        let m = text(b, "month")?;
        if !month_valid(m) {
            return Err((400, "invalid_month"));
        }
        let mut q=db.prepare("SELECT payload FROM cadre_records WHERE country_id=?1 AND department_id=?2 AND day BETWEEN ?3||'-01' AND ?3||'-31' ORDER BY day").map_err(internal)?;
        let records = q
            .query_map(params![c, d, m], |r| r.get::<_, String>(0))
            .map_err(internal)?
            .map(|r| decode(&r.map_err(internal)?))
            .collect::<Result<Vec<_>>>()?;
        return Ok(json!({"records":records,"template":template(db,c,d,m)?}));
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let at: String = tx
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })
        .map_err(internal)?;
    if op == "cadre_template_save" {
        let m = text(b, "month")?;
        if !month_valid(m) {
            return Err((400, "invalid_template"));
        }
        let old = template(&tx, c, d, m)?;
        let rev = revision(old.as_ref());
        if !(if rev == 0 { create } else { edit }) {
            return Err((403, "forbidden"));
        }
        if b["revision"].as_i64() != Some(rev) {
            return Err((409, "record_changed"));
        }
        let items = b["items"]
            .as_array()
            .filter(|i| (1..=200).contains(&i.len()))
            .ok_or((400, "invalid_template"))?;
        let minimum = old
            .as_ref()
            .map(|v| v["items"].as_array().map(Vec::len).unwrap_or_default())
            .unwrap_or(default_items()?.as_array().unwrap().len());
        if items.len() < minimum {
            return Err((400, "cannot_remove_items"));
        }
        for (i, v) in items.iter().enumerate() {
            if string(v, "id") != (i + 1).to_string()
                || !(1..=500).contains(&string(&v["name"], "zh").trim().chars().count())
                || !(1..=5000).contains(&string(&v["standard"], "zh").trim().chars().count())
                || v.to_string().len() > 30000
            {
                return Err((400, "invalid_template"));
            }
        }
        tx.execute("INSERT INTO cadre_templates VALUES(?,?,?,?,?) ON CONFLICT(country_id,department_id,month) DO UPDATE SET items=excluded.items,revision=excluded.revision",params![c,d,m,rev+1,b["items"].to_string()]).map_err(internal)?;
        let value = json!({"items":items,"revision":rev+1});
        audit(&tx, c, d, actor, op, m, old.as_ref(), &value, &at)?;
        tx.commit().map_err(internal)?;
        return Ok(json!({"template":value}));
    }
    let receipt = Receipt::from_body(c, actor, op, b)?;
    let response = write_record(
        &tx,
        scope,
        actor,
        op,
        b,
        [view, create, edit, approve],
        receipt.as_ref(),
    )?;
    tx.commit().map_err(internal)?;
    Ok(response)
}

fn write_record(
    tx: &Connection,
    scope: &Scope,
    actor: &str,
    op: &str,
    b: &Value,
    [_, create, edit, approve]: [bool; 4],
    receipt: Option<&Receipt<'_>>,
) -> Result<Value> {
    let c = scope.country.as_str();
    let d = text(b, "department_id")?;
    let at: String = tx
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })
        .map_err(internal)?;
    let day = text(b, "inspection_date")?;
    let date_valid = day.is_ascii()
        && day.len() == 10
        && month_valid(&day[..7])
        && tx
            .query_row(
                "SELECT coalesce(date(?1)=?1 AND ?1<=date('now','+8 hours'),0)",
                [day],
                |r| r.get::<_, bool>(0),
            )
            .map_err(internal)?;
    if !date_valid || b["template_version"] != "QR18-13-D-monthly-v1" {
        return Err((400, "invalid_cadre_record"));
    }
    let old = prior(tx, c, d, day)?;
    let rev = revision(old.as_ref());
    let confirmed = b["confirmed"]
        .as_bool()
        .ok_or((400, "invalid_cadre_record"))?;
    if !(if rev == 0 { create } else { edit }) || (confirmed && !approve) {
        return Err((403, "forbidden"));
    }
    if let Some(key) = receipt {
        if let Some(saved) = key.lookup(tx)? {
            return Ok(saved);
        }
    }
    if b["revision"].as_i64() != Some(rev) {
        return Err((409, "record_changed"));
    }
    let target = template(tx, c, d, &day[..7])?;
    let template_rev = b["template_revision"]
        .as_i64()
        .filter(|v| *v >= 0)
        .ok_or((409, "record_changed"))?;
    if old.is_none() && template_rev != revision(target.as_ref()) {
        return Err((409, "record_changed"));
    }
    let items = if let Some(old) = &old {
        old["template_snapshot"].clone()
    } else {
        target
            .map(|x| x["items"].clone())
            .unwrap_or(default_items()?)
    };
    let results = b["results"]
        .as_array()
        .filter(|r| Some(r.len()) == items.as_array().map(Vec::len))
        .ok_or((400, "invalid_cadre_record"))?;
    let duty = text(b, "duty_name")?.trim();
    let reviewer = text(b, "supervisor_name")?.trim();
    if !(1..=100).contains(&duty.chars().count()) || reviewer.chars().count() > 100 {
        return Err((400, "invalid_cadre_record"));
    }
    for (i, row) in results.iter().enumerate() {
        let v = text(row, "value")?;
        if string(row, "id") != string(&items[i], "id")
            || !matches!(v, "" | "V" | "\u{2216}" | "\u{03a6}" | "N/A")
            || text(row, "note")?.chars().count() > 2000
        {
            return Err((400, "invalid_cadre_record"));
        }
        if v == "\u{03a6}"
            && !matches!(
                old.as_ref().and_then(|r| r["results"][i]["value"].as_str()),
                Some("\u{2216}" | "\u{03a6}")
            )
        {
            return Err((400, "improvement_requires_issue"));
        }
        if confirmed && (v.is_empty() || reviewer.is_empty()) {
            return Err((400, "confirmation_incomplete"));
        }
    }
    let id = old
        .as_ref()
        .and_then(|r| r["id"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let saved = json!({"id":id,"country_code":c,"department_id":d,"inspection_date":day,"template_snapshot":items,"results":results,"duty_name":duty,"supervisor_name":if confirmed{reviewer}else{""},"confirmed_at":confirmed.then_some(&at),"updated_at":at,"updated_by":actor,"revision":rev+1});
    tx.execute("INSERT INTO cadre_records VALUES(?,?,?,?,?,?) ON CONFLICT(country_id,department_id,day) DO UPDATE SET revision=excluded.revision,payload=excluded.payload",params![id,c,d,day,rev+1,saved.to_string()]).map_err(internal)?;
    audit(tx, c, d, actor, op, day, old.as_ref(), &saved, &at)?;
    let response = json!({"record":saved});
    if let Some(key) = receipt {
        key.save(tx, &response)?;
    }
    Ok(response)
}

fn date_valid(db: &Connection, day: &str) -> Result<bool> {
    Ok(day.is_ascii()
        && day.len() == 10
        && month_valid(&day[..7])
        && db
            .query_row("SELECT coalesce(date(?1)=?1,0)", [day], |r| {
                r.get::<_, bool>(0)
            })
            .map_err(internal)?)
}
fn qualified(r: &Value, entry: bool) -> bool {
    if !r["confirmed_at"].is_null() {
        return false;
    }
    let (Some(results), Some(items)) = (r["results"].as_array(), r["template_snapshot"].as_array())
    else {
        return false;
    };
    if results.is_empty() || results.len() != items.len() {
        return false;
    }
    let duty_empty = string(r, "duty_name").trim().is_empty();
    let mut blank = false;
    let valid = results.iter().zip(items).all(|(result, item)| {
        if string(result, "id") != string(item, "id") {
            return false;
        }
        match result["value"].as_str() {
            Some("V" | "\u{03a6}" | "N/A") => true,
            Some("") if entry => {
                blank = true;
                true
            }
            _ => false,
        }
    });
    valid
        && if entry {
            duty_empty || blank
        } else {
            !duty_empty
        }
}
fn default_record(items: &Value) -> Value {
    let results = items
        .as_array()
        .into_iter()
        .flatten()
        .map(|it| json!({"id":it["id"],"value":"","note":""}))
        .collect::<Vec<_>>();
    json!({"template_snapshot":items,"results":results,"duty_name":"","confirmed_at":null})
}

pub fn bulk(db: &Connection, scope: &Scope, actor: &str, op: &str, b: &Value) -> Result<Value> {
    let c = scope.country.as_str();
    let admin = scope.role == "admin";
    let entry = op == "cadre_bulk_entry" || (op == "cadre_bulk_list" && b["mode"] == "entry");
    if !admin && (scope.role != "supervisor" || entry) {
        return Err((403, "forbidden"));
    }
    if op == "cadre_bulk_list" {
        if !matches!(b["mode"].as_str(), Some("entry" | "review")) {
            return Err((400, "invalid_mode"));
        }
        let start = text(b, "start")?;
        let end = text(b, "end")?;
        if !date_valid(db,start)? || !date_valid(db,end)? || start>end || !db.query_row("SELECT julianday(?2)-julianday(?1)<=366 AND (?3=0 OR ?2<=date('now','+8 hours'))",params![start,end,entry],|r|r.get::<_,bool>(0)).map_err(internal)? {return Err((400,"invalid_date"));}
        let mut departments = Vec::new();
        let mut stmt=db.prepare("SELECT id,body FROM departments WHERE country_id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 ORDER BY id").map_err(internal)?;
        for row in stmt
            .query_map([c], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(internal)?
        {
            let (id, doc) = row.map_err(internal)?;
            let rights = rights(db, scope, actor, &id, "cadre")?;
            if rights[0] && (admin || rights[3]) {
                departments.push((id, decode(&doc)?));
            }
        }
        let chosen = b["department_id"].as_str().filter(|s| !s.is_empty());
        if chosen.is_some_and(|d| !departments.iter().any(|(id, _)| id == d)) {
            return Err((400, "invalid_department"));
        }
        let mut records = Vec::new();
        if entry {
            let defaults = default_items()?;
            let mut dates=db.prepare("WITH RECURSIVE days(day) AS (SELECT ?1 UNION ALL SELECT date(day,'+1 day') FROM days WHERE day<?2) SELECT day FROM days").map_err(internal)?;
            for day in dates
                .query_map(params![start, end], |r| r.get::<_, String>(0))
                .map_err(internal)?
            {
                let day = day.map_err(internal)?;
                for (d, _) in departments
                    .iter()
                    .filter(|(d, _)| chosen.is_none_or(|x| x == d))
                {
                    let tmpl = template(db, c, d, &day[..7])?;
                    let old = prior(db, c, d, &day)?;
                    let preview = old.as_ref().cloned().unwrap_or_else(|| {
                        default_record(tmpl.as_ref().map(|t| &t["items"]).unwrap_or(&defaults))
                    });
                    records.push(json!({"id":preview["id"],"department_id":d,"inspection_date":day,"revision":revision(old.as_ref()),"template_revision":revision(tmpl.as_ref()),"duty_name":preview["duty_name"],"eligible":qualified(&preview,true)}));
                }
            }
        } else {
            let mut stmt=db.prepare("SELECT payload,department_id FROM cadre_records WHERE country_id=?1 AND day BETWEEN ?2 AND ?3 AND (?4 IS NULL OR department_id=?4) ORDER BY day,id").map_err(internal)?;
            for row in stmt
                .query_map(params![c, start, end, chosen], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(internal)?
            {
                let (raw, d) = row.map_err(internal)?;
                if departments.iter().any(|(id, _)| id == &d) {
                    let mut record = decode(&raw)?;
                    record["eligible"] = json!(qualified(&record, false));
                    records.push(record);
                }
            }
        }
        return Ok(
            json!({"departments":departments.into_iter().map(|(_,doc)|doc).collect::<Vec<_>>(),"records":records}),
        );
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let (d, day, old) = if entry {
        let d = text(b, "department_id")?.to_string();
        let day = text(b, "inspection_date")?.to_string();
        if b["inspection_confirmed"] != true || !date_valid(&tx, &day)? {
            return Err((400, "invalid_cadre_record"));
        }
        let old = prior(&tx, c, &d, &day)?;
        (d, day, old)
    } else {
        if b["review_confirmed"] != true {
            return Err((400, "review_required"));
        }
        let raw = tx
            .query_row(
                "SELECT payload FROM cadre_records WHERE country_id=? AND id=?",
                params![c, text(b, "id")?],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(internal)?
            .ok_or((409, "record_changed"))?;
        let old = decode(&raw)?;
        (
            text(&old, "department_id")?.to_string(),
            text(&old, "inspection_date")?.to_string(),
            Some(old),
        )
    };
    let rights = rights(&tx, scope, actor, &d, "cadre")?;
    if !rights[0] || (!entry && (!rights[2] || !rights[3])) {
        return Err((403, "forbidden"));
    }
    let receipt = Receipt::from_body(c, actor, op, b)?;
    if let Some(key) = &receipt {
        if let Some(saved) = key.lookup(&tx)? {
            return Ok(saved);
        }
    }
    if b["revision"].as_i64() != Some(revision(old.as_ref())) {
        return Err((409, "record_changed"));
    }
    let tmpl = template(&tx, c, &d, &day[..7])?;
    if entry && old.is_none() && b["template_revision"].as_i64() != Some(revision(tmpl.as_ref())) {
        return Err((409, "record_changed"));
    }
    let defaults = default_items()?;
    let row = old
        .unwrap_or_else(|| default_record(tmpl.as_ref().map(|x| &x["items"]).unwrap_or(&defaults)));
    if !qualified(&row, entry) {
        return Err((409, "not_qualified"));
    }
    let requested_name = text(b, if entry { "duty_name" } else { "reviewer_name" })?.trim();
    if !(1..=100).contains(&requested_name.chars().count()) {
        return Err((
            400,
            if entry {
                "invalid_cadre_record"
            } else {
                "review_required"
            },
        ));
    }
    let mut results = row["results"].clone();
    let old_duty = string(&row, "duty_name");
    if entry {
        for r in results
            .as_array_mut()
            .expect("qualified guard checks array")
        {
            if r["value"] == "" {
                r["value"] = json!("V");
            }
        }
    }
    let write = json!({"department_id":d,"inspection_date":day,"revision":b["revision"],"template_version":"QR18-13-D-monthly-v1","template_revision":revision(tmpl.as_ref()),"duty_name":if entry&&old_duty.trim().is_empty(){requested_name}else{old_duty.as_str()},"supervisor_name":if entry{""}else{requested_name},"confirmed":!entry,"results":results});
    let response = write_record(&tx, scope, actor, op, &write, rights, receipt.as_ref())?;
    tx.commit().map_err(internal)?;
    Ok(response)
}
