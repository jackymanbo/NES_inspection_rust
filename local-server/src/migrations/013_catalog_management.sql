CREATE TABLE catalog_audit (
 id INTEGER PRIMARY KEY, country_id TEXT NOT NULL REFERENCES countries(id),
 actor TEXT NOT NULL REFERENCES accounts(code), action TEXT NOT NULL, target TEXT NOT NULL,
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 before_doc TEXT, after_doc TEXT
);
