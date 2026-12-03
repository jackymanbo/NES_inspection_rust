CREATE TABLE resource_grants (
 account_code TEXT NOT NULL, country_id TEXT NOT NULL, department_id TEXT NOT NULL, resource TEXT NOT NULL,
 can_view INTEGER NOT NULL CHECK(can_view IN(0,1)), can_create INTEGER NOT NULL CHECK(can_create IN(0,1)), can_edit INTEGER NOT NULL CHECK(can_edit IN(0,1)),
 CHECK(can_view=1 OR (can_create=0 AND can_edit=0)),
 PRIMARY KEY(account_code,country_id,department_id,resource),
 FOREIGN KEY(account_code,country_id) REFERENCES country_grants(account_code,country_id) ON DELETE CASCADE,
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE scale_months (
 country_id TEXT NOT NULL, department_id TEXT NOT NULL, month TEXT NOT NULL, document TEXT NOT NULL CHECK(json_valid(document)),
 revision INTEGER NOT NULL CHECK(revision>0), updated_by TEXT NOT NULL REFERENCES accounts(code), updated_at TEXT NOT NULL,
 PRIMARY KEY(country_id,department_id,month), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE scale_audit (
 id INTEGER PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL, month TEXT NOT NULL,
 actor TEXT NOT NULL REFERENCES accounts(code), revision INTEGER NOT NULL, before_doc TEXT, after_doc TEXT NOT NULL, changed_at TEXT NOT NULL,
 FOREIGN KEY(country_id,department_id,month) REFERENCES scale_months(country_id,department_id,month)
);
