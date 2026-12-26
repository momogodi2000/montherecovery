-- D3 pp. 9–10. Store metadata only. Source paths are deliberately omitted.
CREATE TABLE sources (
 id INTEGER PRIMARY KEY,
 fingerprint TEXT NOT NULL,
 geometry TEXT NOT NULL CHECK(json_valid(geometry))
);
CREATE TABLE jobs (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 kind TEXT NOT NULL CHECK(kind IN ('scan','image','export','migrate','erase')),
 state TEXT NOT NULL CHECK(state IN ('created','running','paused','interrupted','done','cancelled','failed','indeterminate')),
 source_id INTEGER NOT NULL REFERENCES sources(id),
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 mode TEXT NOT NULL CHECK(mode IN ('quick','deep'))
);
CREATE TABLE checkpoints (
 job_id INTEGER PRIMARY KEY REFERENCES jobs(id) ON DELETE CASCADE,
 offset INTEGER NOT NULL CHECK(offset>=0),
 version INTEGER NOT NULL
);
CREATE TABLE candidates (
 id INTEGER PRIMARY KEY,
 job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
 offset INTEGER NOT NULL,
 ext TEXT NOT NULL,
 name TEXT NOT NULL,
 size INTEGER NOT NULL CHECK(size>=0),
 modified TEXT,
 deleted INTEGER NOT NULL,
 extents TEXT NOT NULL CHECK(json_valid(extents)),
 status TEXT NOT NULL CHECK(status IN ('valid','partial','suspect','unverifiable')),
 reason TEXT NOT NULL,
 UNIQUE(job_id,offset,ext)
);
CREATE INDEX idx_candidates_page ON candidates(job_id,status,id);
CREATE INDEX idx_job_page ON candidates(job_id,id);
CREATE TABLE events (
 id INTEGER PRIMARY KEY,
 job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
 timestamp TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 code TEXT NOT NULL
);
CREATE TABLE reports (
 id INTEGER PRIMARY KEY,
 job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
 digest TEXT NOT NULL CHECK(length(digest)=64)
);
PRAGMA user_version=1;
