CREATE TABLE calendar_equipment_eligibility (
 equipment_id TEXT PRIMARY KEY REFERENCES equipment(id) ON DELETE CASCADE, eligible_at INTEGER NOT NULL
);
CREATE TABLE calendar_assignment_eligibility (
 equipment_id TEXT PRIMARY KEY REFERENCES equipment(id) ON DELETE CASCADE, eligible_at INTEGER NOT NULL
);
INSERT INTO calendar_equipment_eligibility SELECT id,unixepoch() FROM equipment;
INSERT INTO calendar_assignment_eligibility SELECT equipment_id,unixepoch() FROM assignments WHERE kind='daily';
CREATE TRIGGER calendar_equipment_insert AFTER INSERT ON equipment BEGIN
 INSERT INTO calendar_equipment_eligibility VALUES(NEW.id,unixepoch());
END;
CREATE TRIGGER calendar_assignment_insert AFTER INSERT ON assignments WHEN NEW.kind='daily' BEGIN
 INSERT INTO calendar_assignment_eligibility VALUES(NEW.equipment_id,unixepoch());
END;
CREATE TRIGGER calendar_assignment_update AFTER UPDATE OF form_id ON assignments WHEN NEW.kind='daily' AND OLD.form_id<>NEW.form_id BEGIN
 UPDATE calendar_assignment_eligibility SET eligible_at=unixepoch() WHERE equipment_id=NEW.equipment_id;
END;
CREATE TRIGGER calendar_assignment_delete AFTER DELETE ON assignments WHEN OLD.kind='daily' BEGIN
 DELETE FROM calendar_assignment_eligibility WHERE equipment_id=OLD.equipment_id;
END;
CREATE TABLE company_calendars (
 country_id TEXT PRIMARY KEY REFERENCES countries(id), timezone TEXT NOT NULL,
 enabled INTEGER NOT NULL CHECK(enabled IN(0,1)), weekends_off INTEGER NOT NULL CHECK(weekends_off IN(0,1)),
 effective_date TEXT NOT NULL, revision INTEGER NOT NULL, last_run_at TEXT
);
CREATE TABLE company_calendar_days (
 country_id TEXT NOT NULL REFERENCES company_calendars(country_id), day TEXT NOT NULL,
 kind TEXT NOT NULL CHECK(kind IN('holiday','workday')), label TEXT NOT NULL,
 PRIMARY KEY(country_id,day)
);
CREATE TABLE company_calendar_audit (
 id INTEGER PRIMARY KEY, country_id TEXT NOT NULL REFERENCES company_calendars(country_id),
 actor TEXT NOT NULL REFERENCES accounts(code), previous TEXT NOT NULL CHECK(json_valid(previous)),
 next TEXT NOT NULL CHECK(json_valid(next)), changed_at TEXT NOT NULL
);
CREATE TABLE calendar_auto_stops (
 id INTEGER PRIMARY KEY, country_id TEXT NOT NULL REFERENCES company_calendars(country_id),
 equipment_id TEXT NOT NULL, day TEXT NOT NULL, reason TEXT NOT NULL CHECK(reason IN('weekend','holiday')),
 holiday_label TEXT NOT NULL, timezone TEXT NOT NULL, due_at TEXT NOT NULL, created_at TEXT NOT NULL,
 calendar_revision INTEGER NOT NULL, revoked_at TEXT, revoked_reason TEXT CHECK(revoked_reason IN('inspection_entered','calendar_changed')),
 FOREIGN KEY(equipment_id,country_id) REFERENCES equipment(id,country_id)
);
CREATE UNIQUE INDEX calendar_one_live_stop ON calendar_auto_stops(country_id,equipment_id,day) WHERE revoked_at IS NULL;
CREATE INDEX calendar_record_slot ON records(country_id,equipment_id,day);
CREATE TRIGGER calendar_stop_on_record_insert AFTER INSERT ON records BEGIN
 UPDATE calendar_auto_stops SET revoked_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),revoked_reason='inspection_entered'
 WHERE country_id=NEW.country_id AND equipment_id=NEW.equipment_id AND day=NEW.day AND revoked_at IS NULL;
END;
CREATE TRIGGER calendar_stop_on_record_move AFTER UPDATE OF country_id,equipment_id,day ON records BEGIN
 UPDATE calendar_auto_stops SET revoked_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),revoked_reason='inspection_entered'
 WHERE country_id=NEW.country_id AND equipment_id=NEW.equipment_id AND day=NEW.day AND revoked_at IS NULL;
END;
