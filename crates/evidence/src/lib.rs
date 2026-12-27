// SPDX-License-Identifier: GPL-3.0-or-later
//! Versioned local sessions. Only metadata is persisted.
pub mod report;
mod transfer;
use recovery_core::settings::ResourceMode;
use recovery_core::{
    block::{
        files::{invalid, Entry, Extent},
        sha256, BlockError, BlockSource,
    },
    carve, quick,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    path::Path,
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, &'static str>;
const DB: &str = "SESSION_ERROR";
fn db(_: rusqlite::Error) -> &'static str {
    DB
}
fn scan_error(e: BlockError) -> &'static str {
    match e {
        BlockError::Invalid(s) => s,
        BlockError::OutOfBounds { .. } => "OUT_OF_BOUNDS",
        BlockError::Io(_) => "DEVICE_GONE",
    }
}

#[derive(Clone, Serialize, Debug)]
pub struct Job {
    pub id: i64,
    pub state: String,
    pub mode: String,
    pub created: String,
    pub size: u64,
    pub offset: u64,
    pub count: u64,
    pub last_event: Option<String>,
    #[serde(skip_serializing)]
    pub fingerprint: String,
}
/// Only same-size candidates within this limit are hashed after enumeration.
const HASH_LIMIT: u64 = 16 << 20;
const PREVIEW_TEXT: u64 = 64 << 10;
const PREVIEW_IMAGE: u64 = 4 << 20;

#[derive(Serialize, Debug, Clone)]
pub struct ExportRecord {
    pub name: String,
    pub bytes: u64,
    pub sha256: Option<String>,
    pub error: Option<String>,
    pub utc: String,
}
#[derive(Serialize, Debug)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub reason: String,
    pub size: u64,
    pub modified: Option<String>,
    pub deleted: bool,
    pub offset: Option<u64>,
    pub ext: String,
    pub sha256: Option<String>,
    /// Number of candidates of this session with identical content, itself included.
    pub copies: u64,
}

/// What was observed about one file. Facts only: no score and no percentage.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Indicators {
    /// Separate ranges holding the content; 0 means no position is known.
    pub fragments: u64,
    /// Part of the space of this deleted file also belongs to an existing one.
    pub overwritten: bool,
}

pub fn fingerprint(src: &dyn BlockSource, key: &str) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(key.as_bytes());
    hash.update(src.len().to_le_bytes());
    hash.update(src.sector_size().to_le_bytes());
    let n = src.len().min(65536);
    let mut buf = vec![0; n as usize];
    for pos in [0, (src.len() - n) / 2, src.len() - n] {
        src.read_at(pos, &mut buf).map_err(scan_error)?;
        hash.update(&buf);
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// Check cancellation during traversal and file validation as well as between candidates.
struct Controlled<'a> {
    inner: &'a dyn BlockSource,
    signal: &'a dyn Fn() -> std::result::Result<(), BlockError>,
}
impl BlockSource for Controlled<'_> {
    fn sector_size(&self) -> u32 {
        self.inner.sector_size()
    }
    fn len(&self) -> u64 {
        self.inner.len()
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::result::Result<(), BlockError> {
        (self.signal)()?;
        self.inner.read_at(offset, buf)
    }
}

const COLUMNS: &str = "id,name,status,reason,size,modified,deleted,offset,ext,digest,CASE WHEN digest IS NULL THEN 1 ELSE (SELECT count(*) FROM candidates d WHERE d.job_id=c.job_id AND d.digest=c.digest) END";

fn item(r: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    let offset: i64 = r.get(7)?;
    Ok(Item {
        id: r.get(0)?,
        name: r.get(1)?,
        status: r.get(2)?,
        reason: r.get(3)?,
        size: r.get(4)?,
        modified: r.get(5)?,
        deleted: r.get(6)?,
        offset: u64::try_from(offset).ok(),
        ext: r.get(8)?,
        sha256: r.get(9)?,
        copies: r.get(10)?,
    })
}

