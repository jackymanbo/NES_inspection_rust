ALTER TABLE accounts ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0,1));
ALTER TABLE accounts ADD COLUMN auth_version INTEGER NOT NULL DEFAULT 1 CHECK(auth_version>0);
CREATE TABLE country_grants (
 account_code TEXT NOT NULL REFERENCES accounts(code), country_id TEXT NOT NULL REFERENCES countries(id),
 department_id TEXT, role TEXT NOT NULL CHECK(role IN ('operator','supervisor','admin')),
 CHECK(department_id IS NOT NULL OR role IN ('supervisor','admin')),
 PRIMARY KEY(account_code,country_id),
 FOREIGN KEY(department_id,country_id) REFERENCES departments(id,country_id)
);
INSERT INTO country_grants SELECT code, id, NULL, role FROM accounts CROSS JOIN countries WHERE role IN ('admin','supervisor');
INSERT INTO country_grants SELECT code, 'TW', 'dept', 'operator' FROM accounts WHERE role='operator';
