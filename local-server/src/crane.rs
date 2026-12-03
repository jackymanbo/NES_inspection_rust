use crate::{access::Scope, internal, receipt::Receipt, text, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use uuid::Uuid;

const INVALID: (u16, &str) = (400, "invalid_crane_record");
const FORBIDDEN: (u16, &str) = (403, "forbidden");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        8..=crate::SCHEMA_VERSION => return Ok(()),
        7 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/008_crane.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 8)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Daily,
    Monthly,
}
impl Kind {
    fn parse(body: &Value) -> Result<Self> {
        match body["kind"].as_str() {
            Some("daily") => Ok(Self::Daily),
            Some("monthly") => Ok(Self::Monthly),
            _ => Err((400, "invalid_crane")),
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Monthly => "monthly",
        }
    }
    fn resource(self) -> &'static str {
        match self {
            Self::Daily => "crane_daily",
            Self::Monthly => "crane_monthly",
        }
    }
    fn valid_mark(self, mark: &str) -> bool {
        match self {
            Self::Daily => matches!(mark, "" | "ˇ" | "×"),
            Self::Monthly => matches!(mark, "" | "X" | "Δ" | "✔" | "─"),
        }
    }
}
fn decode(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(internal)
}
fn revision(v: &Value) -> i64 {
    v["revision"].as_i64().unwrap_or(0)
}
fn month_valid(s: &str) -> bool {
    let b = s.as_bytes();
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

pub fn equipment_details(db: &Connection, scope: &Scope, id: &str) -> Result<(String, Value)> {
    let (dept,raw,group): (String,String,String)=db.query_row("SELECT e.department_id,e.body,coalesce(json_extract(g.body,'$.name_zh'),'') FROM equipment e LEFT JOIN equipment_groups g ON g.id=json_extract(e.body,'$.equipment_group_id') AND g.country_id=e.country_id WHERE e.id=? AND e.country_id=?",params![id,scope.country],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(internal)?.ok_or(FORBIDDEN)?;
    let eq = decode(&raw)?;
    let name = eq["name_zh"].as_str().unwrap_or_default();
    if !eq["archived_at"].is_null()
        || eq["machine_no"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .is_empty()
        || ![name, group.as_str()]
            .iter()
            .any(|s| s.contains("天車") || s.contains("起重機"))
    {
        return Err((400, "invalid_crane"));
    }
    Ok((dept, eq))
}
fn equipment(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    id: &str,
    kind: Kind,
) -> Result<(String, Value, [bool; 4])> {
    let (dep, eq) = equipment_details(db, scope, id)?;
    let rights = permissions(db, scope, actor, &dep, kind.resource())?;
    if !rights[0] {
        return Err(FORBIDDEN);
    }
    Ok((dep, eq, rights))
}
pub fn template(db: &Connection, country: &str, id: &str) -> Result<Value> {
    let row = db
        .query_row(
            "SELECT items,revision FROM crane_templates WHERE country_id=? AND equipment_id=?",
            params![country, id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(internal)?;
    match row {
        None => Ok(Value::Null),
        Some((items, rev)) => Ok(json!({"items":decode(&items)?,"revision":rev})),
    }
}

fn history_index(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    kind: Kind,
    body: &Value,
) -> Result<Value> {
    let department = text(body, "department_id")?;
    if !permissions(db, scope, actor, department, kind.resource())?[0] {
        return Err(FORBIDDEN);
    }
    let month = text(body, "month")?;
    if !month_valid(month) {
        return Err((400, "invalid_month"));
    }
    let page = match body.get("page") {
        None => 1,
        Some(page) => page
            .as_u64()
            .filter(|page| (1..=10_000).contains(page))
            .ok_or((400, "invalid_page"))?,
    };
    const SIZE: u64 = 100;
    let mut query = db.prepare("SELECT id,equipment_id,coalesce(json_extract(payload,'$.inspection_date'),period_date),json_extract(payload,'$.equipment_snapshot.machine_no'),json_extract(payload,'$.equipment_snapshot.name_zh') FROM crane_records WHERE country_id=?1 AND department_id=?2 AND kind=?3 AND period_date>=?4||'-01' AND period_date<date(?4||'-01','+1 month') ORDER BY period_date DESC,id LIMIT ?5 OFFSET ?6").map_err(internal)?;
    let mut rows = query
        .query(params![
            scope.country,
            department,
            kind.key(),
            month,
            SIZE + 1,
            (page - 1) * SIZE
        ])
        .map_err(internal)?;
    let mut records = Vec::new();
    let mut next_page = None;
    while let Some(row) = rows.next().map_err(internal)? {
        if records.len() as u64 == SIZE {
            next_page = Some(page + 1);
            break;
        }
        let field = |i| row.get::<_, String>(i).map_err(internal);
        let optional = |i| row.get::<_, Option<String>>(i).map_err(internal);
        records.push(json!({"id":field(0)?,"equipment_id":field(1)?,"inspection_date":field(2)?,"machine_no":optional(3)?,"name_zh":optional(4)?}));
    }
    Ok(json!({"records":records,"next_page":next_page}))
}

pub fn handle(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    cmd: &str,
    body: &Value,
) -> Result<Value> {
    let kind = Kind::parse(body)?;
    if cmd == "crane_history_index" {
        return history_index(db, scope, actor, kind, body);
    }
    let id = text(body, "equipment_id")?;
    if cmd == "crane_month" {
        let current_department = if body["history_only"] == true {
            None
        } else {
            Some(equipment(db, scope, actor, id, kind)?.0)
        };
        let month = text(body, "month")?;
        if !month_valid(month) {
            return Err((400, "invalid_month"));
        }
        let mut query=db.prepare("SELECT department_id,payload FROM crane_records WHERE country_id=?1 AND equipment_id=?2 AND (?3 IS NULL OR department_id=?3) AND kind=?4 AND period_date>=?5||'-01' AND period_date<date(?5||'-01','+1 month') ORDER BY period_date,id").map_err(internal)?;
        let mut rows = query
            .query(params![
                scope.country,
                id,
                current_department,
                kind.key(),
                month
            ])
            .map_err(internal)?;
        let mut records = Vec::new();
        let mut history_access = std::collections::HashMap::new();
        while let Some(row) = rows.next().map_err(internal)? {
            if current_department.is_none() {
                let owner: String = row.get(0).map_err(internal)?;
                let view = match history_access.entry(owner) {
                    std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        let view = permissions(db, scope, actor, e.key(), kind.resource())?[0];
                        *e.insert(view)
                    }
                };
                if !view {
                    continue;
                }
            }
            records.push(decode(&row.get::<_, String>(1).map_err(internal)?)?);
        }
        let current_template = if current_department.is_some() && kind == Kind::Monthly {
            template(db, &scope.country, id)?
        } else {
            Value::Null
        };
        return Ok(json!({"records":records,"template":current_template}));
    }
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)
        .map_err(internal)?;
    let (dept, eq, rights) = equipment(&tx, scope, actor, id, kind)?;
    let day = text(body, "inspection_date")?;
    let month = day.get(..7).filter(|m| month_valid(m)).ok_or(INVALID)?;
    if day.len() != 10
        || !tx
            .query_row(
                "SELECT coalesce(date(?1)=?1 AND ?1<=date('now','+8 hours'),0)",
                [day],
                |r| r.get::<_, bool>(0),
            )
            .map_err(internal)?
    {
        return Err(INVALID);
    }
    let month_start = format!("{month}-01");
    let period = if kind == Kind::Monthly {
        month_start.as_str()
    } else {
        day
    };
    let prior=tx.query_row("SELECT payload FROM crane_records WHERE country_id=? AND equipment_id=? AND kind=? AND period_date=?",params![scope.country,id,kind.key(),period],|r|r.get::<_,String>(0)).optional().map_err(internal)?.map(|s|decode(&s)).transpose()?.unwrap_or_default();
    let receipt = Receipt::from_body(&scope.country, actor, cmd, body)?;
    let inspector = text(body, "inspector_name")?.trim();
    let leader = text(body, "leader_name")?.trim();
    let supervisor = text(body, "supervisor_name")?.trim();
    let completed = body["completed"].as_bool().ok_or(INVALID)?;
    let confirmed = body["confirmed"].as_bool().ok_or(INVALID)?;
    if inspector.is_empty()
        || [inspector, leader, supervisor]
            .iter()
            .any(|s| s.chars().count() > 100)
    {
        return Err(INVALID);
    }
    if scope.role == "operator" && (!leader.is_empty() || !supervisor.is_empty() || confirmed)
        || confirmed && !rights[3]
        || (prior.is_null() && !rights[1])
        || (!prior.is_null() && !rights[2] && !rights[3])
    {
        return Err(FORBIDDEN);
    }
    if !prior.is_null() && prior["department_id"] != dept {
        return Err((400, "equipment_changed"));
    }
    if let Some(previous) = receipt
        .as_ref()
        .map(|r| r.lookup(&tx))
        .transpose()?
        .flatten()
    {
        return Ok(previous);
    }
    if body["revision"].as_i64() != Some(revision(&prior)) {
        return Err((409, "record_changed"));
    }
    if !prior["confirmed_at"].is_null() && !rights[3] {
        return Err(FORBIDDEN);
    }
    if confirmed && (!completed || supervisor.is_empty()) {
        return Err((400, "confirmation_incomplete"));
    }
    let details = body["details"].as_object().ok_or(INVALID)?;
    let raw_details = &body["details"];
    if raw_details.to_string().len() > 25000
        || details.iter().any(|(k, v)| {
            !matches!(
                k.as_str(),
                "model" | "capacity" | "location" | "hazard" | "risk" | "measures" | "suitability"
            ) || v.as_str().is_none_or(|s| s.chars().count() > 3000)
        })
    {
        return Err(INVALID);
    }
    let (snapshot, template_rev, count) = if kind == Kind::Monthly {
        let (s, v) = if prior.is_null() {
            let t = template(&tx, &scope.country, id)?;
            if t.is_null() {
                (decode(include_str!("crane_defaults.json"))?, 0)
            } else {
                (t["items"].clone(), revision(&t))
            }
        } else {
            (
                prior["template_snapshot"].clone(),
                prior["template_revision"].as_i64().unwrap_or(0),
            )
        };
        if body["template_revision"].as_i64().unwrap_or(0) != v {
            return Err((409, "template_changed"));
        }
        let count = s.as_array().ok_or((500, "storage_error"))?.len();
        (s, v, count)
    } else {
        (Value::Null, 0, 6)
    };
    let answers = body["results"]
        .as_array()
        .filter(|a| a.len() == count)
        .ok_or(INVALID)?;
    for (i, answer) in answers.iter().enumerate() {
        let mark = answer["value"]
            .as_str()
            .filter(|m| kind.valid_mark(m))
            .ok_or(INVALID)?;
        if answer["id"].as_u64() != Some(i as u64 + 1) {
            return Err(INVALID);
        }
        if completed && mark.is_empty() {
            return Err((400, "confirmation_incomplete"));
        }
    }
    if !prior.is_null()
        && !rights[2]
        && (!confirmed
            || prior["results"] != body["results"]
            || prior["details"] != *raw_details
            || prior["inspection_date"] != day
            || prior["inspector_name"] != inspector
            || prior["leader_name"] != leader
            || prior["completed"] != completed)
    {
        return Err(FORBIDDEN);
    }
    for (index, answer) in answers.iter().enumerate() {
        let answer = answer.as_object().ok_or(INVALID)?;
        let rope = kind == Kind::Monthly && index == 6;
        if answer.keys().any(|key| {
            !matches!(key.as_str(), "id" | "value") && !(rope && key == "diameter_measurements")
        }) {
            return Err(INVALID);
        }
        if let Some(measurements) = answer.get("diameter_measurements") {
            let values = measurements.as_object().ok_or(INVALID)?;
            for (key, value) in values {
                let reading = value.as_str().ok_or(INVALID)?;
                if !matches!(key.as_str(), "10" | "12")
                    || reading.len() > 24
                    || (!reading.is_empty()
                        && !reading
                            .parse::<f64>()
                            .is_ok_and(|n| n.is_finite() && n >= 0.0))
                {
                    return Err(INVALID);
                }
            }
        }
    }
    match body.get("batch_mode").and_then(Value::as_str) {
        None if body.get("batch_mode").is_none() => (),
        Some("entry") => {
            if !matches!(scope.role.as_str(), "admin" | "supervisor") {
                return Err(FORBIDDEN);
            }
            if !prior.is_null()
                || confirmed
                || !completed
                || answers
                    .iter()
                    .any(|a| a["value"] != if kind == Kind::Daily { "ˇ" } else { "✔" })
            {
                return Err((409, "not_qualified"));
            }
            if kind == Kind::Monthly && answers.len() >= 7 {
                let measurements = &answers[6]["diameter_measurements"];
                let mut present = false;
                for (key, minimum) in [("10", 9.3), ("12", 11.16)] {
                    if let Some(reading) = measurements[key].as_str().filter(|s| !s.is_empty()) {
                        present = true;
                        if reading.parse::<f64>().map_or(true, |n| n < minimum) {
                            return Err((409, "not_qualified"));
                        }
                    }
                }
                if !present {
                    return Err((409, "not_qualified"));
                }
            }
        }
        Some("review") => {
            if !rights[3] {
                return Err(FORBIDDEN);
            }
            if prior.is_null()
                || !prior["confirmed_at"].is_null()
                || !confirmed
                || prior["completed"] != true
                || !completed
                || prior["results"] != body["results"]
                || prior["details"] != *raw_details
                || prior["inspection_date"] != day
                || prior["inspector_name"] != inspector
                || prior["leader_name"] != leader
                || answers.iter().any(|a| {
                    if kind == Kind::Daily {
                        a["value"] != "ˇ"
                    } else {
                        !matches!(a["value"].as_str(), Some("✔" | "─"))
                    }
                })
            {
                return Err((409, "not_qualified"));
            }
        }
        _ => return Err(INVALID),
    }
    let now: String = tx
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })
        .map_err(internal)?;
    let rid = prior["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let rev = revision(&prior) + 1;
    let equipment_snapshot = if prior.is_null() {
        json!({"machine_no":eq["machine_no"],"property_no":eq["property_no"],"name_zh":eq["name_zh"]})
    } else {
        prior["equipment_snapshot"].clone()
    };
    let record = json!({"id":rid,"country_code":scope.country,"department_id":dept,"equipment_id":id,"kind":kind.key(),"period_date":period,"inspection_date":day,"equipment_snapshot":equipment_snapshot,"results":answers,"details":raw_details,"inspector_name":inspector,"leader_name":leader,"supervisor_name":if confirmed{supervisor}else{""},"completed":completed,"confirmed_at":confirmed.then_some(&now),"revision":rev,"updated_at":now,"updated_by":actor,"template_snapshot":snapshot,"template_revision":template_rev});
    let serialized = record.to_string();
    tx.execute("INSERT INTO crane_records VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,payload=excluded.payload",params![rid,scope.country,dept,id,kind.key(),period,rev,serialized]).map_err(internal)?;
    tx.execute(
        "INSERT INTO crane_audit(record_id,revision,actor,changed_at,before_json,after_json) VALUES(?,?,?,?,?,?)",
        params![
            rid,
            rev,
            actor,
            now,
            (!prior.is_null()).then(|| prior.to_string()),
            serialized
        ],
    )
    .map_err(internal)?;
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
    fn crane_scoped_daily_and_monthly_records() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch(
            "INSERT INTO accounts VALUES('a','operator','unused'),('b','supervisor','unused');",
        )
        .map_err(internal)?;
        crate::catalog::migrate(&mut db)?;
        crate::daily::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        crate::scale::migrate(&mut db)?;
        crate::cadre::migrate(&mut db)?;
        crate::fire::migrate(&mut db)?;
        migrate(&mut db)?;
        migrate(&mut db)?;
        crate::fire::migrate(&mut db)?;
        db.execute_batch("PRAGMA foreign_keys=ON; UPDATE equipment SET body=json_set(body,'$.name_zh','天車','$.machine_no','A') WHERE id='eq'; INSERT INTO equipment SELECT 'crane-b',country_id,department_id,'B',json_set(body,'$.machine_no','B') FROM equipment WHERE id='eq'; INSERT INTO resource_grants VALUES('b','TW','dept','crane_daily',1,0,0,1);").map_err(internal)?;
        let operator = Scope {
            country: "TW".into(),
            department: Some("dept".into()),
            role: "operator".into(),
        };
        let supervisor = Scope {
            country: "TW".into(),
            department: None,
            role: "supervisor".into(),
        };
        let outside = Scope {
            country: "MX".into(),
            department: None,
            role: "admin".into(),
        };
        let check = |who: &Scope, actor, cmd, body: &Value| handle(&db, who, actor, cmd, body);
        let daily = (1..=6)
            .map(|i| json!({"id":i,"value":"ˇ"}))
            .collect::<Vec<_>>();
        let mut body = json!({"equipment_id":"eq","kind":"daily","inspection_date":"2024-02-29","revision":0,"results":daily,"details":{"measures":"First measure"},"inspector_name":"Operator","leader_name":"","supervisor_name":"","completed":true,"confirmed":false});
        assert_eq!(check(&outside, "b", "crane_save", &body), Err(FORBIDDEN));
        body["results"][0]["value"] = json!("");
        assert_eq!(
            check(&operator, "a", "crane_save", &body),
            Err((400, "confirmation_incomplete"))
        );
        body["results"][0]["value"] = json!("ˇ");
        body["client_request_id"] = json!(Uuid::new_v4().to_string());
        let first = check(&operator, "a", "crane_save", &body)?;
        assert_eq!(check(&operator, "a", "crane_save", &body)?, first);
        body.as_object_mut().unwrap().remove("client_request_id");
        assert_eq!(
            check(&operator, "a", "crane_save", &body),
            Err((409, "record_changed"))
        );
        body["equipment_id"] = json!("crane-b");
        assert_ne!(
            check(&operator, "a", "crane_save", &body)?["record"]["id"],
            first["record"]["id"]
        );
        body["equipment_id"] = json!("eq");
        body["revision"] = json!(1);
        body["confirmed"] = json!(true);
        body["supervisor_name"] = json!("Supervisor");
        assert_eq!(check(&operator, "a", "crane_save", &body), Err(FORBIDDEN));
        body["details"]["measures"] = json!("tampered");
        assert_eq!(check(&supervisor, "b", "crane_save", &body), Err(FORBIDDEN));
        body["details"]["measures"] = json!("First measure");
        let confirmed = check(&supervisor, "b", "crane_save", &body)?;
        assert!(!confirmed["record"]["confirmed_at"].is_null());
        let query = json!({"equipment_id":"eq","kind":"daily","month":"2024-02"});
        assert_eq!(
            check(&operator, "a", "crane_month", &query)?["records"],
            json!([confirmed["record"]])
        );
        body["kind"] = json!("monthly");
        body["revision"] = json!(0);
        body["confirmed"] = json!(false);
        body["supervisor_name"] = json!("");
        body["results"] = json!((1..=22)
            .map(|i| json!({"id":i,"value":"✔"}))
            .collect::<Vec<_>>());
        body["results"][6]["diameter_measurements"] = json!({"10":"9.76"});
        let monthly = check(&operator, "a", "crane_save", &body)?;
        assert_eq!(monthly["record"]["period_date"], "2024-02-01");
        assert_eq!(
            monthly["record"]["template_snapshot"]
                .as_array()
                .unwrap()
                .len(),
            22
        );
        body["inspection_date"] = json!("2024-02-27");
        assert_eq!(
            check(&operator, "a", "crane_save", &body),
            Err((409, "record_changed"))
        );
        let new_template = json!([{"id":1,"name":{"zh":"新題目"},"standard":{"zh":"新標準"}}]);
        db.execute(
            "INSERT INTO crane_templates VALUES('eq','TW',?,1)",
            [new_template.to_string()],
        )
        .map_err(internal)?;
        let month_query = json!({"equipment_id":"eq","kind":"monthly","month":"2024-02"});
        let lookup = check(&operator, "a", "crane_month", &month_query)?;
        assert_eq!(lookup["template"]["items"], new_template);
        assert_eq!(
            lookup["records"][0]["template_snapshot"],
            monthly["record"]["template_snapshot"]
        );
        assert_eq!(
            lookup["records"][0]["results"][6]["diameter_measurements"]["10"],
            "9.76"
        );
        body["inspection_date"] = json!("2024-03-01");
        assert_eq!(
            check(&operator, "a", "crane_save", &body),
            Err((409, "template_changed"))
        );
        db.execute(
            "UPDATE equipment SET body=json_set(body,'$.archived_at','2024-03-01') WHERE id='eq'",
            [],
        )
        .map_err(internal)?;
        assert_eq!(
            check(&operator, "a", "crane_month", &month_query),
            Err((400, "invalid_crane"))
        );
        db.execute(
            "INSERT INTO departments VALUES('destination','TW','{}')",
            [],
        )
        .map_err(internal)?;
        db.execute("UPDATE equipment SET department_id='destination',body=json_remove(body,'$.archived_at') WHERE id='eq'", []).map_err(internal)?;
        let destination = Scope {
            department: Some("destination".into()),
            country: operator.country.clone(),
            role: operator.role.clone(),
        };
        let monthly_history =
            json!({"equipment_id":"eq","kind":"monthly","month":"2024-02","history_only":true});
        let daily_history =
            json!({"equipment_id":"eq","kind":"daily","month":"2024-02","history_only":true});
        let historical = check(&operator, "a", "crane_month", &monthly_history)
            .expect("the original department can read its saved month independently of current catalog ownership");
        assert_eq!(historical["records"], json!([monthly["record"]]));
        assert!(historical["template"].is_null());
        assert_eq!(
            check(&operator, "a", "crane_month", &daily_history)?["records"],
            json!([confirmed["record"]])
        );
        assert_eq!(
            check(&destination, "a", "crane_month", &monthly_history)?["records"],
            json!([])
        );
        assert_eq!(
            check(&outside, "b", "crane_month", &monthly_history)?["records"],
            json!([])
        );
        assert_eq!(
            check(&destination, "a", "crane_month", &month_query)?["template"]["items"],
            new_template
        );
        assert_eq!(
            check(&destination, "a", "crane_month", &month_query)?["records"],
            json!([])
        );
        assert_eq!(
            check(&operator, "a", "crane_month", &month_query),
            Err(FORBIDDEN)
        );
        body["inspection_date"] = json!("2024-02-29");
        body["revision"] = json!(1);
        assert_eq!(
            check(&destination, "a", "crane_save", &body),
            Err((400, "equipment_changed"))
        );
        assert_eq!(check(&operator, "a", "crane_save", &body), Err(FORBIDDEN));
        let count: i64 = db
            .query_row("SELECT count(*) FROM crane_audit", [], |r| r.get(0))
            .map_err(internal)?;
        assert_eq!(count, 4);
        Ok(())
    }
}

pub fn permissions(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    dept: &str,
    resource: &str,
) -> Result<[bool; 4]> {
    crate::access::resource_permissions(
        db,
        scope,
        actor,
        dept,
        resource,
        resource == "crane_settings",
    )
}
