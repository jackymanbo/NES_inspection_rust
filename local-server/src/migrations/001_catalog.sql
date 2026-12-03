CREATE TABLE countries(id TEXT PRIMARY KEY);
CREATE TABLE departments(id TEXT PRIMARY KEY,country_id TEXT NOT NULL REFERENCES countries(id),body TEXT NOT NULL CHECK(json_valid(body)), UNIQUE(id,country_id));
CREATE TABLE equipment(id TEXT PRIMARY KEY,country_id TEXT NOT NULL,department_id TEXT NOT NULL,code TEXT NOT NULL,body TEXT NOT NULL CHECK(json_valid(body)), UNIQUE(country_id,code), UNIQUE(id,country_id), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id));
CREATE TABLE equipment_groups(id TEXT PRIMARY KEY,country_id TEXT NOT NULL,department_id TEXT NOT NULL,body TEXT NOT NULL CHECK(json_valid(body)), FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id));
CREATE TABLE forms(id TEXT PRIMARY KEY,country_id TEXT NOT NULL REFERENCES countries(id),kind TEXT NOT NULL,UNIQUE(id,country_id,kind));
CREATE TABLE form_versions(form_id TEXT NOT NULL REFERENCES forms(id),version TEXT NOT NULL,body TEXT NOT NULL CHECK(json_valid(body)),is_current INTEGER NOT NULL CHECK(is_current IN (0,1)),PRIMARY KEY(form_id,version));
CREATE UNIQUE INDEX one_current_form_version ON form_versions(form_id) WHERE is_current=1;
CREATE TABLE assignments(equipment_id TEXT NOT NULL,form_id TEXT NOT NULL,country_id TEXT NOT NULL,kind TEXT NOT NULL,PRIMARY KEY(equipment_id,kind), FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id),FOREIGN KEY(form_id,country_id,kind) REFERENCES forms(id,country_id,kind));
INSERT INTO countries VALUES ('TW'),('VM'),('MX');
