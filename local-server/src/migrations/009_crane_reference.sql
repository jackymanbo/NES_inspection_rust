CREATE TABLE crane_photos (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, equipment_id TEXT NOT NULL,
 uploader TEXT NOT NULL REFERENCES accounts(code), mime TEXT NOT NULL CHECK(mime IN('image/png','image/jpeg','image/webp')),
 FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id)
);
CREATE TABLE crane_template_audit (
 equipment_id TEXT NOT NULL, country_id TEXT NOT NULL, revision INTEGER NOT NULL,
 actor TEXT NOT NULL REFERENCES accounts(code), changed_at TEXT NOT NULL, before_json TEXT, after_json TEXT NOT NULL,
 PRIMARY KEY(equipment_id,country_id,revision), FOREIGN KEY(equipment_id,country_id) REFERENCES crane_templates(equipment_id,country_id)
);
