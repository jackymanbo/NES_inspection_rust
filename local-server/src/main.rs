mod access;
mod access_groups;
mod accounts;
mod admin_export;
mod backup;
mod cadre;
mod catalog;
mod catalog_management;
mod company_calendar;
mod crane;
mod crane_reference;
mod daily;
mod daily_workflow;
mod environment;
mod equipment_transfer;
mod fire;
mod form_reference;
mod legacy_history;
mod legacy_import;
mod legacy_preflight;
mod maintenance;
mod manufacturing;
mod navigation;
mod photo_export;
mod receipt;
mod reference_file;
mod scale;
mod scrap;

use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};
use uuid::Uuid;
const SCHEMA_VERSION: i64 = 33;
type Sessions = HashMap<String, (String, Instant, i64)>;
type Failure = (u16, &'static str);
type Result<T> = std::result::Result<T, Failure>;
fn internal<E: std::fmt::Display>(e: E) -> Failure {
    eprintln!("local storage: {e}");
    (500, "storage_error")
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or((400, "invalid_input"))
}
fn data_dir() -> std::io::Result<PathBuf> {
    if let Some(path) = env::var_os("NES_TEST_DATA") {
        return Ok(PathBuf::from(path));
    }
    let executable = env::current_exe()?;
    let parent = executable
        .parent()
        .ok_or_else(|| std::io::Error::other("executable directory unavailable"))?;
    Ok(parent.join("local-test-data"))
}
fn init(db: &mut Connection) -> Result<()> {
    db.execute_batch("PRAGMA foreign_keys=ON")
        .map_err(internal)?;
    let version: i64 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(internal)?;
    if version == 0 {
        db.execute_batch(include_str!("schema.sql"))
            .map_err(internal)?;
        db.execute(
            "INSERT OR IGNORE INTO config VALUES(1,?1)",
            [include_str!("fixture.json")],
        )
        .map_err(internal)?;
    }
    catalog::migrate(db)?;
    daily::migrate(db)?;
    access::migrate(db)?;
    scale::migrate(db)?;
    cadre::migrate(db)?;
    fire::migrate(db)?;
    crane::migrate(db)?;
    crane_reference::migrate(db)?;
    environment::migrate(db)?;
    scrap::migrate(db)?;
    maintenance::migrate(db)?;
    catalog_management::migrate(db)?;
    form_reference::migrate(db)?;
    daily_workflow::migrate(db)?;
    company_calendar::migrate(db)?;
    manufacturing::migrate(db)?;
    navigation::migrate(db)?;
    accounts::migrate(db)?;
    access_groups::migrate(db)?;
    legacy_import::migrate(db)?;
    let tx = db.transaction().map_err(internal)?;
    for (code, role, key) in [
        ("operator", "operator", "NES_OPERATOR_PASSWORD"),
        ("supervisor", "supervisor", "NES_SUPERVISOR_PASSWORD"),
        ("admin", "admin", "NES_ADMIN_PASSWORD"),
    ] {
        if role == "admin" && env::var_os(key).is_none() {
            continue;
        }
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM accounts WHERE code=?)",
                [code],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if !exists {
            let pwd = env::var(key).map_err(|_| (400, "set both seed passwords"))?;
            if pwd.chars().count() < 4 || pwd.len() > 72 || pwd.contains('\0') {
                return Err((400, "seed passwords need at least 4 characters, no NUL, and at most 72 UTF-8 bytes"));
            }
            let hash = bcrypt::hash(pwd, 12).map_err(internal)?;
            tx.execute(
                "INSERT INTO accounts(code,role,hash) VALUES(?,?,?)",
                params![code, role, hash],
            )
            .map_err(internal)?;
            if role == "operator" {
                tx.execute(
                    "INSERT INTO country_grants VALUES(?,'TW','dept','operator')",
                    [code],
                )
                .map_err(internal)?;
            } else {
                tx.execute(
                    "INSERT INTO country_grants SELECT ?,id,NULL,? FROM countries",
                    params![code, role],
                )
                .map_err(internal)?;
            }
            if role == "supervisor" {
                tx.execute("INSERT INTO resource_grants(account_code,country_id,department_id,resource,can_view,can_create,can_edit,can_approve) SELECT 'supervisor','TW','dept',r.resource,1,1,1,r.approve FROM (SELECT 'daily' resource,1 approve UNION ALL SELECT 'cadre',1 UNION ALL SELECT 'cadre_settings',0 UNION ALL SELECT 'environment',1) r WHERE EXISTS(SELECT 1 FROM country_grants WHERE account_code='supervisor' AND country_id='TW' AND role='supervisor') AND EXISTS(SELECT 1 FROM departments WHERE id='dept' AND country_id='TW') ON CONFLICT DO NOTHING",[]).map_err(internal)?;
            }
        }
    }
    tx.commit().map_err(internal)
}
fn image_signature(mime: &str, bytes: &[u8]) -> bool {
    match mime {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(&[255, 216, 255]),
        "image/webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        _ => false,
    }
}
fn photo(s: &str) -> Result<Option<(&str, Vec<u8>)>> {
    if s.is_empty() {
        return Ok(None);
    }
    let (prefix, body) = s.split_once(',').ok_or((400, "invalid_photo"))?;
    let bytes = STANDARD.decode(body).map_err(|_| (400, "invalid_photo"))?;
    let mime = prefix
        .strip_prefix("data:")
        .and_then(|p| p.strip_suffix(";base64"))
        .filter(|m| image_signature(m, &bytes))
        .ok_or((400, "invalid_photo"))?;
    if bytes.len() > 2_000_000 {
        return Err((413, "photo_too_large"));
    }
    Ok(Some((mime, bytes)))
}
fn action(
    db: &Connection,
    dir: &Path,
    sessions: &mut Sessions,
    token: &str,
    b: Value,
) -> Result<Value> {
    let cmd = text(&b, "action")?;
    if cmd == "login" {
        let code = text(&b, "account_code")?;
        let row = db
            .query_row(
                "SELECT hash,auth_version,home_country,must_change_password FROM accounts WHERE code=? AND is_active=1",
                [code],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?)),
            )
            .optional()
            .map_err(internal)?;
        let (hash, version, home, must_change) = row.ok_or((401, "invalid_login"))?;
        if !accounts::verify(text(&b, "password")?, &hash) {
            return Err((401, "invalid_login"));
        }
        let allowed = access::countries(db, code)?;
        let country = allowed
            .iter()
            .find(|c| **c == home)
            .or_else(|| allowed.first())
            .ok_or((403, "forbidden"))?;
        let token = Uuid::new_v4().to_string();
        if must_change {
            sessions.insert(token.clone(), (code.into(), Instant::now(), version));
            return Ok(json!({"token":token,"must_change_password":true}));
        }
        let profile = access::profile(db, code, &access::Scope::resolve(db, code, country)?)?;
        sessions.insert(token.clone(), (code.into(), Instant::now(), version));
        return Ok(json!({"token":token,"profile":profile}));
    }
    sessions.retain(|_, v| v.1.elapsed() < Duration::from_secs(8 * 3600));
    let (actor, _, version) = sessions.get(token).ok_or((401, "session_expired"))?;
    if cmd == "logout" {
        sessions.remove(token);
        return Ok(json!({"ok":true}));
    }
    let status: Option<(i64, bool)> = db
        .query_row(
            "SELECT auth_version,must_change_password FROM accounts WHERE code=? AND is_active=1",
            [actor],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(internal)?;
    let Some((_, must_change)) = status.filter(|(current, _)| current == version) else {
        sessions.remove(token);
        return Err((401, "session_expired"));
    };
    if cmd == "change_password" {
        let result = accounts::change_password(db, actor, &b)?;
        sessions.remove(token);
        return Ok(result);
    }
    if must_change {
        return Err((403, "password_change_required"));
    }

    let country = match b.get("country_code") {
        Some(_) => text(&b, "country_code")?,
        None => "TW",
    };
    let scope = access::Scope::resolve(db, actor, country)?;
    let department = scope.department.as_deref();
    match cmd {
        "access_admin_get"
        | "access_group_save"
        | "access_group_delete"
        | "access_membership_save" => access_groups::handle(db, &scope, actor, cmd, &b),
        "session" => Ok(json!({"profile":access::profile(db,actor,&scope)?})),
        "admin_accounts"
        | "admin_account_create"
        | "admin_account_update"
        | "admin_account_delete"
        | "admin_account_country_access_get"
        | "admin_account_country_access_set" => accounts::action(db, &scope, actor, cmd, &b),
        "database_status" | "admin_export_tables" | "admin_export" => {
            admin_export::action(db, &scope, actor, cmd, &b)
        }
        "admin_reference_photo_export_departments" | "admin_reference_photo_export_zip" => {
            photo_export::action(db, dir, &scope, actor, cmd, &b)
        }
        "admin_legacy_history" => legacy_history::list(db, &scope, &b),
        "navigation_save" => navigation::save(db, &scope, actor, &b),
        "manufacturing_departments_list"
        | "manufacturing_departments_save"
        | "manufacturing_department_create"
        | "plants_list"
        | "plant_save" => manufacturing::action(db, &scope, actor, cmd, &b),
        "dashboard_plants" => manufacturing::dashboard_plants(db, &scope, actor),
        "calendar_status" => company_calendar::dashboard_status(db, &scope, &b),
        "calendar_get" | "calendar_save" => company_calendar::action(db, &scope, actor, &b),
        "workspace" => {
            let managed = access_groups::is_managed(db, &scope, actor)?;
            let mut w = catalog::workspace(db, country, if managed { None } else { department })?;
            let daily_departments = access_groups::restrict_catalog(db, &scope, actor, &mut w)?;
            w["access_managed"] = json!(managed);
            w["navigationDefaults"] = navigation::defaults().clone();
            w["navigationSettings"] = navigation::read(db, country)?;
            w["autoStops"] = json!(company_calendar::scoped_workspace(
                db,
                &scope,
                daily_departments.as_deref()
            )?);
            w["calendar"] = json!({"timezone": company_calendar::timezone(db, country)?});
            w["records"] = json!(daily::list_scoped(
                db,
                country,
                actor,
                department,
                daily_departments.as_deref()
            )?);
            let mut environment_permissions = serde_json::Map::new();
            let mut crane_permissions = serde_json::Map::new();
            let mut crane_history_available = serde_json::Map::new();
            let mut crane_history_exists = db.prepare("SELECT EXISTS(SELECT 1 FROM crane_records WHERE country_id=? AND department_id=? AND kind=?)").map_err(internal)?;
            let mut scale_permissions = serde_json::Map::new();
            let mut fire_departments = Vec::<Value>::new();
            let mut fire_permissions = serde_json::Map::new();
            let mut cadre_permissions = serde_json::Map::new();
            let mut cadre_departments = Vec::<Value>::new();
            let mut scale_departments = Vec::<Value>::new();
            let mut depts = db
                .prepare("SELECT id,body FROM departments WHERE country_id=? ORDER BY id")
                .map_err(internal)?;
            let ids = depts
                .query_map([country], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(internal)?;
            for id in ids {
                let (id, body) = id.map_err(internal)?;
                let [view, create, edit] = scale::permissions(db, &scope, actor, &id)?;
                let [fv, fc, fe, fa] = fire::permissions(db, &scope, actor, &id)?;
                if fv {
                    fire_departments.push(serde_json::from_str(&body).map_err(internal)?);
                    fire_permissions.insert(
                        id.clone(),
                        json!({"view":fv,"create":fc,"edit":fe,"approve":fa}),
                    );
                }
                let [cv, cc, ce, ca] = cadre::rights(db, &scope, actor, &id, "cadre")?;
                let [sv, sc, se, _] = cadre::rights(db, &scope, actor, &id, "cadre_settings")?;
                if cv {
                    cadre_departments.push(serde_json::from_str(&body).map_err(internal)?);
                }
                if cv || sv {
                    cadre_permissions.insert(id.clone(),json!({"cadre":{"view":cv,"create":cc,"edit":ce,"approve":ca},"cadre_settings":{"view":sv,"create":sc,"edit":se}}));
                }
                let mut env = serde_json::Map::new();
                for resource in ["environment", "environment_settings"] {
                    let [view, create, edit, approve] = access::resource_permissions(
                        db,
                        &scope,
                        actor,
                        &id,
                        resource,
                        resource == "environment_settings",
                    )?;
                    if view {
                        env.insert(
                            resource.into(),
                            json!({"view":view,"create":create,"edit":edit,"approve":approve}),
                        );
                    }
                }
                if !env.is_empty() {
                    environment_permissions.insert(id.clone(), json!(env));
                }
                let mut crane_resources = serde_json::Map::new();
                for resource in ["crane_daily", "crane_monthly", "crane_settings"] {
                    let [view, create, edit, approve] =
                        crane::permissions(db, &scope, actor, &id, resource)?;
                    if view {
                        if let Some(kind) = resource
                            .strip_prefix("crane_")
                            .filter(|kind| *kind != "settings")
                        {
                            if !crane_history_available.contains_key(kind)
                                && crane_history_exists
                                    .query_row(params![country, id, kind], |row| {
                                        row.get::<_, bool>(0)
                                    })
                                    .map_err(internal)?
                            {
                                crane_history_available.insert(kind.into(), json!(true));
                            }
                        }
                        crane_resources.insert(
                            resource.into(),
                            json!({"view":view,"create":create,"edit":edit,"approve":approve}),
                        );
                    }
                }
                if !crane_resources.is_empty() {
                    crane_permissions.insert(id.clone(), json!(crane_resources));
                }
                if view {
                    scale_departments.push(serde_json::from_str(&body).map_err(internal)?);
                    scale_permissions.insert(id, json!({"view":view,"create":create,"edit":edit}));
                }
            }
            w["fire_departments"] = json!(fire_departments);
            w["fire_permissions"] = json!(fire_permissions);
            w["cadre_departments"] = json!(cadre_departments);
            w["cadre_permissions"] = json!(cadre_permissions);
            w["scale_departments"] = json!(scale_departments);
            w["scale_permissions"] = json!(scale_permissions);
            let (scrap_departments, scrap_permissions) = scrap::workspace(db, &scope, actor)?;
            w["scrap_departments"] = json!(scrap_departments);
            w["scrap_permissions"] = scrap_permissions;
            w["environment_permissions"] = json!(environment_permissions);
            w["crane_permissions"] = json!(crane_permissions);
            w["crane_history_available"] = json!(crane_history_available);
            let (maintenance_records, maintenance_permissions) =
                maintenance::workspace(db, &scope, actor)?;
            w["maintenanceRecords"] = json!(maintenance_records);
            w["maintenance_permissions"] = maintenance_permissions;
            catalog_management::extend_workspace(db, &scope, actor, &mut w)?;
            w["daily_permissions"] =
                daily_workflow::workspace(db, &scope, actor, &w["departments"])?;
            w["profile"] = access::profile(db, actor, &scope)?;
            Ok(w)
        }
        "cadre_bulk_list" | "cadre_bulk_confirm" | "cadre_bulk_entry" => {
            cadre::bulk(db, &scope, actor, cmd, &b)
        }
        "cadre_month" | "cadre_save" | "cadre_template_save" => {
            cadre::handle(db, &scope, actor, cmd, &b)
        }
        "fire_daily_list"
        | "fire_daily_save"
        | "fire_daily_review"
        | "fire_attachment_list"
        | "fire_attachment_save"
        | "fire_attachment_review"
        | "fire_attachment_dashboard_list"
        | "fire_approval_history" => fire::handle(db, &scope, actor, cmd, &b),
        "crane_month" | "crane_history_index" | "crane_save" => {
            crane::handle(db, &scope, actor, cmd, &b)
        }
        "crane_template_get" | "crane_template_save" | "crane_photo_get" | "crane_photo_upload" => {
            crane_reference::handle(db, dir, &scope, actor, cmd, &b)
        }
        "environment_get"
        | "environment_template_save"
        | "environment_record_save"
        | "environment_weekly" => environment::handle(db, &scope, actor, cmd, &b),
        "environment_photo_upload" | "environment_photo_get" => {
            environment::photos(db, dir, &scope, actor, cmd, &b)
        }
        "environment_bulk_preview" | "environment_bulk_approve" => {
            environment::bulk(db, &scope, actor, cmd, &b)
        }
        "scrap_get" | "scrap_save" | "scrap_quotes_get" | "scrap_quotes_save" => {
            scrap::handle(db, &scope, actor, cmd, &b)
        }
        "oil_items_save" => maintenance::save_oil_items(db, &scope, actor, &b),
        "equipment_transfer_preview" => equipment_transfer::preview(db, &scope, &b),
        "equipment_save"
        | "equipment_set_active"
        | "equipment_mapping_import"
        | "assignment_save"
        | "assignment_remove"
        | "form_save"
        | "form_delete"
        | "forms_import" => catalog_management::handle(db, &scope, actor, cmd, &b),
        "reference_photo_upload" | "reference_photo_get" => {
            form_reference::handle(db, dir, &scope, actor, cmd, &b)
        }
        "maintenance_save" => maintenance::save(db, &scope, actor, &b),
        "scale_get" => scale::handle(db, &scope, actor, &b, false),
        "scale_save" => scale::handle(db, &scope, actor, &b, true),
        "record_save" | "admin_daily_normal" => daily::save(db, dir, &scope, actor, &b),
        "record_answer_photo" => daily::answer_photo(db, dir, &scope, actor, &b),
        "record_approve" => daily::review(db, &scope, actor, &b),
        _ => Err((404, "unsupported_action")),
    }
}
macro_rules! bundled_asset {
    ($file:literal) => {{
        let file = $file;
        let mime = if file.ends_with(".png") {
            "image/png"
        } else if file.ends_with(".xlsx") {
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        } else if file.ends_with(".json") {
            "application/json; charset=utf-8"
        } else if file.ends_with(".css") {
            "text/css; charset=utf-8"
        } else {
            "text/javascript; charset=utf-8"
        };
        (
            200,
            mime,
            include_bytes!(concat!("../../dist/", $file)).to_vec(),
        )
    }};
}
fn serve(mut req: Request, db: &Connection, dir: &Path, sessions: &mut Sessions, trace: bool) {
    let route = req.url().split('?').next().unwrap_or("").to_owned();
    // Only log the loopback socket port, method class and top-level asset path.
    // Never print query strings, headers, request bodies or filesystem paths.
    let at = Instant::now();
    let traced = trace.then(|| {
        let endpoint = match (req.method(), route.as_str()) {
            (&Method::Get, "/") => "/",
            (&Method::Post, "/api") => "/api",
            (&Method::Get, path)
                if path.starts_with('/')
                    && path.len() < 90
                    && path[1..]
                        .bytes()
                        .all(|b| b.is_ascii_alphabetic() || matches!(b, b'.' | b'-')) =>
            {
                path
            }
            _ => "<other>",
        };
        let port = req.remote_addr().map_or(0, |addr| addr.port());
        eprintln!("[test-http] start port={port} path={endpoint}");
        (port, endpoint)
    });
    let (code, mime, data) = if req.method() == &Method::Post && route == "/api" {
        let token = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
            .unwrap_or("")
            .to_owned();
        let mut body = Vec::new();
        let res = if req
            .as_reader()
            .take(12_000_001)
            .read_to_end(&mut body)
            .is_err()
            || body.len() > 12_000_000
        {
            Err((413, "request_too_large"))
        } else {
            serde_json::from_slice(&body)
                .map_err(|_| (400, "invalid_json"))
                .and_then(|v| action(db, dir, sessions, &token, v))
        };
        match res {
            Ok(v) => (200, "application/json", v.to_string().into_bytes()),
            Err((c, e)) => (
                c,
                "application/json",
                json!({"error":e}).to_string().into_bytes(),
            ),
        }
    } else if req.method() == &Method::Get {
        match route.as_str() {
            "/" => {
                let html = include_str!("../../dist/index.html");
                let style = html
                    .split_once("<style>")
                    .unwrap()
                    .1
                    .split_once("</style>")
                    .unwrap()
                    .0;
                let page = format!(
                    r#"<!doctype html><html lang="zh-Hant" data-local-test><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>本機測試</title><link rel="stylesheet" href="/scale-checklist.css"><link rel="stylesheet" href="/cadre-checklist.css"><link rel="stylesheet" href="/fire-daily.css"><link rel="stylesheet" href="/fire-attachments.css"><link rel="stylesheet" href="/fire-print.css"><link rel="stylesheet" href="/form-report.css"><link rel="stylesheet" href="/crane-checklist.css"><link rel="stylesheet" href="/crane-monthly-readable.css"><link rel="stylesheet" href="/environment-checklist.css"><link rel="stylesheet" href="/scrap-management.css"><link rel="stylesheet" href="/scrap-application-font.css"><link rel="stylesheet" href="/maintenance-visual.css"><link rel="stylesheet" href="/maintenance-quick-complete.css"><link rel="stylesheet" href="/oil-replacement.css"><link rel="stylesheet" href="/equipment-registration.css"><link rel="stylesheet" href="/reference-photos.css"><link rel="stylesheet" href="/local-source-import.css"><link rel="stylesheet" href="/local-daily-workflow.css"><link rel="stylesheet" href="/power-check-actions.css"><link rel="stylesheet" href="/navigation-settings.css"><link rel="stylesheet" href="/sidebar-width.css"><link rel="stylesheet" href="/local-pane-scroll.css"><link rel="stylesheet" href="/dashboard-total.css"><link rel="stylesheet" href="/dashboard-total-factory.css"><link rel="stylesheet" href="/ehs-dashboard.css"><link rel="stylesheet" href="/country-account-sharing.css"><link rel="stylesheet" href="/access-management.css"><link rel="stylesheet" href="/local-appearance.css"><style>{style} .secondary-inline{{font:inherit}} @media screen{{html[data-local-test][data-custom-secondary-size] :is(.secondary-note,.secondary-inline,.fire-translation){{font-size:var(--secondary-font-size)!important;overflow-wrap:anywhere}}}} #localQueue{{position:relative;z-index:1;padding:0.5rem 1rem;max-height:36vh;overflow:auto;background:#fff;border-bottom:1px solid var(--line)}} #localQueue summary{{cursor:pointer;padding:0.35rem 0}} #localQueue img{{display:block;max-width:100%;height:auto}}</style><body><aside>本機測試版 · 資料儲存於本機</aside><section id="localQueue" hidden></section><div id="app"></div><div id="toast" class="toast" role="status"></div><script src="/i18n.js"></script><script src="/names.js"></script><script src="/power-check-actions.js"></script><script src="/app.js"></script><script src="/form-languages.js"></script><script src="/cadre-template.js"></script><script src="/cadre-checklist.js"></script><script src="/cadre-bulk.js"></script><script src="/scale-checklist.js"></script><script src="/fire-form-i18n.js"></script><script src="/fire-daily.js"></script><script src="/fire-attachments-v2.js"></script><script src="/fire-approval-history.js"></script><script src="/fire-print.js"></script><script src="/supervisor-batch-rules.js"></script><script src="/supervisor-form-batch.js"></script><script src="/local-offline.js"></script><script src="/crane-template.js"></script><script src="/crane-monthly-management.js"></script><script src="/crane-checklist.js"></script><script src="/normal-date-range.js"></script><script src="/crane-daily-batch.js"></script><script src="/environment-checklist.js"></script><script src="/environment-bulk.js"></script><script src="/xlsx.full.min.js"></script><script src="/jszip.min.js"></script><script src="/import-workbooks.js"></script><script src="/scrap-import-parser.js"></script><script src="/scrap-quote-parser.js"></script><script src="/scrap-terminology.js"></script><script src="/scrap-quotes.js"></script><script src="/scrap-detail-excel.js"></script><script src="/scrap-application-excel.js"></script><script src="/scrap-management.js"></script><script src="/access-helpers.js"></script><script src="/assignments.js"></script><script src="/local-maintenance.js"></script><script src="/oil-form-labels.js"></script><script src="/management.js"></script><script src="/local-reference.js"></script><script src="/item-photo-management.js"></script><script src="/equipment-registration.js"></script><script src="/maintenance-visual.js"></script><script src="/daily-import.js"></script><script src="/daily-import-ui.js"></script><script src="/maintenance-source.js"></script><script src="/oil-replacement.js"></script><script src="/maintenance-batch.js"></script><script src="/local-daily-workflow.js"></script><script src="/power-check-position.js"></script><script src="/bulk-approval.js"></script><script src="/admin-daily-normal.js"></script><script src="/company-calendar.js"></script><script src="/department-settings.js"></script><script src="/access-management.js"></script><script src="/navigation-settings.js"></script><script src="/admin-export.js"></script><script src="/accounts.js"></script><script src="/country-account-sharing.js"></script><script src="/local-accounts.js"></script><script src="/local-dashboard.js"></script><script src="/dashboard-total.js"></script><script src="/ehs-dashboard.js"></script><script src="/local-pane-scroll.js"></script><script src="/local-appearance.js"></script><script src="/local.js"></script><script src="/sidebar-width.js"></script></body></html>"#
                );
                (200, "text/html; charset=utf-8", page.into_bytes())
            }
            "/app.js" => bundled_asset!("app.js"),
            "/sidebar-width.js" => bundled_asset!("sidebar-width.js"),
            "/sidebar-width.css" => bundled_asset!("sidebar-width.css"),
            "/local-pane-scroll.js" => (
                200,
                "text/javascript; charset=utf-8",
                include_bytes!("local-pane-scroll.js").to_vec(),
            ),
            "/local-pane-scroll.css" => (
                200,
                "text/css; charset=utf-8",
                include_bytes!("local-pane-scroll.css").to_vec(),
            ),
            "/names.js" => bundled_asset!("names.js"),
            "/i18n.js" => bundled_asset!("i18n.js"),
            "/power-check-actions.js" => bundled_asset!("power-check-actions.js"),
            "/power-check-actions.css" => bundled_asset!("power-check-actions.css"),
            "/power-check-position.js" => bundled_asset!("power-check-position.js"),
            "/fire-daily.css" => bundled_asset!("fire-daily.css"),
            "/fire-attachments.css" => bundled_asset!("fire-attachments.css"),
            "/fire-print.css" => bundled_asset!("fire-print.css"),
            "/fire-form-i18n.js" => bundled_asset!("fire-form-i18n.js"),
            "/fire-daily.js" => bundled_asset!("fire-daily.js"),
            "/fire-attachments-v2.js" => bundled_asset!("fire-attachments-v2.js"),
            "/fire-approval-history.js" => bundled_asset!("fire-approval-history.js"),
            "/fire-print.js" => bundled_asset!("fire-print.js"),
            "/fire-attachments-data.json" => bundled_asset!("fire-attachments-data.json"),
            "/supervisor-batch-rules.js" => bundled_asset!("supervisor-batch-rules.js"),
            "/supervisor-form-batch.js" => bundled_asset!("supervisor-form-batch.js"),
            "/form-languages.js" => bundled_asset!("form-languages.js"),
            "/cadre-template.js" => bundled_asset!("cadre-template.js"),
            "/cadre-checklist.js" => bundled_asset!("cadre-checklist.js"),
            "/cadre-bulk.js" => bundled_asset!("cadre-bulk.js"),
            "/cadre-checklist.css" => bundled_asset!("cadre-checklist.css"),
            "/cadre-logo.png" => bundled_asset!("cadre-logo.png"),
            "/crane-checklist.css" => bundled_asset!("crane-checklist.css"),
            "/crane-monthly-readable.css" => bundled_asset!("crane-monthly-readable.css"),
            "/crane-template.js" => bundled_asset!("crane-template.js"),
            "/crane-monthly-management.js" => bundled_asset!("crane-monthly-management.js"),
            "/normal-date-range.js" => bundled_asset!("normal-date-range.js"),
            "/crane-daily-batch.js" => bundled_asset!("crane-daily-batch.js"),
            "/xlsx.full.min.js" => bundled_asset!("xlsx.full.min.js"),
            "/jszip.min.js" => bundled_asset!("jszip.min.js"),
            "/import-workbooks.js" => bundled_asset!("import-workbooks.js"),
            "/local-maintenance.js" => (
                200,
                "text/javascript; charset=utf-8",
                include_bytes!("local-maintenance.js").to_vec(),
            ),
            "/local-reference.js" => (
                200,
                "text/javascript; charset=utf-8",
                include_bytes!("local-reference.js").to_vec(),
            ),
            "/item-photo-management.js" => bundled_asset!("item-photo-management.js"),
            "/local-daily-workflow.js" => (
                200,
                "text/javascript; charset=utf-8",
                include_bytes!("local-daily-workflow.js").to_vec(),
            ),
            "/local-daily-workflow.css" => bundled_asset!("local-daily-workflow.css"),
            "/admin-daily-normal.js" => bundled_asset!("admin-daily-normal.js"),
            "/access-management.js" => bundled_asset!("access-management.js"),
            "/access-management.css" => bundled_asset!("access-management.css"),
            "/accounts.js" => bundled_asset!("accounts.js"),
            "/country-account-sharing.js" => bundled_asset!("country-account-sharing.js"),
            "/country-account-sharing.css" => bundled_asset!("country-account-sharing.css"),
            "/local-accounts.js" => (
                200,
                "text/javascript; charset=utf-8",
                include_bytes!("local-accounts.js").to_vec(),
            ),
            "/dashboard-total.css" => bundled_asset!("dashboard-total.css"),
            "/dashboard-total-factory.css" => bundled_asset!("dashboard-total-factory.css"),
            "/ehs-dashboard.css" => bundled_asset!("ehs-dashboard.css"),
            "/dashboard-total.js" => bundled_asset!("dashboard-total.js"),
            "/ehs-dashboard.js" => bundled_asset!("ehs-dashboard.js"),
            "/local-dashboard.js" => (
                200,
                "text/javascript; charset=utf-8",
                include_bytes!("local-dashboard.js").to_vec(),
            ),
            "/form-report.css" => (200, "text/css", include_bytes!("form-report.css").to_vec()),
            "/admin-export.js" => (
                200,
                "text/javascript",
                include_bytes!("admin-export.js").to_vec(),
            ),
            "/navigation-settings.js" => bundled_asset!("navigation-settings.js"),
            "/navigation-settings.css" => bundled_asset!("navigation-settings.css"),
            "/department-settings.js" => bundled_asset!("department-settings.js"),
            "/company-calendar.js" => bundled_asset!("company-calendar.js"),
            "/bulk-approval.js" => bundled_asset!("bulk-approval.js"),
            "/daily-import.js" => bundled_asset!("daily-import.js"),
            "/daily-import-ui.js" => bundled_asset!("daily-import-ui.js"),
            "/maintenance-source.js" => bundled_asset!("maintenance-source.js"),
            "/local-source-import.css" => bundled_asset!("local-source-import.css"),
            "/reference-photos.css" => bundled_asset!("reference-photos.css"),
            "/assignments.js" => bundled_asset!("assignments.js"),
            "/equipment-registration.js" => bundled_asset!("equipment-registration.js"),
            "/equipment-registration.css" => bundled_asset!("equipment-registration.css"),
            "/access-helpers.js" => bundled_asset!("access-helpers.js"),
            "/oil-form-labels.js" => bundled_asset!("oil-form-labels.js"),
            "/management.js" => bundled_asset!("management.js"),
            "/maintenance-visual.js" => bundled_asset!("maintenance-visual.js"),
            "/oil-replacement.js" => bundled_asset!("oil-replacement.js"),
            "/maintenance-batch.js" => bundled_asset!("maintenance-batch.js"),
            "/maintenance-visual.css" => bundled_asset!("maintenance-visual.css"),
            "/maintenance-quick-complete.css" => bundled_asset!("maintenance-quick-complete.css"),
            "/oil-replacement.css" => bundled_asset!("oil-replacement.css"),
            "/scrap-import-parser.js" => bundled_asset!("scrap-import-parser.js"),
            "/scrap-quote-parser.js" => bundled_asset!("scrap-quote-parser.js"),
            "/scrap-terminology.js" => bundled_asset!("scrap-terminology.js"),
            "/scrap-quotes.js" => bundled_asset!("scrap-quotes.js"),
            "/scrap-detail-excel.js" => bundled_asset!("scrap-detail-excel.js"),
            "/scrap-application-excel.js" => bundled_asset!("scrap-application-excel.js"),
            "/scrap-management.js" => bundled_asset!("scrap-management.js"),
            "/scrap-management.css" => bundled_asset!("scrap-management.css"),
            "/scrap-application-font.css" => bundled_asset!("scrap-application-font.css"),
            "/scrap-import-template.xlsx" => bundled_asset!("scrap-import-template.xlsx"),
            "/environment-checklist.css" => bundled_asset!("environment-checklist.css"),
            "/environment-checklist.js" => bundled_asset!("environment-checklist.js"),
            "/environment-bulk.js" => bundled_asset!("environment-bulk.js"),
            "/crane-checklist.js" => bundled_asset!("crane-checklist.js"),
            "/scale-checklist.js" => bundled_asset!("scale-checklist.js"),
            "/scale-checklist.css" => bundled_asset!("scale-checklist.css"),
            "/power-check.png" => bundled_asset!("power-check.png"),
            "/local-worker.js" => (
                200,
                "text/javascript",
                include_bytes!("local-worker.js").to_vec(),
            ),
            "/local-offline.js" => (
                200,
                "text/javascript",
                include_bytes!("local-offline.js").to_vec(),
            ),
            "/local-appearance.js" => (
                200,
                "text/javascript",
                include_bytes!("local-appearance.js").to_vec(),
            ),
            "/local-appearance.css" => (
                200,
                "text/css",
                include_bytes!("local-appearance.css").to_vec(),
            ),
            "/local.js" => (200, "text/javascript", include_bytes!("local.js").to_vec()),
            _ => (404, "text/plain", vec![]),
        }
    } else {
        (405, "text/plain", vec![])
    };
    let mut response = Response::from_data(data).with_status_code(code);
    for(k,v)in[("Content-Type",mime),("Cache-Control","no-store"),("X-Content-Type-Options","nosniff"),("Content-Security-Policy","default-src 'self'; connect-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'")]{response.add_header(Header::from_bytes(k,v).unwrap());}
    let write_result = req.respond(response);
    if let Some((port, endpoint)) = traced {
        eprintln!(
            "[test-http] end port={port} path={endpoint} status={code} us={} write={}",
            at.elapsed().as_micros(),
            write_result.is_ok()
        );
    }
}
fn main() -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {}
        [cmd, src, dst] if cmd == "backup" => return backup::backup(Path::new(src), Path::new(dst)),
        [cmd, src, dst] if cmd == "restore" => return backup::restore(Path::new(src), Path::new(dst)),
        [cmd, src] if cmd == "audit-photos" => return backup::audit_photos(Path::new(src)),
        [cmd, src] if cmd == "verify-backup" => return backup::check(Path::new(src)),
        [cmd, src, photos] if cmd == "preflight-legacy" => return legacy_preflight::run(Path::new(src), Path::new(photos)),
        [cmd, mode, data, export, mapping] if cmd == "import-legacy-forms" => return legacy_import::run(mode.to_str().ok_or("invalid mode")?,Path::new(data),Path::new(export),Path::new(mapping),None),
        [cmd, mode, data, export, mapping, photos] if cmd == "import-legacy-forms" => return legacy_import::run(mode.to_str().ok_or("invalid mode")?,Path::new(data),Path::new(export),Path::new(mapping),Some(Path::new(photos))),
        _ => return Err("usage: inspection-local [backup DATA NEW_BACKUP | verify-backup BACKUP | audit-photos DATA | restore BACKUP NEW_DATA | preflight-legacy EXPORT_JSON PHOTO_DIRECTORY | import-legacy-forms check|apply DATA EXPORT_JSON MAPPING_JSON [PHOTO_DIRECTORY]]".into()),
    }
    let root = data_dir()?;
    backup::require_working_data(&root)?;
    fs::create_dir_all(&root)?;
    let _data_lock = backup::lock(&root)?;
    let dir = root.join("photos");
    fs::create_dir_all(&dir)?;
    let mut db = Connection::open(root.join(backup::DATABASE))?;
    init(&mut db).map_err(|e| e.1)?;
    let port = env::var("NES_TEST_PORT")
        .unwrap_or_else(|_| "8787".into())
        .parse::<u16>()?;
    let server = Server::http((std::net::Ipv4Addr::LOCALHOST, port))?;
    println!("Local test: http://127.0.0.1:{port}");
    let mut sessions = HashMap::new();
    let trace = env::var_os("NES_TEST_HTTP_TRACE").is_some_and(|value| value == "1");
    let schedule_interval = Duration::from_secs(1);
    let stop_file = env::var_os("NES_LOCAL_STOP_FILE").map(PathBuf::from);
    let mut next_tick = Instant::now();
    loop {
        if stop_file.as_ref().is_some_and(|path| path.is_file()) {
            println!("Local server stopped.");
            return Ok(());
        }
        if Instant::now() >= next_tick {
            if let Err((_, message)) = company_calendar::run(&db, chrono::Utc::now()) {
                eprintln!("Company calendar: {message}");
                next_tick = Instant::now() + Duration::from_secs(30);
            } else {
                next_tick = Instant::now() + schedule_interval;
            }
        }
        if let Some(req) =
            server.recv_timeout(next_tick.saturating_duration_since(Instant::now()).min(schedule_interval))?
        {
            serve(req, &db, &dir, &mut sessions, trace);
        }
    }
}
