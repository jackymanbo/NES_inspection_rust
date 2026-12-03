use crate::{access::Scope, internal, Result};
use chrono::{DateTime, Datelike, Days, NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const INVALID: (u16, &str) = (400, "invalid_calendar");

pub fn migrate(db: &mut Connection) -> Result<()> {
    migrate_at(db, Utc::now())
}

fn migrate_at(db: &mut Connection, now: DateTime<Utc>) -> Result<()> {
    let tx = db.transaction().map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        16..=crate::SCHEMA_VERSION => return Ok(()),
        15 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/016_company_calendar.sql"))
        .map_err(internal)?;
    for (country, zone) in [
        ("TW", chrono_tz::Asia::Taipei),
        ("VM", chrono_tz::Asia::Ho_Chi_Minh),
        ("MX", chrono_tz::America::Mexico_City),
    ] {
        tx.execute(
            "INSERT INTO company_calendars SELECT id,?,1,1,?,1,NULL FROM countries WHERE id=?",
            params![
                zone.name(),
                now.with_timezone(&zone).date_naive().to_string(),
                country
            ],
        )
        .map_err(internal)?;
    }
    tx.pragma_update(None, "user_version", 16)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

struct Calendar {
    zone: Tz,
    enabled: bool,
    weekends: bool,
    effective: NaiveDate,
    revision: i64,
    last: Option<DateTime<Utc>>,
    legacy_history_through: Option<DateTime<Utc>>,
}

impl Calendar {
    fn read(db: &Connection, country: &str) -> Result<Self> {
        let (zone, enabled, weekends, effective, revision, last, history): (String,bool,bool,String,i64,Option<String>,Option<String>) = db.query_row("SELECT timezone,enabled,weekends_off,effective_date,revision,last_run_at,legacy_history_through FROM company_calendars WHERE country_id=?",[country],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(internal)?;
        Ok(Self {
            zone: zone.parse().map_err(internal)?,
            enabled,
            weekends,
            effective: effective.parse().map_err(internal)?,
            revision,
            last: last.map(|s| s.parse()).transpose().map_err(internal)?,
            legacy_history_through: history.map(|s| s.parse()).transpose().map_err(internal)?,
        })
    }

    fn json(&self) -> Value {
        json!({"timezone": self.zone.name(), "enabled":self.enabled, "weekends_off":self.weekends, "effective_date":self.effective.to_string(), "revision":self.revision, "last_run_at":self.last.map(|t|t.to_rfc3339())})
    }
}

fn due(day: NaiveDate, c: &Calendar, override_kind: &str) -> Option<(&'static str, DateTime<Utc>)> {
    if day < c.effective || override_kind == "workday" {
        return None;
    }
    let dow = day.weekday().number_from_monday();
    let (reason, delta) = if dow >= 6 && (c.weekends || override_kind == "holiday") {
        ("weekend", 8 - dow)
    } else if override_kind == "holiday" {
        ("holiday", 1)
    } else {
        return None;
    };
    let noon = day
        .checked_add_days(Days::new(delta.into()))?
        .and_hms_opt(12, 0, 0)?;
    Some((reason, noon.and_local_timezone(c.zone).latest()?.to_utc()))
}

fn rows<T>(
    db: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
    read: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let mut q = db.prepare(sql).map_err(internal)?;
    let mapped = q.query_map(args, read).map_err(internal)?;
    mapped
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)
}

fn days(db: &Connection, country: &str, year: i64) -> Result<Vec<Value>> {
    rows(db,"SELECT day,kind,label FROM company_calendar_days WHERE country_id=? AND day BETWEEN ? AND ? ORDER BY day",params![country,format!("{year}-01-01"),format!("{year}-12-31")],|r|Ok(json!({"calendar_date":r.get::<_,String>(0)?, "day_type":r.get::<_,String>(1)?, "label":r.get::<_,String>(2)?})))
}

pub(crate) fn date(v: &Value) -> Result<NaiveDate> {
    let s = v.as_str().ok_or(INVALID)?;
    let d: NaiveDate = s.parse().map_err(|_| INVALID)?;
    if d.to_string() != s || !(2000..=2100).contains(&d.year()) {
        return Err(INVALID);
    }
    Ok(d)
}

pub fn dashboard_status(db: &Connection, scope: &Scope, b: &Value) -> Result<Value> {
    let year = b["year"]
        .as_i64()
        .filter(|y| (2000..=2100).contains(y))
        .ok_or(INVALID)?;
    let c = Calendar::read(db, &scope.country)?;
    Ok(
        json!({"calendar":{"timezone":c.zone.name(),"enabled":c.enabled,"weekends_off":c.weekends,"effective_date":c.effective.to_string()},"days":days(db,&scope.country,year)?}),
    )
}

pub fn action(db: &Connection, scope: &Scope, actor: &str, b: &Value) -> Result<Value> {
    action_at(db, scope, actor, b, Utc::now())
}

fn action_at(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    b: &Value,
    now: DateTime<Utc>,
) -> Result<Value> {
    if scope.role != "admin" {
        return Err((403, "forbidden"));
    }
    let country = &scope.country;
    let year = b["year"]
        .as_i64()
        .filter(|y| (2000..=2100).contains(y))
        .ok_or(INVALID)?;
    if b["action"] == "calendar_get" {
        return Ok(
            json!({"calendar":Calendar::read(db,country)?.json(),"days":days(db,country,year)?}),
        );
    }
    let tx = db.unchecked_transaction().map_err(internal)?;
    let old = Calendar::read(&tx, country)?;
    if b["revision"].as_i64() != Some(old.revision) {
        return Err((409, "record_changed"));
    }
    let c = Calendar {
        zone: b["timezone"]
            .as_str()
            .ok_or(INVALID)?
            .parse()
            .map_err(|_| INVALID)?,
        enabled: b["enabled"].as_bool().ok_or(INVALID)?,
        weekends: b["weekends_off"].as_bool().ok_or(INVALID)?,
        effective: date(&b["effective_date"])?,
        revision: old.revision + 1,
        last: None,
        legacy_history_through: old.legacy_history_through,
    };
    if c.effective < old.effective {
        return Err(INVALID);
    }
    let mut seen = BTreeSet::new();
    let mut overrides = Vec::new();
    for d in b["days"]
        .as_array()
        .filter(|v| v.len() <= 366)
        .ok_or(INVALID)?
    {
        let day = date(&d["date"])?;
        let kind = d["type"]
            .as_str()
            .filter(|s| matches!(*s, "holiday" | "workday"))
            .ok_or(INVALID)?;
        let label = d["label"]
            .as_str()
            .map(str::trim)
            .filter(|s| (1..=100).contains(&s.chars().count()))
            .ok_or(INVALID)?;
        if i64::from(day.year()) != year || !seen.insert(day) {
            return Err(INVALID);
        }
        overrides.push((day.to_string(), kind, label));
    }
    let prior = days(&tx, country, year)?;
    let stamp = now.to_rfc3339();
    tx.execute(
        "DELETE FROM company_calendar_days WHERE country_id=? AND day BETWEEN ? AND ?",
        params![country, format!("{year}-01-01"), format!("{year}-12-31")],
    )
    .map_err(internal)?;
    for (d, k, l) in overrides {
        tx.execute(
            "INSERT INTO company_calendar_days VALUES(?,?,?,?)",
            params![country, d, k, l],
        )
        .map_err(internal)?;
    }
    tx.execute("UPDATE company_calendars SET timezone=?,enabled=?,weekends_off=?,effective_date=?,revision=?,last_run_at=NULL WHERE country_id=?",params![c.zone.name(),c.enabled,c.weekends,c.effective.to_string(),c.revision,country]).map_err(internal)?;
    tx.execute("INSERT INTO company_calendar_audit(country_id,actor,previous,next,changed_at) VALUES(?,?,?,?,?)",params![country,actor,json!({"calendar":old.json(),"year":year,"days":prior}).to_string(),json!({"calendar":c.json(),"year":year,"days":days(&tx,country,year)?}).to_string(),stamp]).map_err(internal)?;
    for (id,day,kind) in rows(&tx,"SELECT s.id,s.day,coalesce(d.kind,'') FROM calendar_auto_stops s LEFT JOIN company_calendar_days d ON d.country_id=s.country_id AND d.day=s.day WHERE s.country_id=? AND s.revoked_at IS NULL",[country],|r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))? {
        if due(day.parse().map_err(internal)?,&c,&kind).is_none() {
            tx.execute("UPDATE calendar_auto_stops SET revoked_at=?,revoked_reason='calendar_changed' WHERE id=?",params![stamp,id]).map_err(internal)?;
        }
    }
    tx.commit().map_err(internal)?;
    Ok(json!({"calendar":c.json()}))
}

pub fn run(db: &Connection, now: DateTime<Utc>) -> Result<usize> {
    let mut created = 0;
    for country in rows(
        db,
        "SELECT country_id FROM company_calendars WHERE enabled=1",
        [],
        |r| r.get::<_, String>(0),
    )? {
        let c = Calendar::read(db, &country)?;
        let local = now.with_timezone(&c.zone);
        let today = local.date_naive();
        if local.hour() < 12
            || c.last
                .is_some_and(|t| t.with_timezone(&c.zone).date_naive() >= today)
        {
            continue;
        }
        let tx = db.unchecked_transaction().map_err(internal)?;
        let stamp = now.to_rfc3339();
        // Old snapshots provide historical marks, not historical equipment eligibility. Never
        // reconstruct an already-due mark from today's assignments. Include the two preceding
        // dates because a Saturday's deadline can fall on the export date (Monday at noon).
        let start = c
            .legacy_history_through
            .and_then(|stamp| {
                stamp
                    .with_timezone(&c.zone)
                    .date_naive()
                    .checked_sub_days(Days::new(2))
            })
            .map_or(c.effective, |first| first.max(c.effective));
        let overrides = rows(&tx,"SELECT day,kind,label FROM company_calendar_days WHERE country_id=? AND day>=? AND day<?",params![country,start.to_string(),today.to_string()],|r|Ok((r.get::<_,String>(0)?,(r.get::<_,String>(1)?,r.get::<_,String>(2)?))))?.into_iter().collect::<std::collections::HashMap<_,_>>();
        let equipment=rows(&tx,"SELECT e.id,max(ee.eligible_at,ae.eligible_at) FROM equipment e JOIN departments d ON d.id=e.department_id AND d.country_id=e.country_id JOIN assignments a ON a.equipment_id=e.id AND a.country_id=e.country_id AND a.kind='daily' JOIN calendar_assignment_eligibility ae ON ae.equipment_id=e.id JOIN calendar_equipment_eligibility ee ON ee.equipment_id=e.id LEFT JOIN equipment_groups g ON g.id=json_extract(e.body,'$.equipment_group_id') AND g.country_id=e.country_id WHERE e.country_id=? AND coalesce(json_extract(d.body,'$.is_active'),1)=1 AND coalesce(json_extract(d.body,'$.in_equipment_directory'),1)=1 AND coalesce(json_extract(e.body,'$.status'),'active')='active' AND json_extract(e.body,'$.archived_at') IS NULL AND instr(coalesce(json_extract(e.body,'$.name_zh'),'')||' '||coalesce(json_extract(g.body,'$.name_zh'),''),'天車')=0 AND instr(coalesce(json_extract(e.body,'$.name_zh'),'')||' '||coalesce(json_extract(g.body,'$.name_zh'),''),'起重機')=0",[&country],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))?.into_iter().map(|(id,s)|Ok((id,DateTime::from_timestamp(s,0).ok_or((500,"invalid_eligibility_date"))?.with_timezone(&c.zone).date_naive()))).collect::<Result<Vec<_>>>()?;
        {
            let mut insert=tx.prepare("INSERT INTO calendar_auto_stops(country_id,equipment_id,day,reason,holiday_label,timezone,due_at,created_at,calendar_revision) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9 WHERE NOT EXISTS (SELECT 1 FROM records WHERE country_id=?1 AND equipment_id=?2 AND day=?3) ON CONFLICT(country_id,equipment_id,day) WHERE revoked_at IS NULL DO NOTHING").map_err(internal)?;
            let mut day = start;
            while day < today {
                let key = day.to_string();
                let (kind, label) = overrides
                    .get(&key)
                    .map(|(k, l)| (k.as_str(), l.as_str()))
                    .unwrap_or(("", ""));
                if let Some((reason, deadline)) = due(day, &c, kind).filter(|(_, d)| {
                    *d <= now
                        && c.legacy_history_through
                            .is_none_or(|snapshot| *d > snapshot)
                }) {
                    for (id, eligible) in &equipment {
                        if *eligible <= day {
                            created += insert
                                .execute(params![
                                    country,
                                    id,
                                    key,
                                    reason,
                                    label,
                                    c.zone.name(),
                                    deadline.to_rfc3339(),
                                    stamp,
                                    c.revision
                                ])
                                .map_err(internal)?;
                        }
                    }
                }
                day = day.succ_opt().ok_or(INVALID)?;
            }
        }
        tx.execute(
            "UPDATE company_calendars SET last_run_at=? WHERE country_id=?",
            params![stamp, country],
        )
        .map_err(internal)?;
        tx.commit().map_err(internal)?;
    }
    Ok(created)
}