pub struct Store(Connection);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut conn = Connection::open(path).map_err(db)?;
        conn.busy_timeout(Duration::from_secs(4)).map_err(db)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;PRAGMA secure_delete=ON; PRAGMA trusted_schema=OFF;",
        )
        .map_err(db)?;
        // Keep a consistent copy of an older database before changing its schema.
        let old: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db)?;
        if old == 1 {
            let backup = path.with_extension("v1.bak");
            if !backup.exists() {
                let name = backup.to_str().ok_or("INVALID_PATH")?;
                conn.execute("VACUUM INTO ?1", [name]).map_err(db)?;
            }
        }
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db)?;
        let version: i64 = tx
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db)?;
        match version {
            0 => {
                tx.execute_batch(include_str!("schema.sql")).map_err(db)?;
                tx.execute_batch(include_str!("schema_v2.sql"))
                    .map_err(db)?
            }
            1 => tx
                .execute_batch(include_str!("schema_v2.sql"))
                .map_err(db)?,
            2 => (),
            _ => return Err("SCHEMA_VERSION"),
        }
        tx.execute_batch("CREATE INDEX IF NOT EXISTS idx_job_size ON candidates(job_id,size)")
            .map_err(db)?;
        tx.commit().map_err(db)?;
        Ok(Self(conn))
    }
    /// Called once by the application's single instance before accepting any task.
    pub fn interrupt(&self) -> Result<()> {
        self.0
            .execute(
                "UPDATE jobs SET state='interrupted' WHERE state='running'",
                [],
            )
            .map_err(db)?;
        Ok(())
    }
    pub fn create(&mut self, src: &dyn BlockSource, key: &str, mode: &str) -> Result<i64> {
        if !matches!(mode, "deep" | "quick") || src.is_empty() || src.len() > i64::MAX as u64 {
            return Err("INVALID_SCAN");
        }
        let identity = fingerprint(src, key)?;
        let geometry =
            serde_json::json!({"bytes":src.len(),"sector":src.sector_size()}).to_string();
        let tx = self.0.transaction().map_err(db)?;
        tx.execute(
            "INSERT INTO sources(fingerprint,geometry) VALUES (?,?)",
            params![identity, geometry],
        )
        .map_err(db)?;
        let source = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO jobs(source_id,kind,state,mode) VALUES (?,'scan','created',?)",
            params![source, mode],
        )
        .map_err(db)?;
        let id = tx.last_insert_rowid();
        tx.execute("INSERT INTO checkpoints VALUES (?,0,1)", [id])
            .map_err(db)?;
        tx.commit().map_err(db)?;
        Ok(id)
    }
    pub fn jobs(&self) -> Result<Vec<Job>> {
        let mut query=self.0.prepare("SELECT j.id,j.state,j.mode,j.created_at,json_extract(s.geometry,'$.bytes'),c.offset,(SELECT count(*) FROM candidates WHERE job_id=j.id),s.fingerprint,(SELECT code FROM events WHERE job_id=j.id ORDER BY id DESC LIMIT 1) FROM jobs j JOIN sources s ON s.id=j.source_id JOIN checkpoints c ON c.job_id=j.id WHERE c.version=1 ORDER BY j.id DESC").map_err(db)?;
        let rows = query
            .query_map([], |r| {
                Ok(Job {
                    id: r.get(0)?,
                    state: r.get(1)?,
                    mode: r.get(2)?,
                    created: r.get(3)?,
                    size: r.get(4)?,
                    offset: r.get(5)?,
                    count: r.get(6)?,
                    fingerprint: r.get(7)?,
                    last_event: r.get(8)?,
                })
            })
            .map_err(db)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db)
    }
    pub fn checked(&self, id: i64, src: &dyn BlockSource, key: &str) -> Result<Job> {
        let job = self
            .jobs()?
            .into_iter()
            .find(|j| j.id == id)
            .ok_or("UNKNOWN_JOB")?;
        if job.fingerprint != fingerprint(src, key)? || job.offset > src.len() {
            return Err("IDENTITY_CHANGED");
        }
        Ok(job)
    }
    pub fn delete(&mut self, id: i64) -> Result<()> {
        let tx = self.0.transaction().map_err(db)?;
        let source: i64 = tx
            .query_row(
                "SELECT source_id FROM jobs WHERE id=? AND state!='running'",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?
            .ok_or("JOB_BUSY_OR_MISSING")?;
        tx.execute("DELETE FROM jobs WHERE id=?", [id])
            .map_err(db)?;
        tx.execute(
            "DELETE FROM sources WHERE id=? AND NOT EXISTS(SELECT 1 FROM jobs WHERE source_id=?)",
            [source, source],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    /// Remember which signature families a deep scan is limited to (none means all);
    /// the extra word `free` limits it to unallocated space.
    pub fn restrict(&self, job: i64, types: &[String]) -> Result<()> {
        if types
            .iter()
            .any(|t| t != "free" && !carve::TYPES.contains(&t.as_str()))
        {
            return Err("UNSUPPORTED_FEATURE");
        }
        if types.is_empty() {
            return Ok(());
        }
        self.0
            .execute(
                "INSERT INTO events(job_id,code) VALUES (?,?)",
                params![job, format!("types:{}", types.join(","))],
            )
            .map_err(db)?;
        Ok(())
    }
    fn types(&self, job: i64) -> Result<Vec<String>> {
        let code: Option<String> = self
            .0
            .query_row(
                "SELECT code FROM events WHERE job_id=? AND code LIKE 'types:%' LIMIT 1",
                [job],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        Ok(code
            .and_then(|c| c.strip_prefix("types:").map(str::to_owned))
            .map(|list| list.split(',').map(str::to_owned).collect())
            .unwrap_or_default())
    }
    /// A page for the interface, by position in the chosen order.
    #[allow(clippy::too_many_arguments)]
    pub fn page_sorted(
        &self,
        id: i64,
        skip: i64,
        status: &str,
        search: &str,
        ext: &str,
        sort: &str,
        folder: &str,
        deleted: bool,
        limit: u32,
    ) -> Result<Vec<Item>> {
        if limit == 0 || limit > 500 || search.len() > 512 || ext.len() > 16 || skip < 0 {
            return Err("PAGE_LIMIT");
        }
        // Only these fixed clauses can reach the statement.
        let order = match sort {
            "" => "id",
            "name" => "lower(name),id",
            "size" => "size DESC,id",
            "date" => "modified IS NULL,modified DESC,id",
            _ => return Err("BAD_REQUEST"),
        };
        let sql = format!("SELECT {COLUMNS} FROM candidates c WHERE job_id=?1 AND (?2='' OR status=?2) AND instr(lower(name),lower(?3))>0 AND (?4='' OR lower(ext)=lower(?4)) AND (?7='' OR substr(name,1,length(?7))=?7) AND (?8=0 OR deleted=1) ORDER BY {order} LIMIT ?5 OFFSET ?6");
        let mut q = self.0.prepare(&sql).map_err(db)?;
        let rows = q
            .query_map(
                params![id, status, search, ext, limit, skip, folder, deleted],
                item,
            )
            .map_err(db)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db)
    }
    /// Results per lower-case type: `(type, files, bytes)`, most frequent first.
    pub fn summary(&self, id: i64) -> Result<Vec<(String, u64, u64)>> {
        let mut q = self
            .0
            .prepare("SELECT lower(ext),count(*),sum(size) FROM candidates WHERE job_id=? GROUP BY 1 ORDER BY 2 DESC,1 LIMIT 40")
            .map_err(db)?;
        let rows = q
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(db)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db)
    }
    /// Folders holding results, as `a/b/` prefixes with their parents, sorted.
    pub fn folders(&self, id: i64) -> Result<Vec<String>> {
        let mut q = self
            .0
            .prepare("SELECT name FROM candidates WHERE job_id=?")
            .map_err(db)?;
        let names = q.query_map([id], |r| r.get::<_, String>(0)).map_err(db)?;
        let mut out = std::collections::BTreeSet::new();
        for name in names {
            let name = name.map_err(db)?;
            for (at, _) in name.match_indices('/') {
                if out.len() < 2000 {
                    out.insert(name[..=at].to_owned());
                }
            }
        }
        Ok(out.into_iter().collect())
    }
    pub fn page(
        &self,
        id: i64,
        after: i64,
        status: &str,
        search: &str,
        limit: u32,
    ) -> Result<Vec<Item>> {
        if limit == 0 || limit > 500 || search.len() > 512 {
            return Err("PAGE_LIMIT");
        }
        let sql = format!("SELECT {COLUMNS} FROM candidates c WHERE job_id=?1 AND id>?2 AND (?3='' OR status=?3) AND instr(lower(name),lower(?4))>0 ORDER BY id LIMIT ?5");
        let mut q = self.0.prepare(&sql).map_err(db)?;
        let rows = q
            .query_map(params![id, after, status, search, limit], item)
            .map_err(db)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db)
    }
    pub fn indicators(&self, job: i64, id: i64) -> Result<Indicators> {
        let entry = self.selected(job, id)?;
        let mut overwritten = false;
        if entry.deleted && !entry.extents.is_empty() {
            let mut query = self
                .0
                .prepare("SELECT extents FROM candidates WHERE job_id=? AND deleted=0 AND id<>?")
                .map_err(db)?;
            let mut rows = query.query([job, id]).map_err(db)?;
            while let Some(row) = rows.next().map_err(db)? {
                let raw: String = row.get(0).map_err(db)?;
                let live: Vec<Extent> = serde_json::from_str(&raw).map_err(|_| DB)?;
                if live.iter().any(|l| {
                    entry.extents.iter().any(|d| {
                        d.offset < l.offset.saturating_add(l.bytes)
                            && l.offset < d.offset.saturating_add(d.bytes)
                    })
                }) {
                    overwritten = true;
                    break;
                }
            }
        }
        Ok(Indicators {
            fragments: entry.extents.len() as u64,
            overwritten,
        })
    }
    pub fn selected(&self, job: i64, id: i64) -> Result<Entry> {
        self.0.query_row("SELECT name,status,size,modified,deleted,extents FROM candidates WHERE job_id=? AND id=?",params![job,id],|r|{
 let status=match r.get::<_,String>(1)?.as_str(){"valid"=>"valid","partial"=>"partial","suspect"=>"suspect",_=>"unverifiable"};
 let raw:String=r.get(5)?;
 let extents=serde_json::from_str(&raw).map_err(|_|rusqlite::Error::InvalidQuery)?;
 Ok(Entry{path:r.get(0)?,status,size:r.get(2)?,modified:r.get(3)?,deleted:r.get(4)?,extents,reason:"stored metadata"})
 }).map_err(db)
    }
    /// Read a bounded sample from the still-identical source.
    pub fn preview_sample(
        &self,
        job: i64,
        id: i64,
        src: &dyn BlockSource,
        mode: ResourceMode,
    ) -> Result<(Vec<u8>, u64)> {
        let entry = self.selected(job, id)?;
        let view = entry.view(src).map_err(scan_error)?;
        let total = view.len();
        let limit = if total <= PREVIEW_IMAGE.min(mode.preview_bytes()) {
            total
        } else {
            PREVIEW_TEXT
        };
        let mut sample = vec![0; limit as usize];
        view.read_at(0, &mut sample).map_err(scan_error)?;
        Ok((sample, total))
    }
    pub fn record_export(
        &self,
        job: i64,
        name: &str,
        bytes: u64,
        outcome: std::result::Result<&str, &str>,
    ) -> Result<()> {
        self.0
            .execute(
                "INSERT INTO exports(job_id,name,bytes,sha256,error) VALUES (?,?,?,?,?)",
                params![job, name, bytes, outcome.ok(), outcome.err()],
            )
            .map_err(db)?;
        Ok(())
    }
    pub fn exports(&self, job: i64) -> Result<Vec<ExportRecord>> {
        let mut q = self
            .0
            .prepare("SELECT name,bytes,sha256,error,utc FROM exports WHERE job_id=? ORDER BY id")
            .map_err(db)?;
        let rows = q
            .query_map([job], |r| {
                Ok(ExportRecord {
                    name: r.get(0)?,
                    bytes: r.get(1)?,
                    sha256: r.get(2)?,
                    error: r.get(3)?,
                    utc: r.get(4)?,
                })
            })
            .map_err(db)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db)
    }
    /// DAT-02: forget every session that is not running.
    pub fn delete_all(&mut self) -> Result<u64> {
        // "Delete all" also removes the copy taken before a schema migration.
        if let Some(path) = self.0.path().filter(|p| !p.is_empty()) {
            match std::fs::remove_file(Path::new(path).with_extension("v1.bak")) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err("IO_ERROR"),
                _ => (),
            }
        }
        let mut removed = 0;
        for job in self.jobs()? {
            if job.state != "running" {
                self.delete(job.id)?;
                removed += 1;
            }
        }
        Ok(removed)
    }
    fn persist(&self, id: i64, offset: u64, items: &[(i64, Entry)]) -> Result<()> {
        let tx = self.0.unchecked_transaction().map_err(db)?;
        {
            let mut insert=tx.prepare("INSERT INTO candidates(job_id,offset,ext,name,size,modified,deleted,extents,status,reason) VALUES (?,?,?,?,?,?,?,?,?,?) ON CONFLICT(job_id,offset,ext) DO NOTHING").map_err(db)?;
            for (n, e) in items {
                let at = e.extents.first().map_or(-*n, |v| v.offset as i64);
                let ext = e.path.rsplit_once('.').map_or("", |v| v.1);
                let ranges = serde_json::to_string(&e.extents).map_err(|_| DB)?;
                insert
                    .execute(params![
                        id, at, ext, e.path, e.size, e.modified, e.deleted, ranges, e.status,
                        e.reason
                    ])
                    .map_err(db)?;
            }
        }
        tx.execute(
            "UPDATE checkpoints SET offset=? WHERE job_id=?",
            params![offset, id],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    fn state(&self, id: i64, state: &str, code: &str) -> Result<()> {
        let tx = self.0.unchecked_transaction().map_err(db)?;
        tx.execute("UPDATE jobs SET state=? WHERE id=?", params![state, id])
            .map_err(db)?;
        tx.execute(
            "INSERT INTO events(job_id,code) VALUES (?,?)",
            params![id, code],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    // Page by row id to bound memory, even if all candidates have the same size.
    fn duplicates(
        &self,
        job: i64,
        src: &dyn BlockSource,
        signal: impl Fn() -> std::result::Result<(), BlockError>,
    ) -> Result<()> {
        let mut after = 0i64;
        let mut query = self
            .0
            .prepare(
                "SELECT c.id FROM candidates c WHERE c.job_id=?1 AND c.id>?2 AND c.digest IS NULL
            AND c.size BETWEEN 1 AND ?3 AND EXISTS(
              SELECT 1 FROM candidates d WHERE d.job_id=c.job_id AND d.size=c.size AND d.id<>c.id)
            ORDER BY c.id LIMIT 64",
            )
            .map_err(db)?;
        loop {
            signal().map_err(scan_error)?;
            let ids = query
                .query_map(params![job, after, HASH_LIMIT], |r| r.get::<_, i64>(0))
                .map_err(db)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(db)?;
            if ids.is_empty() {
                return Ok(());
            }
            let tx = self.0.unchecked_transaction().map_err(db)?;
            for id in ids {
                signal().map_err(scan_error)?;
                after = id;
                let entry = self.selected(job, id)?;
                if let Ok(digest) = entry.view(src).and_then(|v| sha256(&v)) {
                    tx.execute(
                        "UPDATE candidates SET digest=? WHERE id=? AND job_id=?",
                        params![digest, id, job],
                    )
                    .map_err(db)?;
                }
                signal().map_err(scan_error)?;
            }
            tx.commit().map_err(db)?;
        }
    }

    pub fn run(
        &self,
        id: i64,
        src: &dyn BlockSource,
        key: &str,
        control: &std::sync::atomic::AtomicU8,
        progress: impl FnMut(u64, u64),
    ) -> Result<()> {
        self.run_with_mode(id, src, key, control, ResourceMode::Normal, progress)
    }
    pub fn run_with_mode(
        &self,
        id: i64,
        src: &dyn BlockSource,
        key: &str,
        control: &std::sync::atomic::AtomicU8,
        mode: ResourceMode,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<()> {
        let job = self.checked(id, src, key)?;
        if self.0.execute("UPDATE jobs SET state='running' WHERE id=? AND state IN ('created','paused','interrupted','failed')",[id]).map_err(db)?!=1{return Err("JOB_STATE")}
        let batch = RefCell::new(Vec::new());
        let count = std::cell::Cell::new(0i64);
        let cursor = std::cell::Cell::new(job.offset);
        let mut last = Instant::now();
        let signal = || match control.load(std::sync::atomic::Ordering::Relaxed) {
            1 => Err(invalid("PAUSED")),
            2 => Err(invalid("CANCELLED")),
            _ => Ok(()),
        };
        let cache = recovery_core::block::cache::CachedSource::new(src);
        let src = &Controlled {
            inner: if job.mode == "quick" { &cache } else { src },
            signal: &signal,
        };
        let add = |entry: Entry| {
            signal()?;
            let n = count.get() + 1;
            count.set(n);
            let mut rows = batch.borrow_mut();
            rows.push((n, entry));
            if rows.len() >= 128 {
                self.persist(id, cursor.get(), &rows).map_err(invalid)?;
                rows.clear()
            }
            Ok(())
        };
        let result = if job.mode == "deep" {
            let mut types = self.types(id)?;
            let free = types
                .iter()
                .any(|t| t == "free")
                .then(|| recovery_core::free::ranges(src));
            types.retain(|t| t != "free");
            carve::scan_within(
                src,
                1 << 20,
                job.offset,
                &types,
                free.as_deref(),
                |c| {
                    let valid = c.confidence == carve::Confidence::Validated;
                    add(Entry {
                        path: format!("file_{}.{}", c.offset, c.ext),
                        size: c.len,
                        modified: None,
                        deleted: false,
                        extents: vec![Extent {
                            offset: c.offset,
                            bytes: c.len,
                        }],
                        status: if valid { "valid" } else { "partial" },
                        reason: if valid { "structure" } else { "incomplete" },
                    })
                },
                |offset| {
                    cursor.set(offset);
                    if !mode.delay().is_zero() {
                        std::thread::sleep(mode.delay());
                    }
                    if last.elapsed() >= Duration::from_millis(250) {
                        let mut rows = batch.borrow_mut();
                        self.persist(id, offset, &rows).map_err(invalid)?;
                        rows.clear();
                        progress(offset, src.len());
                        last = Instant::now();
                    }
                    signal()
                },
            )
        } else {
            quick::list(src, &mut |e| {
                if last.elapsed() >= Duration::from_millis(250) {
                    progress(0, src.len());
                    last = Instant::now()
                }
                add(e)
            })
        };
        let state = match result {
            Ok(()) => "done",
            Err(BlockError::Invalid("PAUSED")) => "paused",
            Err(BlockError::Invalid("CANCELLED")) => "cancelled",
            Err(e) => {
                let code = scan_error(e);
                // What was found before the failure is kept, and a removed medium
                // leaves a scan that can be resumed, not a failed one.
                self.persist(id, cursor.get(), &batch.borrow())?;
                let state = if code == "DEVICE_GONE" {
                    "interrupted"
                } else {
                    "failed"
                };
                self.state(id, state, code)?;
                return Err(code);
            }
        };
        if let Err(code) = self.persist(
            id,
            if state == "done" {
                src.len()
            } else {
                cursor.get()
            },
            &batch.borrow(),
        ) {
            self.state(id, "failed", code)?;
            return Err(code);
        }
        let state = if state == "done" {
            match self.duplicates(id, src, signal) {
                Ok(()) => "done",
                Err("PAUSED") => "paused",
                Err("CANCELLED") => "cancelled",
                Err(code) => {
                    self.state(id, "failed", code)?;
                    return Err(code);
                }
            }
        } else {
            state
        };
        self.state(id, state, state)?;
        if state == "done" {
            progress(src.len(), src.len())
        }
        Ok(())
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    #[test]
    fn an_old_database_is_copied_before_migration_and_erased_with_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.db");
        let backup = dir.path().join("sessions.v1.bak");
        Connection::open(&path)
            .unwrap()
            .execute_batch(include_str!("schema.sql"))
            .unwrap();
        let mut store = Store::open(&path).unwrap();
        let old: i64 = Connection::open(&backup)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(old, 1);
        store.delete_all().unwrap();
        assert!(!backup.exists());
    }
}
