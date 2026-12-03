CREATE TABLE navigation_settings (
 country_id TEXT PRIMARY KEY REFERENCES countries(id), config TEXT NOT NULL CHECK(json_valid(config)), revision INTEGER NOT NULL CHECK(revision>0),
 updated_by TEXT NOT NULL REFERENCES accounts(code), updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
