CREATE TABLE form_reference_photos (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL REFERENCES countries(id),
 form_id TEXT NOT NULL REFERENCES forms(id), uploader TEXT NOT NULL REFERENCES accounts(code),
 mime TEXT NOT NULL CHECK(mime IN ('image/jpeg','image/png','image/webp')),
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX form_reference_owner ON form_reference_photos(country_id,form_id,uploader);
