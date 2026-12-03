CREATE TABLE legacy_scrap_counter_floor (
  country_id TEXT NOT NULL REFERENCES countries(id),
  month TEXT NOT NULL,
  last_number INTEGER NOT NULL CHECK(last_number>0),
  PRIMARY KEY(country_id,month)
);
