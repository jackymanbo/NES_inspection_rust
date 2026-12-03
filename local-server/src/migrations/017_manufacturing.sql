CREATE TABLE manufacturing_plants (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL REFERENCES countries(id), code TEXT NOT NULL,
 name TEXT NOT NULL CHECK(json_valid(name)), scope TEXT NOT NULL CHECK(json_valid(scope)),
 is_active INTEGER NOT NULL CHECK(is_active IN(0,1)), sort_order INTEGER NOT NULL,
 revision INTEGER NOT NULL DEFAULT 1 CHECK(revision>0), updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 UNIQUE(country_id,code), UNIQUE(id,country_id)
);
CREATE TABLE manufacturing_plant_departments (
 plant_id TEXT NOT NULL, department_id TEXT NOT NULL, country_id TEXT NOT NULL, position INTEGER NOT NULL,
 PRIMARY KEY(plant_id,department_id), UNIQUE(plant_id,position),
 FOREIGN KEY(plant_id,country_id) REFERENCES manufacturing_plants(id,country_id),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE manufacturing_audit (
 id INTEGER PRIMARY KEY, country_id TEXT NOT NULL REFERENCES countries(id), actor TEXT NOT NULL REFERENCES accounts(code),
 operation TEXT NOT NULL, entity_id TEXT NOT NULL,
 before_body TEXT NOT NULL CHECK(json_valid(before_body)), after_body TEXT NOT NULL CHECK(json_valid(after_body)),
 updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
