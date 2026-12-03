use crate::{internal, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub struct Receipt<'a> {
    country: &'a str,
    actor: &'a str,
    action: &'a str,
    key: Uuid,
    digest: [u8; 32],
}

impl<'a> Receipt<'a> {
    pub fn from_body(
        country: &'a str,
        actor: &'a str,
        action: &'a str,
        body: &Value,
    ) -> Result<Option<Self>> {
        let key = body.get("client_request_id").or_else(|| {
            if matches!(action, "record_save" | "admin_daily_normal") {
                body.get("submission_key")
            } else {
                None
            }
        });
        let Some(key) = key else { return Ok(None) };
        let key = key
            .as_str()
            .and_then(|v| Uuid::parse_str(v).ok())
            .ok_or((400, "invalid_request_id"))?;
        let digest = Sha256::digest(serde_json::to_vec(body).map_err(internal)?).into();
        Ok(Some(Self {
            country,
            actor,
            action,
            key,
            digest,
        }))
    }
    pub fn lookup(&self, db: &Connection) -> Result<Option<Value>> {
        let found=db.query_row("SELECT digest,response FROM daily_receipts WHERE country_id=? AND actor=? AND action=? AND request_id=?",params![self.country,self.actor,self.action,self.key.to_string()],|r|Ok((r.get::<_,Vec<u8>>(0)?,r.get::<_,String>(1)?))).optional().map_err(internal)?;
        match found {
            None => Ok(None),
            Some((digest, response)) if digest == self.digest => {
                Ok(Some(serde_json::from_str(&response).map_err(internal)?))
            }
            Some(_) => Err((409, "request_id_reused")),
        }
    }
    pub fn save(&self, db: &Connection, response: &Value) -> Result<()> {
        db.execute(
            "INSERT INTO daily_receipts VALUES(?,?,?,?,?,?)",
            params![
                self.country,
                self.actor,
                self.action,
                self.key.to_string(),
                &self.digest[..],
                response.to_string()
            ],
        )
        .map_err(internal)?;
        Ok(())
    }
}
