CREATE TABLE legacy_import_rows (
    source_country TEXT NOT NULL REFERENCES countries(id),
    source_table TEXT NOT NULL,
    source_key TEXT NOT NULL,
    mapped_key TEXT NOT NULL,
    row_sha256 TEXT NOT NULL CHECK(length(row_sha256)=64),
    export_sha256 TEXT NOT NULL CHECK(length(export_sha256)=64),
    exported_at TEXT NOT NULL,
    imported_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY(source_country,source_table,source_key)
);
