ALTER TABLE accounts ADD COLUMN home_country TEXT NOT NULL DEFAULT 'TW' CHECK(home_country IN('TW','VM','MX'));
ALTER TABLE accounts ADD COLUMN full_name TEXT NOT NULL DEFAULT '';
ALTER TABLE accounts ADD COLUMN must_change_password INTEGER NOT NULL DEFAULT 0 CHECK(must_change_password IN(0,1));
CREATE TABLE account_audit (
 id INTEGER PRIMARY KEY, actor TEXT NOT NULL REFERENCES accounts(code), target TEXT NOT NULL REFERENCES accounts(code),
 country_id TEXT NOT NULL REFERENCES countries(id), operation TEXT NOT NULL, detail TEXT NOT NULL CHECK(json_valid(detail)),
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

