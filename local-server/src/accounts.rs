use crate::{access::Scope, internal, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const FORBIDDEN: (u16, &str) = (403, "forbidden");
const INVALID: (u16, &str) = (400, "invalid_account");
const BAD_PASSWORD: (u16, &str) = (400, "invalid_password");
const CHANGED: (u16, &str) = (409, "record_changed");

pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)?;
    match tx
        .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
        .map_err(internal)?
    {
        19..=crate::SCHEMA_VERSION => return Ok(()),
        18 => (),
        _ => return Err((500, "unsupported_schema_version")),
    }
    tx.execute_batch(include_str!("migrations/019_accounts.sql"))
        .map_err(internal)?;
    tx.pragma_update(None, "user_version", 19)
        .map_err(internal)?;
    tx.commit().map_err(internal)
}

pub(crate) const LEGACY_NO_PASSWORD: &str = "!legacy-reset-required";
pub(crate) fn valid_account_code(code: &str) -> bool {
    (3..=40).contains(&code.len())
        && code
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

pub fn verify(password: &str, hash: &str) -> bool {
    !password.is_empty()
        && password.len() <= 72
        && !password.contains('\0')
        && bcrypt::verify(password, hash).unwrap_or(false)
}

fn password_hash(p: &Value) -> Result<String> {
    let password = p
        .as_str()
        .filter(|p| p.chars().count() >= 15 && p.len() <= 72 && !p.contains('\0'))
        .ok_or(BAD_PASSWORD)?;
    let hash = bcrypt::hash(password, 12).map_err(internal)?;
    if !verify(password, &hash) {
        return Err((500, "password_verification_failed"));
    }
    Ok(hash)
}

#[derive(Debug, PartialEq, Eq, Clone)]
struct Grant {
    department: Option<String>,
    role: String,
}

fn grants(db: &Connection, target: &str) -> Result<BTreeMap<String, Grant>> {
    let mut q = db
        .prepare("SELECT country_id,department_id,role FROM country_grants WHERE account_code=?")
        .map_err(internal)?;
    let rows = q
        .query_map([target], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Grant {
                    department: r.get(1)?,
                    role: r.get(2)?,
                },
            ))
        })
        .map_err(internal)?;
    rows.collect::<rusqlite::Result<_>>().map_err(internal)
}
fn grant_values(g: &BTreeMap<String, Grant>) -> Vec<Value> {
    g.iter()
        .map(|(c, g)| json!({"country_code":c,"department_id":g.department,"role":g.role}))
        .collect()
}
fn put_grant(db: &Connection, target: &str, country: &str, g: &Grant) -> Result<()> {
    db.execute("INSERT INTO country_grants VALUES(?,?,?,?) ON CONFLICT(account_code,country_id) DO UPDATE SET department_id=excluded.department_id,role=excluded.role",params![target,country,g.department,g.role]).map_err(internal)?;
    Ok(())
}
fn admin_countries(db: &Connection, actor: &str) -> Result<BTreeSet<String>> {
    Ok(grants(db, actor)?
        .into_iter()
        .filter(|(_, g)| g.role == "admin" && g.department.is_none())
        .map(|(c, _)| c)
        .collect())
}
fn assert_admins_remain(db: &Connection, prior: &BTreeSet<String>) -> Result<()> {
    for c in prior {
        let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM country_grants g JOIN accounts a ON a.code=g.account_code WHERE g.country_id=? AND g.role='admin' AND g.department_id IS NULL AND a.is_active=1 AND a.must_change_password=0)",[c],|r|r.get(0)).map_err(internal)?;
        if !exists {
            return Err((409, "last_administrator"));
        }
    }
    Ok(())
}

