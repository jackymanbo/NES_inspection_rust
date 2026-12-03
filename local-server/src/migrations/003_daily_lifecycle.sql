ALTER TABLE record_answers RENAME TO previous_answers;
ALTER TABLE records RENAME TO previous_records;
CREATE TABLE records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, equipment_id TEXT NOT NULL,
 form_id TEXT NOT NULL, form_version TEXT NOT NULL, kind TEXT NOT NULL DEFAULT 'daily' CHECK(kind='daily'),
 day TEXT NOT NULL, shift TEXT NOT NULL CHECK(shift IN ('day','night')), created TEXT NOT NULL,
 actor TEXT NOT NULL REFERENCES accounts(code), inspector_name TEXT NOT NULL,
 overall TEXT NOT NULL CHECK(overall IN ('normal','abnormal')),
 status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
 reviewer TEXT REFERENCES accounts(code), reviewed TEXT,
 is_draft INTEGER NOT NULL DEFAULT 0 CHECK(is_draft IN (0,1)),
 FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id),
 FOREIGN KEY(form_id,country_id,kind) REFERENCES forms(id,country_id,kind),
 FOREIGN KEY(form_id,form_version) REFERENCES form_versions(form_id,version)
);
CREATE TABLE record_answers (
 record_id TEXT NOT NULL REFERENCES records(id) ON DELETE CASCADE,
 position INTEGER NOT NULL CHECK(position>=0), item TEXT NOT NULL CHECK(json_valid(item)),
 value TEXT NOT NULL, note TEXT NOT NULL, photo TEXT, mime TEXT,
 CHECK((photo IS NULL)=(mime IS NULL)), PRIMARY KEY(record_id,position)
);
INSERT INTO records(id,country_id,equipment_id,form_id,form_version,kind,day,shift,created,actor,inspector_name,overall,status,reviewer,reviewed)
 SELECT id,country_id,equipment_id,form_id,form_version,kind,day,shift,created,actor,inspector_name,overall,status,reviewer,reviewed FROM previous_records;
INSERT INTO record_answers SELECT * FROM previous_answers;
DROP TABLE previous_answers;
DROP TABLE previous_records;
CREATE UNIQUE INDEX active_daily_slot ON records(equipment_id,day,shift) WHERE is_draft=0 AND status<>'rejected';
CREATE INDEX daily_slot_history ON records(equipment_id,day,shift,created);
CREATE TABLE daily_receipts (
 country_id TEXT NOT NULL REFERENCES countries(id), actor TEXT NOT NULL REFERENCES accounts(code),
 action TEXT NOT NULL, request_id TEXT NOT NULL, digest BLOB NOT NULL CHECK(length(digest)=32),
 response TEXT NOT NULL CHECK(json_valid(response)), PRIMARY KEY(country_id,actor,action,request_id)
);
