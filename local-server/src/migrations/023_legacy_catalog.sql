ALTER TABLE legacy_import_rows ADD COLUMN source_detail TEXT CHECK(source_detail IS NULL OR json_valid(source_detail));