fn active_department(db: &Connection, country: &str, id: &str) -> Result<bool> {
    db.query_row("SELECT EXISTS(SELECT 1 FROM departments WHERE id=? AND country_id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1)",params![id,country],|r|r.get(0)).map_err(internal)
}
fn parse_grant(
    db: &Connection,
    country: &str,
    role: &Value,
    dep: &Value,
    allow_admin: bool,
) -> Result<Grant> {
    let role = role
        .as_str()
        .filter(|r| matches!(*r, "operator" | "supervisor") || (allow_admin && *r == "admin"))
        .ok_or(INVALID)?;
    let department = match dep {
        Value::Null if role == "admin" && allow_admin => None,
        Value::String(s) if s.is_empty() && role == "admin" && allow_admin => None,
        Value::String(s) if active_department(db, country, s)? => Some(s.clone()),
        _ => return Err((400, "invalid_department")),
    };
    Ok(Grant {
        department,
        role: role.into(),
    })
}
fn department_rows(db: &Connection, countries: &BTreeSet<String>) -> Result<Vec<Value>> {
    let mut q=db.prepare("SELECT id,country_id,body FROM departments WHERE coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1 ORDER BY country_id,json_extract(body,'$.name_zh'),id").map_err(internal)?;
    let r = q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(internal)?;
    let mut values = Vec::new();
    for row in r {
        let (id, c, raw) = row.map_err(internal)?;
        if countries.contains(&c) {
            let mut d: Value = serde_json::from_str(&raw).map_err(internal)?;
            d["id"] = json!(id);
            d["country_code"] = json!(c);
            values.push(d);
        }
    }
    Ok(values)
}
fn account(db: &Connection, home: &str, id: &str) -> Result<Value> {
    db.query_row("SELECT a.full_name,a.is_active,a.must_change_password,a.auth_version,g.role,g.department_id,coalesce(json_extract(d.body,'$.name_zh'),'') FROM accounts a JOIN country_grants g ON g.account_code=a.code AND g.country_id=a.home_country LEFT JOIN departments d ON d.id=g.department_id AND d.country_id=a.home_country WHERE a.code=? AND a.home_country=?",params![id,home],|r|Ok(json!({"id":id,"account_code":id,"home_country":home,"full_name":r.get::<_,String>(0)?,"is_active":r.get::<_,bool>(1)?,"must_change_password":r.get::<_,bool>(2)?,"revision":r.get::<_,i64>(3)?,"role":r.get::<_,String>(4)?,"department_id":r.get::<_,Option<String>>(5)?,"departments":{"name_zh":r.get::<_,String>(6)?}}))).optional().map_err(internal)?.ok_or((404,"invalid_account"))
}
fn audit(
    db: &Connection,
    country: &str,
    actor: &str,
    target: &str,
    op: &str,
    detail: Value,
) -> Result<()> {
    db.execute(
        "INSERT INTO account_audit(actor,target,country_id,operation,detail) VALUES(?,?,?,?,?)",
        params![actor, target, country, op, detail.to_string()],
    )
    .map_err(internal)?;
    Ok(())
}
fn name(v: &Value) -> Result<&str> {
    v.as_str()
        .map(str::trim)
        .filter(|s| s.chars().count() <= 100 && !s.chars().any(char::is_control))
        .ok_or(INVALID)
}

