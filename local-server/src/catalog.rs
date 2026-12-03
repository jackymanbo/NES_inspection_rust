use crate::{internal, text, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::{json, Value};

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    let version: i64 = tx
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(internal)?;
    match version {
        1..=crate::SCHEMA_VERSION => return Ok(()),
        0 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/001_catalog.sql"))
        .map_err(internal)?;
    let raw: String = tx
        .query_row("SELECT workspace FROM config WHERE id=1", [], |r| r.get(0))
        .map_err(internal)?;
    let data: Value = serde_json::from_str(&raw).map_err(internal)?;
    let rows = |key: &str| data[key].as_array().ok_or((500, "invalid_legacy_catalog"));
    for row in rows("departments")? {
        tx.execute(
            "INSERT INTO departments VALUES(?1,'TW',?2)",
            params![text(row, "id")?, row.to_string()],
        )
        .map_err(internal)?;
    }
    for row in rows("groups")? {
        tx.execute(
            "INSERT INTO equipment_groups VALUES(?1,'TW',?2,?3)",
            params![
                text(row, "id")?,
                text(row, "department_id")?,
                row.to_string()
            ],
        )
        .map_err(internal)?;
    }
    for row in rows("equipment")? {
        tx.execute(
            "INSERT INTO equipment VALUES(?1,'TW',?2,?3,?4)",
            params![
                text(row, "id")?,
                text(row, "department_id")?,
                text(row, "equipment_code")?,
                row.to_string()
            ],
        )
        .map_err(internal)?;
    }
    for row in rows("forms")? {
        let id = text(row, "id")?;
        tx.execute(
            "INSERT INTO forms VALUES(?1,'TW',?2)",
            params![id, text(row, "kind")?],
        )
        .map_err(internal)?;
        tx.execute(
            "INSERT INTO form_versions VALUES(?1,?2,?3,1)",
            params![id, text(row, "updated_at")?, row.to_string()],
        )
        .map_err(internal)?;
    }
    for row in rows("assignments")? {
        tx.execute(
            "INSERT INTO assignments VALUES(?1,?2,'TW',?3)",
            params![
                text(row, "equipment_id")?,
                text(row, "form_id")?,
                text(row, "kind")?
            ],
        )
        .map_err(internal)?;
    }
    tx.execute("DROP TABLE config", []).map_err(internal)?;
    tx.pragma_update(None, "user_version", 1)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub fn workspace(db: &Connection, country: &str, department: Option<&str>) -> Result<Value> {
    fn load(
        db: &Connection,
        country: &str,
        department: Option<&str>,
        sql: &str,
    ) -> Result<Vec<Value>> {
        let mut stmt = db.prepare(sql).map_err(internal)?;
        let rows = stmt
            .query_map(params![country, department], |r| r.get::<_, String>(0))
            .map_err(internal)?;
        rows.map(|r| serde_json::from_str(&r.map_err(internal)?).map_err(internal))
            .collect()
    }
    Ok(json!({
        "departments":load(db,country,department,"SELECT body FROM departments WHERE country_id=?1 AND (?2 IS NULL OR id=?2) ORDER BY id")?,
        "groups":load(db,country,department,"SELECT body FROM equipment_groups WHERE country_id=?1 AND (?2 IS NULL OR department_id=?2) ORDER BY id")?,
        "equipment":load(db,country,department,"SELECT body FROM equipment WHERE country_id=?1 AND (?2 IS NULL OR department_id=?2) ORDER BY id")?,
        "forms":load(db,country,department,"SELECT v.body FROM forms f JOIN form_versions v ON v.form_id=f.id AND v.is_current=1 WHERE f.country_id=?1 AND (?2 IS NULL OR EXISTS(SELECT 1 FROM assignments a JOIN equipment e ON e.id=a.equipment_id WHERE a.form_id=f.id AND e.department_id=?2)) ORDER BY f.id")?,
        "assignments":load(db,country,department,"SELECT json_object('equipment_id',equipment_id,'form_id',form_id,'kind',kind) FROM assignments WHERE country_id=?1 AND (?2 IS NULL OR equipment_id IN(SELECT id FROM equipment WHERE department_id=?2)) ORDER BY equipment_id,form_id")?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_legacy_fixture_and_preserves_record_and_photo_reference() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT INTO config VALUES(1,?)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
        db.execute_batch("INSERT INTO accounts VALUES ('operator','operator','test-hash'); INSERT INTO records(id,day,shift,created,actor,inspector_name,result,note,photo,mime) VALUES('record','2026-01-01','day','2026-01-01T01:00:00Z','operator','Test','normal','note','keep-image','image/png');").map_err(internal)?;
        migrate(&mut db)?;
        migrate(&mut db)?;
        let expected: Value =
            serde_json::from_str(include_str!("fixture.json")).map_err(internal)?;
        assert_eq!(workspace(&db, "TW", None)?, expected);
        assert_eq!(workspace(&db, "MX", None)?["equipment"], json!([]));
        crate::daily::migrate(&mut db)?;
        crate::daily::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        crate::access::migrate(&mut db)?;
        assert_eq!(crate::access::countries(&db, "operator")?, vec!["TW"]);
        assert_eq!(
            crate::access::Scope::resolve(&db, "operator", "TW")?
                .department
                .as_deref(),
            Some("dept")
        );
        migrate(&mut db)?;
        let (photo, version, stored_name, status): (String, String, String, String) = db.query_row(
            "SELECT a.photo,r.form_version,json_extract(a.item,'$.name.zh'),r.status FROM records r JOIN record_answers a ON a.record_id=r.id WHERE r.id='record'", [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)),
        ).map_err(internal)?;
        assert_eq!(version, "v1");
        assert_eq!(stored_name, expected["forms"][0]["items"][0]["name"]["zh"]);
        assert_eq!(status, "pending");
        assert_eq!(photo, "keep-image");
        assert!(db
            .execute("UPDATE assignments SET country_id='MX'", [])
            .is_err());
        db.execute("INSERT INTO forms VALUES('another-daily','TW','daily')", [])
            .map_err(internal)?;
        assert!(db
            .execute(
                "INSERT INTO assignments VALUES('eq','another-daily','TW','daily')",
                []
            )
            .is_err());
        Ok(())
    }

    #[test]
    fn malformed_legacy_fixture_rolls_back_catalog_upgrade() -> Result<()> {
        let mut db = Connection::open_in_memory().map_err(internal)?;
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute("INSERT INTO config VALUES(1,'{}')", [])
            .map_err(internal)?;
        assert!(migrate(&mut db).is_err());
        let version: i64 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(internal)?;
        assert_eq!(version, 0);
        let count: i64 = db
            .query_row("SELECT count(*) FROM config", [], |r| r.get(0))
            .map_err(internal)?;
        assert_eq!(count, 1);
        assert!(db.prepare("SELECT id FROM departments").is_err());
        Ok(())
    }
}