#[cfg(test)]
pub fn workspace(db: &Connection, scope: &Scope) -> Result<Vec<Value>> {
    scoped_workspace(db, scope, None)
}
pub fn scoped_workspace(
    db: &Connection,
    scope: &Scope,
    managed: Option<&str>,
) -> Result<Vec<Value>> {
    rows(db,"SELECT s.equipment_id,s.day,s.reason,s.holiday_label,s.due_at FROM calendar_auto_stops s JOIN equipment e ON e.id=s.equipment_id AND e.country_id=s.country_id WHERE s.country_id=?1 AND ((?3 IS NOT NULL AND e.department_id IN(SELECT value FROM json_each(?3))) OR (?3 IS NULL AND (?2 IS NULL OR e.department_id=?2))) AND s.revoked_at IS NULL ORDER BY s.day,s.equipment_id",params![scope.country,scope.department,managed],|r|Ok(json!({"equipment_id":r.get::<_,String>(0)?,"inspection_date":r.get::<_,String>(1)?,"reason":r.get::<_,String>(2)?,"holiday_label":r.get::<_,String>(3)?,"due_at":r.get::<_,String>(4)?})))
}

pub fn timezone(db: &Connection, country: &str) -> Result<&'static str> {
    Ok(Calendar::read(db, country)?.zone.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_noon_uses_iana_rules_and_workday_precedence() {
        let mut c = Calendar {
            zone: chrono_tz::Asia::Taipei,
            enabled: true,
            weekends: true,
            effective: "2025-02-01".parse().unwrap(),
            revision: 1,
            last: None,
            legacy_history_through: None,
        };
        let sat = "2025-02-01".parse().unwrap();
        let sun = "2025-02-02".parse().unwrap();
        let monday = "2025-02-03".parse().unwrap();
        assert_eq!(
            due(sat, &c, "").unwrap().1.to_rfc3339(),
            "2025-02-03T04:00:00+00:00"
        );
        assert_eq!(due(sun, &c, "").unwrap().1, due(sat, &c, "").unwrap().1);
        assert!(due(sat, &c, "workday").is_none());
        assert!(due("2025-01-31".parse().unwrap(), &c, "holiday").is_none());
        c.zone = chrono_tz::America::Tijuana;
        assert_eq!(
            due(monday, &c, "holiday").unwrap().1.to_rfc3339(),
            "2025-02-04T20:00:00+00:00"
        );
        assert_eq!(
            due("2025-07-14".parse().unwrap(), &c, "holiday")
                .unwrap()
                .1
                .to_rfc3339(),
            "2025-07-15T19:00:00+00:00"
        );
        c.weekends = false;
        assert!(due(sat, &c, "").is_none());
        assert_eq!(due(sat, &c, "holiday").unwrap().0, "weekend");
    }

    #[test]
    fn schedules_once_scopes_marks_revokes_and_preserves_history() -> Result<()> {
        fn utc(s: &str) -> DateTime<Utc> {
            s.parse().unwrap()
        }
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        crate::catalog::migrate(&mut db)?;
        crate::daily::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        db.pragma_update(None, "user_version", 15)
            .map_err(internal)?;
        migrate_at(&mut db, utc("2025-02-01T00:00:00Z"))?;
        db.execute_batch(include_str!("migrations/027_legacy_calendar.sql"))
            .map_err(internal)?;
        db.execute_batch(r#"
          INSERT INTO accounts(code,role,hash) VALUES('admin','admin','x');
          INSERT INTO departments VALUES ('other','TW','{}'),('mex','MX','{}');
          INSERT INTO equipment VALUES ('other','TW','other','other','{}'),('mex','MX','mex','mex','{}'),
            ('new','TW','dept','new','{}'),('crane','TW','dept','crane','{"name_zh":"天車"}'),
            ('arch','TW','dept','arch','{"archived_at":"2025-02-01"}'),('inactive','TW','dept','inactive','{"status":"inactive"}'),
            ('unassigned','TW','dept','unassigned','{}'),('existing','TW','dept','existing','{}');
          INSERT INTO forms VALUES ('mx-daily','MX','daily');
          INSERT INTO assignments VALUES ('mex','mx-daily','MX','daily'),('new','daily','TW','daily'),('crane','daily','TW','daily'),
             ('arch','daily','TW','daily'),('inactive','daily','TW','daily'),('existing','daily','TW','daily'),('other','daily','TW','daily');
          UPDATE calendar_equipment_eligibility SET eligible_at=unixepoch('2025-01-01');
          UPDATE calendar_assignment_eligibility SET eligible_at=unixepoch('2025-01-01');
          UPDATE calendar_assignment_eligibility SET eligible_at=unixepoch('2025-02-03') WHERE equipment_id='new';
          INSERT INTO records(id,country_id,equipment_id,form_id,form_version,day,shift,created,actor,inspector_name,overall,status,is_draft) VALUES
             ('old-draft','TW','existing','daily','v1','2025-02-01','night','2025-02-01','admin','Admin','normal','pending',1),
             ('old-return','TW','existing','daily','v1','2025-02-02','day','2025-02-02','admin','Admin','normal','rejected',0);
        "#).map_err(internal)?;
        let scope = Scope {
            country: "TW".into(),
            department: Some("dept".into()),
            role: "admin".into(),
        };
        let mx = Scope {
            country: "MX".into(),
            department: None,
            role: "admin".into(),
        };
        let op = Scope {
            country: "TW".into(),
            department: Some("dept".into()),
            role: "operator".into(),
        };
        let get = json!({"action":"calendar_get","year":2025});
        assert_eq!(action(&db, &op, "admin", &get), Err((403, "forbidden")));
        assert_eq!(run(&db, utc("2025-02-03T03:59:59Z"))?, 0);
        assert_eq!(run(&db, utc("2025-02-03T04:00:00Z"))?, 4);
        assert_eq!(run(&db, utc("2025-02-03T04:00:01Z"))?, 0);
        assert_eq!(
            workspace(&db, &scope)?
                .iter()
                .map(|r| r["equipment_id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["eq", "eq"]
        );
        assert!(workspace(&db, &mx)?.is_empty());
        assert_eq!(run(&db, utc("2025-02-03T18:00:00Z"))?, 2);
        assert_eq!(workspace(&db, &mx)?.len(), 2);
        let mut save = json!({"action":"calendar_save","year":2025,"revision":1,"timezone":"Asia/Taipei","enabled":false,"weekends_off":true,"effective_date":"2025-02-01","days":[{"date":"2025-02-01","type":"workday","label":" Makeup "}]});
        let now = utc("2025-02-03T19:00:00Z");
        action_at(&db, &scope, "admin", &save, now)?;
        assert_eq!(
            action_at(&db, &scope, "admin", &save, now),
            Err((409, "record_changed"))
        );
        assert_eq!(
            action(&db, &scope, "admin", &get)?["days"][0]["label"],
            "Makeup"
        );
        assert_eq!(workspace(&db, &scope)?[0]["inspection_date"], "2025-02-02");
        db.execute("INSERT INTO records(id,country_id,equipment_id,form_id,form_version,day,shift,created,actor,inspector_name,overall,is_draft) VALUES ('human','TW','eq','daily','v1','2025-02-02','night','2025-02-03','admin','Admin','normal',1)",[]).map_err(internal)?;
        assert!(workspace(&db, &scope)?.is_empty());
        assert_eq!(run(&db, utc("2025-02-04T04:00:00Z"))?, 0);
        save["revision"] = json!(2);
        save["enabled"] = json!(true);
        save["days"] =
            json!([{ "date":"2025-02-03", "type":"holiday", "label":"Company holiday" }]);
        action_at(&db, &scope, "admin", &save, now)?;
        migrate_at(&mut db, utc("2025-02-04T04:00:00Z"))?;
        assert_eq!(run(&db, utc("2025-02-04T04:00:00Z"))?, 6);
        assert_eq!(run(&db, utc("2025-02-04T04:00:00Z"))?, 0);
        let history=rows(&db,"SELECT revoked_reason FROM calendar_auto_stops WHERE equipment_id='eq' AND revoked_at IS NOT NULL ORDER BY id",[],|r|r.get::<_,String>(0))?;
        assert_eq!(history, ["calendar_changed", "inspection_entered"]);
        assert_eq!(
            rows(&db, "SELECT id FROM records", [], |r| r.get::<_, String>(0))?.len(),
            3
        );
        // Add an eligible machine that was never marked in the legacy snapshot. Export was
        // before the Monday noon deadline for the latest weekend, but after older deadlines.
        db.execute(
            "INSERT INTO equipment VALUES ('newly-imported','TW','dept','extra','{}')",
            [],
        )
        .map_err(internal)?;
        db.execute(
            "INSERT INTO assignments VALUES ('newly-imported','daily','TW','daily')",
            [],
        )
        .map_err(internal)?;
        for table in [
            "calendar_equipment_eligibility",
            "calendar_assignment_eligibility",
        ] {
            db.execute(&format!("UPDATE {table} SET eligible_at=unixepoch('2025-01-01') WHERE equipment_id='newly-imported'"),[]).map_err(internal)?;
        }
        db.execute("UPDATE company_calendars SET effective_date='2025-01-01',legacy_history_through='2025-02-03T03:59:59Z',last_run_at=NULL WHERE country_id='TW'",[]).map_err(internal)?;
        run(&db, utc("2025-02-04T04:00:00Z"))?;
        let days = rows(
            &db,
            "SELECT day FROM calendar_auto_stops WHERE equipment_id='newly-imported' ORDER BY day",
            [],
            |r| r.get::<_, String>(0),
        )?;
        assert_eq!(days, ["2025-02-01", "2025-02-02", "2025-02-03"]);
        Ok(())
    }
}
