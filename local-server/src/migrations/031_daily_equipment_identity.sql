CREATE VIEW daily_catalog_labels AS
 SELECT id,country_id,json_object('equipment_code',code,
   'name_zh',json_extract(body,'$.name_zh'),'name_en',json_extract(body,'$.name_en'),
   'name_es',json_extract(body,'$.name_es'),'name_vi',json_extract(body,'$.name_vi'),
   'equipment_group_id',json_extract(body,'$.equipment_group_id')) AS identity
 FROM equipment;

CREATE TABLE daily_equipment_identity (
 record_id TEXT PRIMARY KEY REFERENCES records(id) ON DELETE CASCADE,
 identity TEXT NOT NULL CHECK(json_type(identity)='object')
);

INSERT INTO daily_equipment_identity(record_id,identity)
 SELECT r.id,e.identity FROM records r
 JOIN daily_catalog_labels e ON e.id=r.equipment_id AND e.country_id=r.country_id;

CREATE TRIGGER daily_identity_on_insert AFTER INSERT ON records
BEGIN
 INSERT INTO daily_equipment_identity(record_id,identity) VALUES(NEW.id,
  (SELECT identity FROM daily_catalog_labels WHERE id=NEW.equipment_id AND country_id=NEW.country_id));
END;

CREATE TRIGGER daily_identity_immutable BEFORE UPDATE ON daily_equipment_identity
BEGIN
 SELECT RAISE(ABORT,'record equipment identity cannot be changed');
END;
