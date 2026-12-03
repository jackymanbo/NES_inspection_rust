CREATE TABLE scrap_months (
 id TEXT PRIMARY KEY,country_id TEXT NOT NULL,department_id TEXT NOT NULL,month TEXT NOT NULL,currency TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision>0),payload TEXT NOT NULL CHECK(json_valid(payload)),
 UNIQUE(country_id,department_id,month),FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE INDEX scrap_month_quote_scope ON scrap_months(country_id,month,currency);
CREATE TABLE scrap_quote_sheets (
 country_id TEXT NOT NULL REFERENCES countries(id),month TEXT NOT NULL,currency TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision>0),payload TEXT NOT NULL CHECK(json_valid(payload)),PRIMARY KEY(country_id,month,currency)
);
CREATE TABLE scrap_department_merges (
 country_id TEXT NOT NULL,primary_department TEXT NOT NULL,secondary_department TEXT NOT NULL,
 CHECK(primary_department<>secondary_department),PRIMARY KEY(country_id,primary_department),UNIQUE(country_id,secondary_department),
 FOREIGN KEY(primary_department,country_id) REFERENCES departments(id,country_id),FOREIGN KEY(secondary_department,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE scrap_detail_numbers (
 id TEXT PRIMARY KEY,country_id TEXT NOT NULL,department_id TEXT NOT NULL,month TEXT NOT NULL,group_key TEXT NOT NULL CHECK(json_valid(group_key)),
 serial INTEGER NOT NULL CHECK(serial>0),reference TEXT NOT NULL UNIQUE,UNIQUE(country_id,month,serial),UNIQUE(country_id,department_id,month,group_key),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE scrap_delete_grants (
 account_code TEXT NOT NULL,country_id TEXT NOT NULL,department_id TEXT NOT NULL,PRIMARY KEY(account_code,country_id,department_id),
 FOREIGN KEY(account_code,country_id) REFERENCES country_grants(account_code,country_id) ON DELETE CASCADE,
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
CREATE TABLE scrap_audit (
 id INTEGER PRIMARY KEY,country_id TEXT NOT NULL REFERENCES countries(id),actor TEXT NOT NULL REFERENCES accounts(code),operation TEXT NOT NULL,
 target TEXT NOT NULL,revision INTEGER NOT NULL,changed_at TEXT NOT NULL,before_json TEXT,after_json TEXT NOT NULL,
 UNIQUE(country_id,target,revision)
);
