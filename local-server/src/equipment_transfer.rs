use crate::{access::Scope, daily_workflow, internal, text, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};

const FORBIDDEN: (u16, &str) = (403, "forbidden");

pub(crate) fn department_on(
    db: &Connection,
    country: &str,
    equipment: &str,
    work_day: &str,
) -> Result<String> {
    db.query_row(
        "SELECT coalesce(
            (SELECT destination_department_id FROM equipment_transfer_history
             WHERE country_id=e.country_id AND equipment_id=e.id AND effective_on<=?3
             ORDER BY effective_on DESC LIMIT 1),
            (SELECT source_department_id FROM equipment_transfer_history
             WHERE country_id=e.country_id AND equipment_id=e.id AND effective_on>?3
             ORDER BY effective_on LIMIT 1),
            e.department_id)
         FROM equipment e WHERE e.country_id=?1 AND e.id=?2",
        params![country, equipment, work_day],
        |row| row.get(0),
    )
    .optional()
    .map_err(internal)?
    .ok_or(FORBIDDEN)
}

/// Inventory existing work for an uncommitted department transfer. This does not
/// schedule a transfer, reassign a record, or grant access to its contents.
pub fn preview(db: &Connection, scope: &Scope, body: &Value) -> Result<Value> {
    if scope.role != "admin" || scope.department.is_some() {
        return Err(FORBIDDEN);
    }
    let id = text(body, "equipment_id")?;
    let destination = text(body, "destination_department_id")?;
    let effective_on = text(body, "effective_on")?;
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Deferred).map_err(internal)?;
    if !daily_workflow::valid_day(&tx, effective_on)? {
        return Err((400, "invalid_inspection_date"));
    }
    let (source, code, revision, archived): (String, String, Option<String>, bool) = tx.query_row(
        "SELECT department_id,code,json_extract(body,'$.updated_at'),nullif(json_extract(body,'$.archived_at'),'') IS NOT NULL FROM equipment WHERE country_id=? AND id=?",
        params![scope.country,id], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)),
    ).optional().map_err(internal)?.ok_or(FORBIDDEN)?;
    if source == destination {
        return Err((409, "same_equipment_department"));
    }
    let valid_destination: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM departments WHERE country_id=? AND id=? AND coalesce(json_extract(body,'$.is_active'),1)=1 AND coalesce(json_extract(body,'$.in_equipment_directory'),1)=1)",
        params![scope.country,destination], |r|r.get(0),
    ).map_err(internal)?;
    if !valid_destination {
        return Err((400, "invalid_department"));
    }
    let year: i64 = effective_on[..4].parse().map_err(internal)?;
    let month = &effective_on[..7];
    let daily = tx.query_row(
        "SELECT count(*),count(*) FILTER(WHERE is_draft=1),count(*) FILTER(WHERE is_draft=0 AND status='pending'),count(*) FILTER(WHERE is_draft=0 AND status='rejected'),count(*) FILTER(WHERE day>=?4) FROM records WHERE country_id=?1 AND equipment_id=?2 AND owning_department_id=?3",
        params![scope.country,id,source,effective_on], |r|Ok(json!({"total":r.get::<_,i64>(0)?,"draft":r.get::<_,i64>(1)?,"pending":r.get::<_,i64>(2)?,"rejected":r.get::<_,i64>(3)?,"on_or_after":r.get::<_,i64>(4)?})),
    ).map_err(internal)?;
    let annual = tx.query_row(
        "WITH forms_in_year AS (SELECT status,upper(replace(coalesce(json_extract(v.body,'$.source_filename'),'')||' '||coalesce(json_extract(v.body,'$.form_name'),''),'_','-')) LIKE '%QR158-03%' AS oil FROM maintenance_records r JOIN form_versions v ON v.form_id=r.form_id AND v.version=r.form_version WHERE r.country_id=?1 AND r.equipment_id=?2 AND r.owning_department_id=?3 AND r.year=?4) SELECT count(*) FILTER(WHERE NOT oil),count(*) FILTER(WHERE NOT oil AND status='draft'),count(*) FILTER(WHERE oil),count(*) FILTER(WHERE oil AND status='draft') FROM forms_in_year",
        params![scope.country,id,source,year], |r|Ok(json!({"maintenance":r.get::<_,i64>(0)?,"maintenance_draft":r.get::<_,i64>(1)?,"oil":r.get::<_,i64>(2)?,"oil_draft":r.get::<_,i64>(3)?})),
    ).map_err(internal)?;
    // Canonical dates sort by day. Keep the upper bound in this month, including 9999-12.
    let crane = tx.query_row(
        "SELECT count(*) FILTER(WHERE kind='daily'),count(*) FILTER(WHERE kind='monthly'),count(*) FILTER(WHERE kind='monthly' AND json_extract(payload,'$.confirmed_at') IS NULL) FROM crane_records WHERE country_id=?1 AND equipment_id=?2 AND department_id=?3 AND period_date BETWEEN ?4||'-01' AND ?4||'-31'",
        params![scope.country,id,source,month], |r|Ok(json!({"daily":r.get::<_,i64>(0)?,"monthly":r.get::<_,i64>(1)?,"monthly_unconfirmed":r.get::<_,i64>(2)?})),
    ).map_err(internal)?;
    let assigned_forms: i64 = tx
        .query_row(
            "SELECT count(*) FROM assignments WHERE country_id=? AND equipment_id=?",
            params![scope.country, id],
            |r| r.get(0),
        )
        .map_err(internal)?;
    Ok(
        json!({"equipment_id":id,"equipment_code":code,"equipment_revision":revision,"archived":archived,"source_department_id":source,"destination_department_id":destination,"effective_on":effective_on,"assigned_forms":assigned_forms,"daily_source_records":daily,"annual_source_records":annual,"crane_source_records_in_month":crane}),
    )
}
