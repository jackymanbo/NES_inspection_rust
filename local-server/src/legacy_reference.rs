use super::{conflict, daily::Photos, hash, string, timestamp, Result, Source};
use rusqlite::{params, Connection};
use serde_json::Value;
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};
use uuid::Uuid;

pub(super) const TABLE: &str = "inspection_reference_photos";

pub(super) struct References {
    referenced_ids: BTreeSet<String>,
    supplied: BTreeSet<String>,
    deferred: usize,
}
impl References {
    pub(super) fn collect(db: &Connection, country: &str) -> Result<Self> {
        let mut q=db.prepare("SELECT DISTINCT ref FROM (
          SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.reference_photo_id') END ref FROM forms f JOIN form_versions v ON v.form_id=f.id JOIN json_each(v.body,'$.items') i WHERE f.country_id=?1
          UNION ALL SELECT json_extract(a.item,'$.reference_photo_id') FROM records r JOIN record_answers a ON a.record_id=r.id WHERE r.country_id=?1
          UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.item.reference_photo_id') END FROM maintenance_records m JOIN json_each(m.payload,'$.rows') i WHERE m.country_id=?1
          UNION ALL SELECT json_extract(payload,'$.map_photo_id') FROM environment_templates WHERE country_id=?1
          UNION ALL SELECT json_extract(payload,'$.map_photo_id') FROM environment_records WHERE country_id=?1
          UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.reference_photo_id') END FROM crane_templates t JOIN json_each(t.items) i WHERE t.country_id=?1
          UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.reference_photo_id') END FROM crane_records r JOIN json_each(r.payload,'$.template_snapshot') i WHERE r.country_id=?1 AND r.kind='monthly'
        ) WHERE typeof(ref)='text' AND ref!='' AND NOT EXISTS (SELECT 1 FROM form_reference_photos p WHERE p.country_id=?1 AND p.id=ref) AND NOT EXISTS (SELECT 1 FROM environment_photos p WHERE p.country_id=?1 AND p.id=ref) AND NOT EXISTS (SELECT 1 FROM crane_photos p WHERE p.country_id=?1 AND p.id=ref)")?;
        let referenced_ids = q
            .query_map([country], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self {
            referenced_ids,
            supplied: BTreeSet::new(),
            deferred: 0,
        })
    }
    pub(super) fn deferred(&self) -> usize {
        self.deferred
    }
    pub(super) fn unresolved(&self, db: &Connection, country: &str) -> Result<Vec<String>> {
        let mut exists = db.prepare(
            "SELECT EXISTS(SELECT 1 FROM legacy_form_photo_objects WHERE country_id=? AND id=?)",
        )?;
        let mut out = Vec::new();
        for id in &self.referenced_ids {
            if !exists.query_row(params![country, id], |r| r.get::<_, bool>(0))? {
                out.push(id.clone());
            }
        }
        Ok(out)
    }
    pub(super) fn insert(
        &mut self,
        source: &Source<'_>,
        db: &Connection,
        row: &Value,
        root: Option<&Path>,
        photos: &mut Photos,
    ) -> Result<Option<bool>> {
        if string(row, "country_code")? != source.country {
            return Err("row belongs to another country".into());
        }
        let id = string(row, "id")?;
        if Uuid::parse_str(id)
            .map_err(|_| "invalid reference photo id")?
            .to_string()
            != id
        {
            return Err("reference photo id must be a canonical UUID".into());
        }
        if !self.supplied.insert(id.to_string()) {
            return Err("duplicate source photo row".into());
        }
        if !self.referenced_ids.contains(id) {
            self.deferred += 1;
            return Ok(None);
        }
        let root = root.ok_or("supply PHOTO_DIRECTORY for external form reference bytes")?;
        let uploader = source.account(db, string(row, "uploaded_by")?)?;
        let path = string(row, "object_path")?;
        let mime = string(row, "mime_type")?;
        let size = row["size_bytes"]
            .as_u64()
            .filter(|n| (1..=2_000_000).contains(n))
            .ok_or("invalid legacy reference size")?;
        timestamp(row, "created_at")?;
        let file = crate::legacy_preflight::resolve_photo(root, path)?
            .ok_or_else(|| format!("missing legacy form photo {id}"))?;
        let mut bytes = Vec::new();
        File::open(file)?.take(size + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != size {
            return Err(format!("legacy form photo size mismatch: {id}").into());
        }
        if !crate::image_signature(mime, &bytes) {
            return Err(format!("legacy form photo MIME does not match bytes: {id}").into());
        }
        let content_digest = hash(&bytes);
        let row_digest = hash(&serde_json::to_vec(&(row, &uploader, &content_digest))?);
        let previous = source.known_row(db, TABLE, id, &row_digest)?;
        photos.add_named(format!("legacy-form-{id}"), bytes)?;
        if previous {
            return Ok(Some(false));
        }
        if db.query_row(
            "SELECT EXISTS(SELECT 1 FROM form_reference_photos WHERE id=?1) OR EXISTS(SELECT 1 FROM environment_photos WHERE id=?1) OR EXISTS(SELECT 1 FROM crane_photos WHERE id=?1)",
            [id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("photo ID conflicts with a native photo".into());
        }
        db.execute("INSERT INTO legacy_form_photo_objects(id,country_id,uploader,original_name,object_path,mime,size_bytes,sha256,created_at) VALUES(?,?,?,?,?,?,?,?,?)",
           params![id,source.country,uploader,string(row,"original_name")?,path,mime,size,content_digest,string(row,"created_at")?]).map_err(|e|conflict(e,"legacy form photo"))?;
        source.track_row(db, TABLE, id, id, &row_digest)?;
        Ok(Some(true))
    }
}
