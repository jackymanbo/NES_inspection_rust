use super::{conflict, date, hash, string, timestamp, Result, Source};
use crate::backup;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Photos {
    files: BTreeMap<String, Vec<u8>>,
    total: usize,
}
impl Photos {
    fn add(&mut self, bytes: Vec<u8>) -> Result<Uuid> {
        // Use an opaque deterministic UUID compatible with the existing protected photo reader.
        let mut h = Sha256::new();
        h.update(b"nes-legacy-daily-photo-v1\0");
        h.update(&bytes);
        let d = h.finalize();
        let id = Uuid::from_bytes(d[..16].try_into()?);
        self.add_named(id.to_string(), bytes)?;
        Ok(id)
    }
    pub(super) fn add_named(&mut self, name: String, bytes: Vec<u8>) -> Result<()> {
        match self.files.entry(name) {
            std::collections::btree_map::Entry::Occupied(e) if e.get() != &bytes => {
                Err("legacy photo key collision".into())
            }
            std::collections::btree_map::Entry::Occupied(_) => Ok(()),
            std::collections::btree_map::Entry::Vacant(e) => {
                if self.total + bytes.len() > 128 * 1024 * 1024 {
                    return Err(
                        "legacy photo batch exceeds 128 MiB; split the export into smaller batches"
                            .into(),
                    );
                }
                self.total += bytes.len();
                e.insert(bytes);
                Ok(())
            }
        }
    }

