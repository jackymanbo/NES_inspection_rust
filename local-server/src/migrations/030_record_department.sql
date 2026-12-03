ALTER TABLE records ADD COLUMN owning_department_id TEXT REFERENCES departments(id);
UPDATE records SET owning_department_id=(SELECT e.department_id FROM equipment e
    WHERE e.id=records.equipment_id AND e.country_id=records.country_id);
CREATE INDEX daily_owning_department ON records(country_id,owning_department_id);

CREATE TRIGGER daily_owner_country_on_insert BEFORE INSERT ON records
WHEN NEW.owning_department_id IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM departments d WHERE d.id=NEW.owning_department_id AND d.country_id=NEW.country_id
)
BEGIN
    SELECT RAISE(ABORT, 'invalid record department');
END;

CREATE TRIGGER daily_owner_immutable BEFORE UPDATE OF owning_department_id, country_id, equipment_id ON records
WHEN NEW.country_id IS NOT OLD.country_id OR NEW.equipment_id IS NOT OLD.equipment_id
    OR (OLD.owning_department_id IS NOT NULL AND NEW.owning_department_id IS NOT OLD.owning_department_id)
    OR NOT EXISTS (
        SELECT 1 FROM departments d WHERE d.id=NEW.owning_department_id AND d.country_id=NEW.country_id
    )
BEGIN
    SELECT RAISE(ABORT, 'record department or identity cannot be changed');
END;

CREATE TRIGGER daily_owner_on_insert AFTER INSERT ON records
WHEN NEW.owning_department_id IS NULL
BEGIN
    UPDATE records SET owning_department_id=(SELECT e.department_id FROM equipment e
        WHERE e.id=NEW.equipment_id AND e.country_id=NEW.country_id)
        WHERE id=NEW.id;
END;

ALTER TABLE maintenance_records ADD COLUMN owning_department_id TEXT REFERENCES departments(id);
UPDATE maintenance_records SET owning_department_id=(SELECT e.department_id FROM equipment e
    WHERE e.id=maintenance_records.equipment_id AND e.country_id=maintenance_records.country_id);
CREATE INDEX maintenance_owning_department ON maintenance_records(country_id,owning_department_id);

CREATE TRIGGER maintenance_owner_country_on_insert BEFORE INSERT ON maintenance_records
WHEN NEW.owning_department_id IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM departments d WHERE d.id=NEW.owning_department_id AND d.country_id=NEW.country_id
)
BEGIN
    SELECT RAISE(ABORT, 'invalid record department');
END;

CREATE TRIGGER maintenance_owner_immutable BEFORE UPDATE OF owning_department_id, country_id, equipment_id ON maintenance_records
WHEN NEW.country_id IS NOT OLD.country_id OR NEW.equipment_id IS NOT OLD.equipment_id
    OR (OLD.owning_department_id IS NOT NULL AND NEW.owning_department_id IS NOT OLD.owning_department_id)
    OR NOT EXISTS (
        SELECT 1 FROM departments d WHERE d.id=NEW.owning_department_id AND d.country_id=NEW.country_id
    )
BEGIN
    SELECT RAISE(ABORT, 'record department or identity cannot be changed');
END;

CREATE TRIGGER maintenance_owner_on_insert AFTER INSERT ON maintenance_records
WHEN NEW.owning_department_id IS NULL
BEGIN
    UPDATE maintenance_records SET owning_department_id=(SELECT e.department_id FROM equipment e
        WHERE e.id=NEW.equipment_id AND e.country_id=NEW.country_id)
        WHERE id=NEW.id;
END;