pub fn action(db: &Connection, scope: &Scope, actor: &str, cmd: &str, b: &Value) -> Result<Value> {
    if scope.role != "admin" || scope.department.is_some() {
        return Err(FORBIDDEN);
    }
    let c = &scope.country;
    if cmd == "admin_accounts" {
        let mut q = db
            .prepare("SELECT code FROM accounts WHERE home_country=? ORDER BY code")
            .map_err(internal)?;
        let ids = q
            .query_map([c], |r| r.get::<_, String>(0))
            .map_err(internal)?;
        let list = ids
            .map(|id| account(db, c, &id.map_err(internal)?))
            .collect::<Result<Vec<_>>>()?;
        return Ok(
            json!({"accounts":list,"departments":department_rows(db,&BTreeSet::from([c.clone()]))?}),
        );
    }
    let manageable = admin_countries(db, actor)?;
    if cmd == "admin_account_country_access_get" {
        let id = b["id"].as_str().ok_or(INVALID)?;
        let a = account(db, c, id)?;
        if a["role"] == "admin" {
            return Err(FORBIDDEN);
        }
        return Ok(
            json!({"account":a,"departments":department_rows(db,&manageable)?,"grants":grant_values(&grants(db,id)?),"manageable_countries":manageable}),
        );
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let result = if cmd == "admin_account_create" {
        let id = b["account_code"]
            .as_str()
            .map(str::trim)
            .filter(|v| valid_account_code(v))
            .ok_or(INVALID)?;
        let g = parse_grant(&tx, c, &b["role"], &b["department_id"], true)?;
        let display = name(&b["full_name"])?;
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM accounts WHERE code=? COLLATE NOCASE)",
                [id],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if exists {
            return Err((409, "duplicate_account"));
        }
        let hash = password_hash(&b["password"])?;
        tx.execute("INSERT INTO accounts(code,role,hash,home_country,full_name,must_change_password) VALUES(?,?,?,?,?,1)",params![id,g.role,hash,c,display]).map_err(internal)?;
        put_grant(&tx, id, c, &g)?;
        let created = account(&tx, c, id)?;
        audit(&tx, c, actor, id, "create", created.clone())?;
        json!({"account":created})
    } else {
        let id = b["id"].as_str().ok_or(INVALID)?;
        let old = account(&tx, c, id)?;
        if b["revision"].as_i64() != old["revision"].as_i64() {
            return Err(CHANGED);
        }
        let existing = grants(&tx, id)?;
        let home = existing.get(c).ok_or(INVALID)?;
        if existing
            .iter()
            .any(|(country, g)| g.role == "admin" && !manageable.contains(country))
        {
            return Err(FORBIDDEN);
        }
        let privileged = BTreeSet::from_iter(
            existing
                .iter()
                .filter(|(_, g)| g.role == "admin" && g.department.is_none())
                .map(|(c, _)| c.clone()),
        );
        if cmd == "admin_account_country_access_set" {
            if home.role == "admin" {
                return Err(FORBIDDEN);
            }
            let bad = (400, "invalid_country_access");
            let mut next = existing.clone();
            next.retain(|k, _| !manageable.contains(k) || k == c);
            let mut seen = BTreeSet::new();
            for row in b["grants"]
                .as_array()
                .filter(|a| (1..=3).contains(&a.len()))
                .ok_or(bad)?
            {
                let country = row["country_code"]
                    .as_str()
                    .filter(|s| matches!(*s, "TW" | "VM" | "MX"))
                    .ok_or(bad)?;
                if !seen.insert(country) {
                    return Err(bad);
                }
                let requested = Grant {
                    department: row["department_id"].as_str().map(str::to_owned),
                    role: row["role"].as_str().ok_or(bad)?.into(),
                };
                if country == c {
                    if &requested != home {
                        return Err((400, "home_country_required"));
                    }
                    continue;
                }
                if !manageable.contains(country) {
                    if existing.get(country) != Some(&requested) {
                        return Err(FORBIDDEN);
                    }
                    continue;
                }
                next.insert(
                    country.into(),
                    parse_grant(&tx, country, &row["role"], &row["department_id"], false)?,
                );
            }
            if !seen.contains(c.as_str()) {
                return Err((400, "home_country_required"));
            }
            if next != existing {
                for country in existing.keys().filter(|c| !next.contains_key(*c)) {
                    tx.execute(
                        "DELETE FROM resource_grants WHERE account_code=? AND country_id=?",
                        params![id, country],
                    )
                    .map_err(internal)?;
                    tx.execute(
                        "DELETE FROM country_grants WHERE account_code=? AND country_id=?",
                        params![id, country],
                    )
                    .map_err(internal)?;
                }
                for (country, g) in &next {
                    if existing.get(country) != Some(g) {
                        tx.execute(
                            "DELETE FROM resource_grants WHERE account_code=? AND country_id=?",
                            params![id, country],
                        )
                        .map_err(internal)?;
                        put_grant(&tx, id, country, g)?;
                    }
                }
                tx.execute(
                    "UPDATE accounts SET auth_version=auth_version+1 WHERE code=?",
                    [id],
                )
                .map_err(internal)?;
                audit(
                    &tx,
                    c,
                    actor,
                    id,
                    "country_access",
                    json!({"before":grant_values(&existing),"after":grant_values(&next)}),
                )?;
            }
            json!({"success":true,"grants":grant_values(&next)})
        } else {
            let desired = if b.get("role").is_some() || b.get("department_id").is_some() {
                parse_grant(
                    &tx,
                    c,
                    b.get("role").unwrap_or(&old["role"]),
                    b.get("department_id").unwrap_or(&old["department_id"]),
                    true,
                )?
            } else {
                home.clone()
            };
            let enabled = if cmd == "admin_account_delete" {
                false
            } else {
                b.get("is_active")
                    .map(|v| v.as_bool().ok_or(INVALID))
                    .transpose()?
                    .unwrap_or(old["is_active"] == true)
            };
            let display = b
                .get("full_name")
                .map(name)
                .transpose()?
                .unwrap_or(old["full_name"].as_str().ok_or(INVALID)?);
            let hash = match b.get("password") {
                None => None,
                Some(Value::String(s)) if s.is_empty() => None,
                Some(p) => Some(password_hash(p)?),
            };
            if enabled
                && hash.is_none()
                && tx
                    .query_row(
                        "SELECT hash=?2 FROM accounts WHERE code=?1",
                        params![id, LEGACY_NO_PASSWORD],
                        |r| r.get::<_, bool>(0),
                    )
                    .map_err(internal)?
            {
                return Err(BAD_PASSWORD);
            }
            if actor == id && (!enabled || &desired != home || hash.is_some()) {
                return Err((409, "cannot_change_own_authority"));
            }
            if &desired != home {
                tx.execute(
                    "DELETE FROM resource_grants WHERE account_code=? AND country_id=?",
                    params![id, c],
                )
                .map_err(internal)?;
                put_grant(&tx, id, c, &desired)?;
            }
            let revoked =
                enabled != (old["is_active"] == true) || &desired != home || hash.is_some();
            tx.execute("UPDATE accounts SET full_name=?,role=?,is_active=?,hash=COALESCE(?,hash),must_change_password=CASE WHEN ? THEN 1 ELSE must_change_password END,auth_version=auth_version+1 WHERE code=?",params![display,desired.role,enabled,hash,hash.is_some(),id]).map_err(internal)?;
            if revoked {
                assert_admins_remain(&tx, &privileged)?;
            }
            let saved = account(&tx, c, id)?;
            audit(
                &tx,
                c,
                actor,
                id,
                if hash.is_some() {
                    "password_reset"
                } else if cmd == "admin_account_delete" {
                    "disable"
                } else {
                    "update"
                },
                json!({"before":old,"after":saved}),
            )?;
            json!({"account":saved,"password_updated":hash.is_some(),"sessions_revoked":true})
        }
    };
    tx.commit().map_err(internal)?;
    Ok(result)
}

