use crate::{
    access::{resource_permissions, Scope},
    internal, Result,
};
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        15..=crate::SCHEMA_VERSION => return Ok(()),
        14 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/015_daily_workflow.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 15)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn authorization(db: &Connection, scope: &Scope, actor: &str, dept: &str) -> Result<[bool; 4]> {
    resource_permissions(db, scope, actor, dept, "daily", false)
}

pub fn today(db: &Connection) -> Result<String> {
    db.query_row("SELECT date('now','+8 hours')", [], |r| r.get(0))
        .map_err(internal)
}

pub fn valid_day(db: &Connection, day: &str) -> Result<bool> {
    if day.len() != 10
        || !day.as_bytes().iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return Ok(false);
    }
    db.query_row(
        "SELECT coalesce(date(?1,'+0 days')=?1 AND ?1>='2000-01-01',0)",
        [day],
        |r| r.get(0),
    )
    .map_err(internal)
}

pub fn snapshot(db: &Connection, id: &str) -> Result<(String, bool)> {
    let mut statement=db.prepare("SELECT item,value,note,photo,mime FROM record_answers WHERE record_id=? ORDER BY position").map_err(internal)?;
    let mut rows = statement.query([id]).map_err(internal)?;
    let mut buffer = Vec::new();
    let mut qualifies = true;
    while let Some(row) = rows.next().map_err(internal)? {
        let answer: Vec<Option<String>> = (0..5)
            .map(|i| row.get(i))
            .collect::<rusqlite::Result<_>>()
            .map_err(internal)?;
        qualifies &= answer[1].as_deref() == Some("normal");
        buffer.push(answer);
    }
    Ok((
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&buffer).map_err(internal)?)
        ),
        qualifies && !buffer.is_empty(),
    ))
}

pub fn audit(
    db: &Connection,
    record: &str,
    actor: &str,
    operation: &str,
    details: Value,
) -> Result<()> {
    db.execute(
        "INSERT INTO daily_audit(record_id,actor,operation,details) VALUES(?,?,?,?)",
        params![record, actor, operation, details.to_string()],
    )
    .map_err(internal)?;
    Ok(())
}

pub fn workspace(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    departments: &Value,
) -> Result<Value> {
    let mut result = serde_json::Map::new();
    for row in departments.as_array().into_iter().flatten() {
        let Some(dept) = row["id"].as_str() else {
            continue;
        };
        let [view, create, edit, approve] = authorization(db, scope, actor, dept)?;
        if view {
            result.insert(
                dept.into(),
                json!({"view":view,"create":create,"edit":edit,"approve":approve,"backfill":scope.role!="operator"&&(create||edit)}),
            );
        }
    }
    Ok(Value::Object(result))
}
