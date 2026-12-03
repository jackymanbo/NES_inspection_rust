ALTER TABLE resource_grants ADD COLUMN can_approve INTEGER NOT NULL DEFAULT 0 CHECK(can_approve IN(0,1) AND (can_view=1 OR can_approve=0));
CREATE TABLE cadre_templates (
 country_id TEXT NOT NULL, department_id TEXT NOT NULL, month TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision>0), items TEXT NOT NULL CHECK(json_valid(items)),
 PRIMARY KEY(country_id,department_id,month), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE cadre_records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL, day TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision>0), payload TEXT NOT NULL CHECK(json_valid(payload)),
 UNIQUE(country_id,department_id,day), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE cadre_audit (
 id INTEGER PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL, actor TEXT NOT NULL REFERENCES accounts(code),
 operation TEXT NOT NULL, target TEXT NOT NULL, before_json TEXT, after_json TEXT NOT NULL, changed_at TEXT NOT NULL,
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
INSERT INTO resource_grants(account_code,country_id,department_id,resource,can_view,can_create,can_edit,can_approve)
 SELECT g.account_code,'TW','dept',r.resource,1,1,1,r.approve FROM country_grants g CROSS JOIN
 (SELECT 'cadre' resource,1 approve UNION ALL SELECT 'cadre_settings',0) r
 WHERE g.account_code='supervisor' AND g.country_id='TW' AND g.role='supervisor' AND EXISTS(SELECT 1 FROM departments WHERE id='dept' AND country_id='TW')
 ON CONFLICT DO NOTHING;
