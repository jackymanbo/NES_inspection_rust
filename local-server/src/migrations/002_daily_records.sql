ALTER TABLE records RENAME TO legacy_records;
CREATE TABLE records (
 id TEXT PRIMARY KEY, country_id TEXT NOT NULL, equipment_id TEXT NOT NULL,
 form_id TEXT NOT NULL, form_version TEXT NOT NULL, kind TEXT NOT NULL DEFAULT 'daily' CHECK(kind='daily'),
 day TEXT NOT NULL, shift TEXT NOT NULL CHECK(shift IN ('day','night')), created TEXT NOT NULL,
 actor TEXT NOT NULL REFERENCES accounts(code), inspector_name TEXT NOT NULL,
 overall TEXT NOT NULL CHECK(overall IN ('normal','abnormal')),
 status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
 reviewer TEXT REFERENCES accounts(code), reviewed TEXT,
 UNIQUE(equipment_id,day,shift),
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
INSERT INTO records(id,country_id,equipment_id,form_id,form_version,day,shift,created,actor,inspector_name,overall,status,reviewer,reviewed)
 SELECT id,'TW','eq','daily','v1',day,shift,created,actor,inspector_name,CASE result WHEN 'normal' THEN 'normal' ELSE 'abnormal' END,status,reviewer,reviewed FROM legacy_records;
INSERT INTO record_answers SELECT id,0,(SELECT json_extract(body,'$.items[0]') FROM form_versions WHERE form_id='daily' AND version='v1'),result,note,photo,mime FROM legacy_records;
DROP TABLE legacy_records;