    pub(super) fn prepare(
        &self,
        root: &Path,
        apply: bool,
        installed: &mut Vec<PathBuf>,
    ) -> Result<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        let dir = root.join("photos");
        backup::require_kind(&dir, true)?;
        for (id, bytes) in &self.files {
            let target = dir.join(id);
            let exists = match fs::symlink_metadata(&target) {
                Ok(meta) => {
                    backup::require_kind(&target, false)?;
                    if meta.len() != bytes.len() as u64 || fs::read(&target)? != *bytes {
                        return Err(
                            "existing legacy photo bytes differ; destination was not overwritten"
                                .into(),
                        );
                    }
                    true
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => return Err(e.into()),
            };
            if !apply {
                continue;
            }
            let stage = root.join(format!(".legacy-photo-{id}.tmp"));
            match fs::symlink_metadata(&stage) {
                Ok(_) => {
                    backup::require_kind(&stage, false)?;
                    fs::remove_file(&stage)?;
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
            if exists {
                continue;
            }
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&stage)?;
            let result = file.write_all(bytes).and_then(|()| file.sync_all());
            drop(file);
            result?;
            fs::rename(&stage, &target)?;
            installed.push(target);
        }
        Ok(())
    }
}

pub(super) fn insert(
    source: &Source<'_>,
    db: &Connection,
    row: &Value,
    seen: &mut BTreeSet<(String, String)>,
    photos: &mut Photos,
) -> Result<bool> {
    const TABLE: &str = "inspection_records";
    let id = Uuid::parse_str(string(row, "id")?)
        .map_err(|_| "invalid inspection record id")?
        .to_string();
    if !seen.insert((TABLE.to_string(), id.clone())) {
        return Err("duplicate source row".into());
    }
    let equipment = source.target(db, "equipment", string(row, "equipment_id")?)?;
    let form = source.target(db, "forms", string(row, "form_id")?)?;
    let actor = source.account(db, string(row, "operator_account_id")?)?;
    let reviewer = if row["reviewed_by"].is_null() {
        None
    } else {
        Some(source.account(db, string(row, "reviewed_by")?)?)
    };
    let previous = source.known_row(
        db,
        TABLE,
        &id,
        &hash(&serde_json::to_vec(&json!([
            row, equipment, form, actor, reviewer
        ]))?),
    )?;
    let answers = row["answers"]
        .as_array()
        .filter(|v| (1..=200).contains(&v.len()))
        .ok_or("invalid inspection answers")?;
    if !db.query_row("SELECT EXISTS(SELECT 1 FROM equipment WHERE id=?1 AND country_id=?3) AND EXISTS(SELECT 1 FROM forms WHERE id=?2 AND country_id=?3 AND kind='daily')", params![equipment,form,source.country], |r| r.get::<_,bool>(0))? {
        return Err("mapped equipment or daily form not found in the destination country".into());
    }
    let day = date(row, "inspection_date", false)?.to_string();
    for field in ["recorded_at", "inspected_at"] {
        timestamp(row, field)?;
    }
    let shift = string(row, "shift")?;
    if !matches!(shift, "day" | "night") {
        return Err("invalid inspection shift".into());
    }
    let status = string(row, "approval_status")?;
    let draft = row["is_draft"].as_bool().ok_or("missing is_draft")?;
    let original_overall = string(row, "overall_status")?;
    if !matches!(
        (draft, status, original_overall),
        (true, "pending", "draft")
            | (
                false,
                "pending" | "approved" | "rejected",
                "normal" | "abnormal"
            )
    ) {
        return Err("invalid inspection status combination".into());
    }
    if matches!(status, "approved" | "rejected") {
        if reviewer.is_none() {
            return Err("reviewed inspection is missing a reviewer".into());
        }
        timestamp(row, "reviewed_at")?;
    } else if reviewer.is_some() || !row["reviewed_at"].is_null() {
        return Err("pending inspection contains review metadata".into());
    }
    let backfill = row["is_backfill"].as_bool().ok_or("missing is_backfill")?;
    let reason = row["backfill_reason"].as_str().unwrap_or("");
    if backfill && reason.trim().is_empty() {
        return Err("backfill reason is missing".into());
    }
    let mut items = Vec::with_capacity(answers.len());
    let mut details = Vec::with_capacity(answers.len());
    for answer in answers {
        let item = &answer["item"];
        if !item.is_object() || !item["name"].is_object() {
            return Err("invalid historical question snapshot".into());
        }
        let value = answer["value"].as_str().ok_or("invalid answer value")?;
        let note = answer["note"].as_str().ok_or("invalid answer note")?;
        if !(matches!(value, "normal" | "maintenance" | "disable") || draft && value.is_empty()) {
            return Err("invalid answer choice".into());
        }
        let image = match answer.get("photo") {
            None | Some(Value::Null) => "",
            Some(Value::String(x)) => x,
            _ => return Err("unsupported inspection photo representation".into()),
        };
        let (file, mime) = match crate::photo(image).map_err(|e| e.1)? {
            None => (None, None),
            Some((mime, bytes)) => (Some(photos.add(bytes)?.to_string()), Some(mime)),
        };
        items.push(item);
        details.push((item.to_string(), value, note, file, mime));
    }
    if previous {
        return Ok(false);
    }
    let version = format!("legacy-{}", hash(&serde_json::to_vec(&items)?));
    let historical = json!({"id":form,"kind":"daily","updated_at":version,"items":items});
    db.execute("INSERT INTO form_versions(form_id,version,body,is_current) VALUES(?,?,?,0) ON CONFLICT(form_id,version) DO NOTHING",params![form,version,historical.to_string()])?;
    db.execute("INSERT INTO records(id,country_id,equipment_id,form_id,form_version,day,shift,created,actor,inspector_name,overall,status,reviewer,reviewed,is_draft,is_backfill,backfill_reason,reviewer_name,review_note,legacy_inspected_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![id,source.country,equipment,form,version,day,shift,string(row,"recorded_at")?,actor,string(row,"inspector_name")?,
        if draft { "normal" } else { original_overall },status,reviewer,row["reviewed_at"].as_str(),draft,backfill,reason,row["reviewer_name"].as_str(),row["review_note"].as_str(),string(row,"inspected_at")?]).map_err(|e| conflict(e,"inspection record"))?;
    for (n, (item, value, note, photo, mime)) in details.into_iter().enumerate() {
        db.execute("INSERT INTO record_answers(record_id,position,item,value,note,photo,mime) VALUES(?,?,?,?,?,?,?)",params![id,n,item,value,note,photo,mime])?;
    }
    source.track_row(
        db,
        TABLE,
        &id,
        &id,
        &hash(&serde_json::to_vec(&json!([
            row, equipment, form, actor, reviewer
        ]))?),
    )?;
    Ok(true)
}
