CREATE TABLE legacy_environment_defaults (
    country_id TEXT PRIMARY KEY REFERENCES countries(id),
    payload TEXT NOT NULL CHECK(json_valid(payload))
);
