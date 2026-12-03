ALTER TABLE records ADD COLUMN is_backfill INTEGER NOT NULL DEFAULT 0 CHECK(is_backfill IN (0,1));
ALTER TABLE records ADD COLUMN backfill_reason TEXT NOT NULL DEFAULT '';
ALTER TABLE records ADD COLUMN reviewer_name TEXT;
ALTER TABLE records ADD COLUMN review_note TEXT;
CREATE TABLE daily_audit (
 id INTEGER PRIMARY KEY, record_id TEXT NOT NULL REFERENCES records(id), actor TEXT NOT NULL REFERENCES accounts(code),
 operation TEXT NOT NULL, details TEXT NOT NULL CHECK(json_valid(details)),
 changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
INSERT OR IGNORE INTO resource_grants(account_code,country_id,department_id,resource,can_view,can_create,can_edit,can_approve)
 SELECT 'supervisor','TW','dept','daily',1,1,1,1
 WHERE EXISTS(SELECT 1 FROM country_grants WHERE account_code='supervisor' AND role='supervisor' AND country_id='TW')
 AND EXISTS(SELECT 1 FROM departments WHERE id='dept' AND country_id='TW');
