CREATE TABLE environment_sources (
 country_id TEXT NOT NULL REFERENCES countries(id), source_key TEXT NOT NULL,
 payload TEXT NOT NULL CHECK(json_valid(payload)), PRIMARY KEY(country_id,source_key)
);
CREATE TABLE environment_photos (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL,
 uploader TEXT NOT NULL REFERENCES accounts(code), mime TEXT NOT NULL CHECK(mime IN('image/png','image/jpeg','image/webp')),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE environment_templates (
 country_id TEXT NOT NULL, department_id TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0),
 payload TEXT NOT NULL CHECK(json_valid(payload)), PRIMARY KEY(country_id,department_id),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE environment_records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, department_id TEXT NOT NULL, day TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision>0), payload TEXT NOT NULL CHECK(json_valid(payload)),
 UNIQUE(country_id,department_id,day), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE environment_audit (
 country_id TEXT NOT NULL, department_id TEXT NOT NULL, target TEXT NOT NULL, revision INTEGER NOT NULL,
 actor TEXT NOT NULL REFERENCES accounts(code), operation TEXT NOT NULL, changed_at TEXT NOT NULL,
 before_json TEXT, after_json TEXT NOT NULL, PRIMARY KEY(country_id,department_id,target,revision),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
