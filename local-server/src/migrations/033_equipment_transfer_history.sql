CREATE TABLE equipment_transfer_history (
    country_id TEXT NOT NULL,
    equipment_id TEXT NOT NULL,
    effective_on TEXT NOT NULL CHECK(length(effective_on)=10 AND effective_on>='2000-01-01' AND date(effective_on,'+0 days') IS effective_on),
    source_department_id TEXT NOT NULL,
    destination_department_id TEXT NOT NULL CHECK(destination_department_id<>source_department_id),
    initiated_by TEXT NOT NULL REFERENCES accounts(code),
    applied_at TEXT NOT NULL DEFAULT(strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY(country_id,equipment_id,effective_on),
    FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id),
    FOREIGN KEY(source_department_id,country_id) REFERENCES departments(id,country_id),
    FOREIGN KEY(destination_department_id,country_id) REFERENCES departments(id,country_id)
);

CREATE TRIGGER equipment_transfer_history_immutable_update BEFORE UPDATE ON equipment_transfer_history
BEGIN
    SELECT RAISE(ABORT, 'applied equipment transfer cannot be changed');
END;

CREATE TRIGGER equipment_transfer_history_immutable_delete BEFORE DELETE ON equipment_transfer_history
BEGIN
    SELECT RAISE(ABORT, 'applied equipment transfer cannot be deleted');
END;
