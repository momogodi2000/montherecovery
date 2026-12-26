-- Version 2: duplicate grouping (REC-05) and verified export receipts (FOR-01).
ALTER TABLE candidates ADD COLUMN digest TEXT;
CREATE INDEX idx_candidates_digest ON candidates(job_id,digest);
CREATE TABLE exports (
 id INTEGER PRIMARY KEY,
 job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
 name TEXT NOT NULL,
 bytes INTEGER NOT NULL CHECK(bytes>=0),
 sha256 TEXT CHECK(sha256 IS NULL OR length(sha256)=64),
 error TEXT,
 utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
PRAGMA user_version=2;
