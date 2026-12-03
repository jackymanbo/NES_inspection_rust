use crate::{internal, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        4..=crate::SCHEMA_VERSION => return Ok(()),
        3 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/004_country_grants.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 4)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub struct Scope {
    pub country: String,
    pub department: Option<String>,
    pub role: String,
}
impl Scope {
    pub fn resolve(db: &Connection, actor: &str, country: &str) -> Result<Self> {
        if !matches!(country, "TW" | "VM" | "MX") {
            return Err((400, "country_required"));
        }
        let (department,role)=db.query_row("SELECT g.department_id,g.role FROM country_grants g LEFT JOIN departments d ON d.id=g.department_id AND d.country_id=g.country_id WHERE g.account_code=? AND g.country_id=? AND (g.department_id IS NULL OR (d.id IS NOT NULL AND coalesce(json_extract(d.body,'$.is_active'),1)=1 AND coalesce(json_extract(d.body,'$.in_equipment_directory'),1)=1))",params![actor,country],|r|Ok((r.get::<_,Option<String>>(0)?,r.get::<_,String>(1)?))).optional().map_err(internal)?.ok_or((403,"forbidden"))?;
        Ok(Self {
            country: country.into(),
            department,
            role,
        })
    }
}

pub fn countries(db: &Connection, actor: &str) -> Result<Vec<&'static str>> {
    ["TW", "VM", "MX"]
        .into_iter()
        .filter_map(|code| match Scope::resolve(db, actor, code) {
            Ok(_) => Some(Ok(code)),
            Err((403, _)) => None,
            Err(e) => Some(Err(e)),
        })
        .collect()
}

pub fn profile(db: &Connection, actor: &str, scope: &Scope) -> Result<Value> {
    let allowed = countries(db, actor)?;
    let mut manufacturing_countries = Vec::new();
    if scope.role == "admin" {
        for country in &allowed {
            let grant = Scope::resolve(db, actor, country)?;
            if grant.role == "admin" && grant.department.is_none() {
                manufacturing_countries.push(*country);
            }
        }
    }
    Ok(
        json!({"manufacturing_countries":manufacturing_countries,"account_code":actor,"account_id":actor,"role":scope.role,"department_id":scope.department,"country_code":scope.country,"allowed_countries":allowed}),
    )
}

pub fn resource_permissions(
    db: &Connection,
    scope: &Scope,
    actor: &str,
    dept: &str,
    resource: &str,
    settings: bool,
) -> Result<[bool; 4]> {
    let active=db.query_row("SELECT coalesce(json_extract(body,'$.is_active'),1) FROM departments WHERE id=? AND country_id=?",params![dept,scope.country],|r|r.get::<_,bool>(0)).optional().map_err(internal)?.unwrap_or(false);
    if !active || settings && scope.role == "operator" {
        return Ok([false; 4]);
    }
    if scope.role == "admin" {
        return Ok([true; 4]);
    }
    if let Some([view, create, edit, approve, _]) =
        crate::access_groups::effective(db, scope, actor, dept, resource)?
    {
        return Ok([view, create, edit, approve && !settings]);
    }
    let own = scope.department.as_deref() == Some(dept);
    let grant=db.query_row("SELECT can_view,can_create,can_edit,can_approve FROM resource_grants WHERE account_code=? AND country_id=? AND department_id=? AND resource=?",params![actor,scope.country,dept,resource],|r|Ok([r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?])).optional().map_err(internal)?;
    let mut rights = grant.unwrap_or([own, own, own, false]);
    rights[3] &= scope.role == "supervisor" && !settings;
    Ok(rights)
}
