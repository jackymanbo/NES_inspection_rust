PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS accounts(code TEXT PRIMARY KEY, role TEXT NOT NULL, hash TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS config(id INTEGER PRIMARY KEY CHECK(id=1), workspace TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS records(id TEXT PRIMARY KEY, day TEXT NOT NULL, shift TEXT NOT NULL, created TEXT NOT NULL, actor TEXT NOT NULL REFERENCES accounts(code), inspector_name TEXT NOT NULL, result TEXT NOT NULL, note TEXT NOT NULL, photo TEXT, mime TEXT, status TEXT NOT NULL DEFAULT 'pending', reviewer TEXT REFERENCES accounts(code), reviewed TEXT, UNIQUE(day,shift));
