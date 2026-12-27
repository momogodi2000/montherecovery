// SPDX-License-Identifier: GPL-3.0-or-later
//! One session as a versioned JSON file. Metadata only, like the database.
//! An imported file is untrusted: every field is bounded, and the medium's
//! fingerprint still has to match before anything can be read from it.
use super::{db, Result, Store};
use recovery_core::block::files::Extent;
use rusqlite::params;
use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 64 << 20;
const MAX_FILES: usize = 200_000;
const MAX_EXTENTS: usize = 4096;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Session {
    monthe_session: u32,
    mode: String,
    state: String,
    fingerprint: String,
    bytes: u64,
    sector: u32,
    offset: u64,
    files: Vec<File>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    offset: i64,
    ext: String,
    name: String,
    size: u64,
    modified: Option<String>,
    deleted: bool,
    extents: Vec<Extent>,
    status: String,
    reason: String,
    sha256: Option<String>,
}

fn valid(s: &Session) -> bool {
    let hex = |d: &str| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit());
    s.monthe_session == VERSION
        && matches!(s.mode.as_str(), "quick" | "deep")
        && matches!(
            s.state.as_str(),
            "done" | "paused" | "interrupted" | "cancelled" | "failed"
        )
        && hex(&s.fingerprint)
        && s.bytes > 0
        && s.bytes <= i64::MAX as u64
        && matches!(s.sector, 512 | 1024 | 2048 | 4096)
        && s.offset <= s.bytes
        && s.files.len() <= MAX_FILES
        && s.files.iter().all(|f| {
            f.name.len() <= 4096
                && f.ext.len() <= 4096
                && f.size <= i64::MAX as u64
                && f.modified.as_ref().is_none_or(|m| m.len() <= 40)
                && f.reason.len() <= 64
                && matches!(
                    f.status.as_str(),
                    "valid" | "partial" | "suspect" | "unverifiable"
                )
                && f.sha256.as_ref().is_none_or(|d| hex(d))
                && f.extents.len() <= MAX_EXTENTS
                && f.extents.iter().all(|e| {
                    e.offset
                        .checked_add(e.bytes)
                        .is_some_and(|end| end <= s.bytes)
                })
        })
}

impl Store {
    pub fn export_session(&self, job: i64) -> Result<Vec<u8>> {
        let meta = self
            .jobs()?
            .into_iter()
            .find(|j| j.id == job && j.state != "running" && j.state != "created")
            .ok_or("JOB_BUSY_OR_MISSING")?;
        if meta.count > MAX_FILES as u64 {
            return Err("PAGE_LIMIT");
        }
        let sector: u32 = self
            .0
            .query_row(
                "SELECT json_extract(s.geometry,'$.sector') FROM jobs j JOIN sources s ON s.id=j.source_id WHERE j.id=?",
                [job],
                |r| r.get(0),
            )
            .map_err(db)?;
        let mut query = self
            .0
            .prepare("SELECT offset,ext,name,size,modified,deleted,extents,status,reason,digest FROM candidates WHERE job_id=? ORDER BY id")
            .map_err(db)?;
        let files = query
            .query_map([job], |r| {
                let raw: String = r.get(6)?;
                Ok(File {
                    offset: r.get(0)?,
                    ext: r.get(1)?,
                    name: r.get(2)?,
                    size: r.get(3)?,
                    modified: r.get(4)?,
                    deleted: r.get(5)?,
                    extents: serde_json::from_str(&raw)
                        .map_err(|_| rusqlite::Error::InvalidQuery)?,
                    status: r.get(7)?,
                    reason: r.get(8)?,
                    sha256: r.get(9)?,
                })
            })
            .map_err(db)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db)?;
        let out = serde_json::to_vec(&Session {
            monthe_session: VERSION,
            mode: meta.mode,
            state: meta.state,
            fingerprint: meta.fingerprint,
            bytes: meta.size,
            sector,
            offset: meta.offset,
            files,
        })
        .map_err(|_| "SESSION_ERROR")?;
        if out.len() > MAX_BYTES {
            return Err("PAGE_LIMIT");
        }
        Ok(out)
    }

    /// Adds the session as a new one; an existing session is never replaced.
    pub fn import_session(&mut self, data: &[u8]) -> Result<i64> {
        if data.len() > MAX_BYTES {
            return Err("BAD_REQUEST");
        }
        let s: Session = serde_json::from_slice(data).map_err(|_| "BAD_REQUEST")?;
        if !valid(&s) {
            return Err("BAD_REQUEST");
        }
        let geometry = serde_json::json!({"bytes":s.bytes,"sector":s.sector}).to_string();
        let tx = self.0.transaction().map_err(db)?;
        tx.execute(
            "INSERT INTO sources(fingerprint,geometry) VALUES (?,?)",
            params![s.fingerprint, geometry],
        )
        .map_err(db)?;
        let source = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO jobs(source_id,kind,state,mode) VALUES (?,'scan',?,?)",
            params![source, s.state, s.mode],
        )
        .map_err(db)?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO checkpoints VALUES (?,?,1)",
            params![id, s.offset],
        )
        .map_err(db)?;
        {
            let mut insert = tx
                .prepare("INSERT OR IGNORE INTO candidates(job_id,offset,ext,name,size,modified,deleted,extents,status,reason,digest) VALUES (?,?,?,?,?,?,?,?,?,?,?)")
                .map_err(db)?;
            for f in &s.files {
                let extents = serde_json::to_string(&f.extents).map_err(|_| "SESSION_ERROR")?;
                insert
                    .execute(params![
                        id, f.offset, f.ext, f.name, f.size, f.modified, f.deleted, extents,
                        f.status, f.reason, f.sha256
                    ])
                    .map_err(db)?;
            }
        }
        tx.execute(
            "INSERT INTO events(job_id,code) VALUES (?,'imported')",
            [id],
        )
        .map_err(db)?;
        tx.commit().map_err(db)?;
        Ok(id)
    }
}
