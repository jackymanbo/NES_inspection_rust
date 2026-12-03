use super::{conflict, hash, string, timestamp, Result, Source};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) const TABLES: &[&str] = &[
    "company_calendars",
    "company_calendar_days",
    "calendar_auto_stops",
];

pub(super) fn require_snapshot(tables: &Map<String, Value>) -> Result<()> {
    if TABLES.iter().any(|table| tables.contains_key(*table))
        && (tables
            .get(TABLES[0])
            .and_then(Value::as_array)
            .is_none_or(|rows| rows.len() != 1)
            || TABLES[1..]
                .iter()
                .any(|table| tables.get(*table).and_then(Value::as_array).is_none()))
    {
        return Err("calendar snapshot requires one company_calendars row and both company_calendar_days and calendar_auto_stops arrays".into());
    }
    Ok(())
}

fn instant(row: &Value, field: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(string(row, field)?)?.to_utc())
}
fn id(row: &Value) -> Result<&str> {
    let key = string(row, "id")?;
    if Uuid::parse_str(key)?.to_string() != key {
        return Err("noncanonical calendar row ID".into());
    }
    Ok(key)
}
fn revision(row: &Value, field: &str) -> Result<i64> {
    row[field]
        .as_i64()
        .filter(|v| (1..=i64::from(i32::MAX)).contains(v))
        .ok_or_else(|| format!("invalid {field}").into())
}
fn timezone(row: &Value) -> Result<&str> {
    let name = string(row, "timezone")?;
    name.parse::<Tz>()
        .map_err(|_| "invalid calendar timezone")?;
    Ok(name)
}
fn one_of<'a>(row: &'a Value, name: &str, values: &[&str]) -> Result<&'a str> {
    let value = string(row, name)?;
    if values.contains(&value) {
        Ok(value)
    } else {
        Err(format!("invalid {name}").into())
    }
}
fn unique(seen: &mut BTreeSet<(String, String)>, group: &str, key: String) -> Result<()> {
    if seen.insert((group.to_string(), key)) {
        Ok(())
    } else {
        Err("duplicate calendar row or slot".into())
    }
}

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    table: &str,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
) -> Result<bool> {
    let country = source.country;
    if string(row, "country_code")? != country {
        return Err("row belongs to another country".into());
    }
    let old = id(row)?;
    unique(seen, table, old.to_string())?;
    let (digest, target, detail) = match table {
        "company_calendars" => {
            let actor = if row["updated_by"].is_null() {
                None
            } else {
                Some(source.account(db, string(row, "updated_by")?)?)
            };
            timestamp(row, "updated_at")?;
            let tz = timezone(row)?;
            let enabled = row["enabled"]
                .as_bool()
                .ok_or("invalid calendar enabled flag")?;
            let weekends = row["weekends_off"]
                .as_bool()
                .ok_or("invalid calendar weekend flag")?;
            let effective =
                crate::company_calendar::date(&row["effective_date"]).map_err(|e| e.1)?;
            let rev = revision(row, "revision")?;
            let last = if row["last_run_at"].is_null() {
                None
            } else {
                timestamp(row, "last_run_at")?;
                Some(string(row, "last_run_at")?)
            };
            let digest = hash(&serde_json::to_vec(&(row, &actor))?);
            if source.known_row(db, table, old, &digest)? {
                return Ok(false);
            }
            let changed=db.execute("UPDATE company_calendars SET timezone=?2,enabled=?3,weekends_off=?4,effective_date=?5,revision=?6,last_run_at=?7,legacy_history_through=?8 WHERE country_id=?1 AND revision=1 AND legacy_history_through IS NULL AND NOT EXISTS (SELECT 1 FROM company_calendar_audit WHERE country_id=?1) AND NOT EXISTS (SELECT 1 FROM company_calendar_days WHERE country_id=?1) AND NOT EXISTS (SELECT 1 FROM calendar_auto_stops WHERE country_id=?1)",params![country,tz,enabled,weekends,effective.to_string(),rev,last,source.exported_at])?;
            if changed != 1 {
                return Err(
                    "existing or conflicting calendar settings; destination was not overwritten"
                        .into(),
                );
            }
            (
                digest,
                country.to_string(),
                json!({"updated_at":row["updated_at"],"updated_by":actor,"source_last_run_at":last}),
            )
        }
        "company_calendar_days" => {
            let date = crate::company_calendar::date(&row["calendar_date"])
                .map_err(|e| e.1)?
                .to_string();
            unique(seen, "calendar-day-slot", date.clone())?;
            let kind = one_of(row, "day_type", &["holiday", "workday"])?;
            let label = string(row, "label")?;
            if label.chars().count() > 100 || label.chars().any(char::is_control) {
                return Err("invalid calendar day label".into());
            }
            let digest = hash(&serde_json::to_vec(row)?);
            if source.known_row(db, table, old, &digest)? {
                return Ok(false);
            }
            db.execute(
                "INSERT INTO company_calendar_days VALUES(?,?,?,?)",
                params![country, date, kind, label],
            )
            .map_err(|e| conflict(e, "calendar day"))?;
            (digest, date, Value::Null)
        }
        "calendar_auto_stops" => {
            let date = crate::company_calendar::date(&row["inspection_date"])
                .map_err(|e| e.1)?
                .to_string();
            let equip = source.target(db, "equipment", string(row, "equipment_id")?)?;
            unique(seen, "calendar-stop-slot", json!([equip, date]).to_string())?;
            let reason = one_of(row, "reason", &["holiday", "weekend"])?;
            let label = row["holiday_label"]
                .as_str()
                .filter(|v| v.chars().count() <= 100 && !v.chars().any(char::is_control))
                .ok_or("invalid calendar stop label")?;
            let tz = timezone(row)?;
            let rev = revision(row, "calendar_revision")?;
            timestamp(row, "due_at")?;
            let created = instant(row, "created_at")?;
            let (revoked_at, revoked_reason) =
                if row["revoked_at"].is_null() && row["revoked_reason"].is_null() {
                    (None, None)
                } else {
                    if instant(row, "revoked_at")? < created {
                        return Err("calendar stop revocation precedes creation".into());
                    }
                    (
                        Some(string(row, "revoked_at")?),
                        Some(one_of(
                            row,
                            "revoked_reason",
                            &["calendar_changed", "inspection_entered"],
                        )?),
                    )
                };
            let digest = hash(&serde_json::to_vec(&(row, &equip))?);
            if source.known_row(db, table, old, &digest)? {
                return Ok(false);
            }
            let exists: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM equipment WHERE id=? AND country_id=?)",
                params![equip, country],
                |r| r.get(0),
            )?;
            if !exists {
                return Err("calendar stop equipment is not in the destination country".into());
            }
            let (occupied,human):(bool,bool)=db.query_row("SELECT EXISTS(SELECT 1 FROM calendar_auto_stops WHERE country_id=?1 AND equipment_id=?2 AND day=?3),EXISTS(SELECT 1 FROM records WHERE country_id=?1 AND equipment_id=?2 AND day=?3)",params![country,equip,date],|r|Ok((r.get(0)?,r.get(1)?)))?;
            if occupied || (human && revoked_at.is_none()) {
                return Err("calendar stop conflicts with a local mark or human inspection".into());
            }
            db.execute("INSERT INTO calendar_auto_stops(country_id,equipment_id,day,reason,holiday_label,timezone,due_at,created_at,calendar_revision,revoked_at,revoked_reason) VALUES(?,?,?,?,?,?,?,?,?,?,?)",params![country,equip,date,reason,label,tz,string(row,"due_at")?,string(row,"created_at")?,rev,revoked_at,revoked_reason]).map_err(|e|conflict(e,"calendar stop"))?;
            (digest, db.last_insert_rowid().to_string(), Value::Null)
        }
        _ => return Err("unsupported legacy calendar source table".into()),
    };
    source.track_row(db, table, old, &target, &digest)?;
    if !detail.is_null() {
        db.execute("UPDATE legacy_import_rows SET source_detail=? WHERE source_country=? AND source_table=? AND source_key=?",params![detail.to_string(),country,table,old])?;
    }
    Ok(true)
}
