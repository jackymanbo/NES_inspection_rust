CREATE TABLE legacy_form_photo_objects (
    id TEXT PRIMARY KEY,
    country_id TEXT NOT NULL REFERENCES countries(id),
    uploader TEXT NOT NULL REFERENCES accounts(code),
    original_name TEXT NOT NULL,
    object_path TEXT NOT NULL,
    mime TEXT NOT NULL CHECK(mime IN ('image/jpeg','image/png','image/webp')),
    size_bytes INTEGER NOT NULL CHECK(size_bytes BETWEEN 1 AND 2000000),
    sha256 TEXT NOT NULL CHECK(length(sha256)=64),
    created_at TEXT NOT NULL,
    UNIQUE(country_id,object_path)
);
