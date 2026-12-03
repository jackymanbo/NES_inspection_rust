CREATE TABLE maintenance_equipment_identity (
 record_id TEXT PRIMARY KEY REFERENCES maintenance_records(id) ON DELETE CASCADE,
 identity TEXT NOT NULL CHECK(json_type(identity)='object')
);

INSERT INTO maintenance_equipment_identity(record_id,identity)
 SELECT r.id,e.identity FROM maintenance_records r
 JOIN daily_catalog_labels e ON e.id=r.equipment_id AND e.country_id=r.country_id;

CREATE TRIGGER maintenance_identity_on_insert AFTER INSERT ON maintenance_records
BEGIN
 INSERT INTO maintenance_equipment_identity(record_id,identity) VALUES(NEW.id,
  (SELECT identity FROM daily_catalog_labels WHERE id=NEW.equipment_id AND country_id=NEW.country_id));
END;

CREATE TRIGGER maintenance_identity_immutable BEFORE UPDATE ON maintenance_equipment_identity
BEGIN
 SELECT RAISE(ABORT,'record equipment identity cannot be changed');
END;
