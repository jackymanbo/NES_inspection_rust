ALTER TABLE legacy_history RENAME TO legacy_history_v28;
CREATE TABLE legacy_history (
    seq INTEGER PRIMARY KEY,
    country_id TEXT NOT NULL REFERENCES countries(id),
    source_table TEXT NOT NULL CHECK(source_table IN ('audit_logs','import_jobs','preventive_maintenance_plans','preventive_maintenance_records')),
    source_key TEXT NOT NULL,
    source_actor TEXT,
    actor_code TEXT REFERENCES accounts(code),
    body TEXT NOT NULL CHECK(json_valid(body) AND json_type(body)='object'),
    excluded_photo_count INTEGER NOT NULL CHECK(excluded_photo_count>=0),
    UNIQUE(country_id,source_table,source_key)
);
INSERT INTO legacy_history SELECT * FROM legacy_history_v28;
DROP TABLE legacy_history_v28;
CREATE INDEX legacy_history_page ON legacy_history(country_id,source_table,seq);
