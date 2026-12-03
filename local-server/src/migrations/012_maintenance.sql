CREATE TABLE maintenance_records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, equipment_id TEXT NOT NULL,
 form_id TEXT NOT NULL, form_version TEXT NOT NULL,
 kind TEXT NOT NULL DEFAULT 'maintenance' CHECK(kind='maintenance'),
 year INTEGER NOT NULL CHECK(year BETWEEN 2000 AND 2100),
 status TEXT NOT NULL CHECK(status IN ('draft','confirmed')),
 created_by TEXT NOT NULL REFERENCES accounts(code), updated_at TEXT NOT NULL,
 payload TEXT NOT NULL CHECK(json_valid(payload)),
 FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id),
 FOREIGN KEY(form_id,country_id,kind) REFERENCES forms(id,country_id,kind),
 FOREIGN KEY(form_id,form_version) REFERENCES form_versions(form_id,version)
);
CREATE INDEX maintenance_equipment_year ON maintenance_records(country_id,equipment_id,year);
CREATE TABLE maintenance_audit (
 id INTEGER PRIMARY KEY, record_id TEXT NOT NULL REFERENCES maintenance_records(id),
 actor TEXT NOT NULL REFERENCES accounts(code), changed_at TEXT NOT NULL,
 before_doc TEXT, after_doc TEXT NOT NULL
);
