CREATE TABLE fire_records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL, kind INTEGER NOT NULL CHECK(kind IN(1,2,3)),
 period TEXT NOT NULL, area TEXT NOT NULL, status TEXT NOT NULL CHECK(status IN('draft','submitted','confirmed')),
 revision INTEGER NOT NULL CHECK(revision>0), payload TEXT NOT NULL CHECK(json_valid(payload)),
 UNIQUE(country_id,department_id,kind,period,area), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE INDEX fire_periods ON fire_records(country_id,kind,period,department_id);
CREATE TABLE fire_audit (
 id INTEGER PRIMARY KEY, record_id TEXT NOT NULL REFERENCES fire_records(id), actor TEXT NOT NULL REFERENCES accounts(code),
 operation TEXT NOT NULL, revision INTEGER NOT NULL, before_json TEXT, after_json TEXT NOT NULL,
 changed_at TEXT NOT NULL, UNIQUE(record_id,revision)
);
INSERT INTO resource_grants(account_code,country_id,department_id,resource,can_view,can_create,can_edit,can_approve)
 SELECT account_code,'TW','dept','environment',1,1,1,1 FROM country_grants WHERE account_code='supervisor' AND country_id='TW' AND role='supervisor'
 AND EXISTS (SELECT 1 FROM departments WHERE id='dept' AND country_id='TW') ON CONFLICT DO NOTHING;