pub fn change_password(db: &Connection, actor: &str, body: &Value) -> Result<Value> {
    let current = body["current_password"].as_str().ok_or(BAD_PASSWORD)?;
    let next = body["new_password"].as_str().ok_or(BAD_PASSWORD)?;
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate).map_err(internal)?;
    let (hash, home): (String, String) = tx
        .query_row(
            "SELECT hash,home_country FROM accounts WHERE code=? AND is_active=1",
            [actor],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(internal)?;
    if next == current || !verify(current, &hash) {
        return Err(BAD_PASSWORD);
    }
    let saved = password_hash(&body["new_password"])?;
    tx.execute("UPDATE accounts SET hash=?,must_change_password=0,auth_version=auth_version+1 WHERE code=?",params![saved,actor]).map_err(internal)?;
    audit(
        &tx,
        &home,
        actor,
        actor,
        "password_change",
        json!({"sessions_revoked":true}),
    )?;
    tx.commit().map_err(internal)?;
    Ok(json!({"password_updated":true,"sessions_revoked":true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_overlong_or_nul_password_without_bcrypt_prefix_reuse() {
        let password = "k".repeat(72);
        let hash = bcrypt::hash(&password, 4).unwrap();
        assert!(verify(&password, &hash));
        assert!(!verify(&(password + "suffix"), &hash));
        assert!(!verify("some password\0hidden", &hash));
        assert_eq!(password_hash(&json!("short")), Err(BAD_PASSWORD));
        assert_eq!(password_hash(&json!("🧪".repeat(19))), Err(BAD_PASSWORD));
    }
}
