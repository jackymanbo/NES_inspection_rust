use crate::{access::Scope, internal, manufacturing::audit, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::{collections::HashSet, sync::OnceLock};

const INVALID: (u16, &str) = (400, "invalid_navigation");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        18..=crate::SCHEMA_VERSION => return Ok(()),
        17 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/018_navigation.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 18)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn defaults() -> &'static Value {
    static DEFAULTS: OnceLock<Value> = OnceLock::new();
    DEFAULTS.get_or_init(|| {
        serde_json::from_str(include_str!("navigation_defaults.json"))
            .expect("embedded navigation defaults")
    })
}

pub fn read(db: &Connection, country: &str) -> Result<Value> {
    let row = db
        .query_row(
            "SELECT config,revision,updated_at FROM navigation_settings WHERE country_id=?",
            [country],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(internal)?;
    let Some((raw, revision, updated_at)) = row else {
        return Ok(Value::Null);
    };
    let mut config: Value = serde_json::from_str(&raw).map_err(internal)?;
    let items = config["items"].as_array_mut().ok_or(INVALID)?;
    for item in defaults()["items"].as_array().ok_or(INVALID)? {
        if !items.iter().any(|i| i["key"] == item["key"]) {
            items.push(item.clone());
        }
    }
    Ok(json!({"config":config,"revision":revision,"updated_at":updated_at}))
}

fn valid_label(v: &Value) -> bool {
    v.as_object().is_some_and(|o| {
        o.iter().all(|(k, v)| {
            matches!(k.as_str(), "zh" | "en" | "es" | "vi")
                && v.as_str().is_some_and(|s| {
                    s.chars().count() <= 120
                        && !s.chars().any(|c| c.is_control() || matches!(c, '<' | '>'))
                })
        })
    })
}

pub(crate) fn validate(c: &Value) -> Result<()> {
    let obj = c.as_object().filter(|c| c.len() == 2).ok_or(INVALID)?;
    let sections = obj
        .get("sections")
        .and_then(Value::as_array)
        .filter(|s| (3..=8).contains(&s.len()))
        .ok_or(INVALID)?;
    let defaults = defaults()["items"].as_array().ok_or(INVALID)?;
    let items = obj
        .get("items")
        .and_then(Value::as_array)
        .filter(|i| i.len() == defaults.len())
        .ok_or(INVALID)?;
    let mut ids = HashSet::new();
    for s in sections {
        let id = s["id"].as_str().ok_or(INVALID)?;
        let valid = matches!(id, "field" | "supervisor" | "backoffice")
            || id.strip_prefix("custom_").is_some_and(|suffix| {
                (1..=30).contains(&suffix.len())
                    && suffix
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            });
        if !valid
            || !ids.insert(id)
            || !valid_label(&s["label"])
            || s.as_object().is_none_or(|o| o.len() != 2)
        {
            return Err(INVALID);
        }
    }
    if !["field", "supervisor", "backoffice"]
        .iter()
        .all(|s| ids.contains(s))
    {
        return Err(INVALID);
    }
    let mut keys = HashSet::new();
    for i in items {
        let key = i["key"].as_str().ok_or(INVALID)?;
        let target = i["section"].as_str().ok_or(INVALID)?;
        let visible = i["visible"].as_bool().ok_or(INVALID)?;
        if !keys.insert(key)
            || !defaults.iter().any(|d| d["key"] == key)
            || !ids.contains(target)
            || !valid_label(&i["label"])
            || matches!(key, "navigation" | "board") && !visible
            || i.as_object().is_none_or(|o| o.len() != 4)
        {
            return Err(INVALID);
        }
    }
    Ok(())
}

pub fn save(db: &Connection, scope: &Scope, actor: &str, b: &Value) -> Result<Value> {
    if scope.role != "admin" || scope.department.is_some() {
        return Err((403, "forbidden"));
    }
    let expected = b["revision"].as_i64().filter(|n| *n >= 0).ok_or(INVALID)?;
    let new = b.get("config").ok_or(INVALID)?;
    validate(new)?;
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let before = read(&tx, &scope.country)?;
    if before["revision"].as_i64().unwrap_or(0) != expected {
        return Err((409, "record_changed"));
    }
    let revision = expected.checked_add(1).ok_or(INVALID)?;
    tx.execute("INSERT INTO navigation_settings(country_id,config,revision,updated_by) VALUES(?,?,?,?) ON CONFLICT(country_id) DO UPDATE SET config=excluded.config,revision=excluded.revision,updated_by=excluded.updated_by,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')",params![scope.country,new.to_string(),revision,actor]).map_err(internal)?;
    let after = read(&tx, &scope.country)?;
    audit(
        &tx,
        &scope.country,
        actor,
        "navigation_save",
        &scope.country,
        &before,
        &after,
    )?;
    tx.commit().map_err(internal)?;
    Ok(json!({"navigationSettings":after}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_missing_duplicate_and_unsafe_entries() {
        let original = defaults();
        assert_eq!(validate(original), Ok(()));
        let mut c = original.clone();
        c["items"][1] = c["items"][0].clone();
        assert_eq!(validate(&c), Err(INVALID));
        let mut c = original.clone();
        c["items"][0]["visible"] = json!(false);
        assert_eq!(validate(&c), Err(INVALID));
        let mut c = original.clone();
        c["items"][0]["label"] = json!({"zh":"<unsafe>"});
        assert_eq!(validate(&c), Err(INVALID));
        let mut c = original.clone();
        c["items"][0]["section"] = json!("missing");
        assert_eq!(validate(&c), Err(INVALID));
    }
}
