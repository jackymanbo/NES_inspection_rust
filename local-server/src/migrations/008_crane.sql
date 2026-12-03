CREATE TABLE crane_templates (
 equipment_id TEXT NOT NULL, country_id TEXT NOT NULL, items TEXT NOT NULL CHECK(json_valid(items)),
 revision INTEGER NOT NULL CHECK(revision>0), PRIMARY KEY(equipment_id,country_id),
 FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id)
);
CREATE TABLE crane_records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL, equipment_id TEXT NOT NULL,
 kind TEXT NOT NULL CHECK(kind IN('daily','monthly')), period_date TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0),
 payload TEXT NOT NULL CHECK(json_valid(payload)), UNIQUE(country_id,equipment_id,kind,period_date),
 FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE crane_audit (
 record_id TEXT NOT NULL REFERENCES crane_records(id), revision INTEGER NOT NULL, actor TEXT NOT NULL REFERENCES accounts(code),
 changed_at TEXT NOT NULL, before_json TEXT, after_json TEXT NOT NULL, PRIMARY KEY(record_id,revision)
);
