// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod operations;
mod portal;
mod preview;
mod service;
mod update;

use evidence::{Result, Store};
use recovery_core::{
    block::{inventory, BlockSource, ImageSource},
    diagnose::diagnose,
    errors,
    journal::Journal,
    settings::Settings,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone)]
struct Unlocked {
    disk: inventory::Disk,
    source: Arc<monthe_reader::client::Remote<monthe_platform::channel::Channel>>,
}
impl BlockSource for Unlocked {
    fn len(&self) -> u64 {
        self.source.len()
    }
    fn sector_size(&self) -> u32 {
        self.source.sector_size()
    }
    fn read_at(
        &self,
        offset: u64,
        out: &mut [u8],
    ) -> std::result::Result<(), recovery_core::block::BlockError> {
        self.source.read_at(offset, out)
    }
}
/// Reading stops when the person cancels or the time is up.
struct Stoppable<'a> {
    inner: &'a dyn BlockSource,
    cancel: &'a AtomicBool,
    deadline: std::time::Instant,
}
impl Stoppable<'_> {
    fn check_stop(&self) -> std::result::Result<(), recovery_core::block::BlockError> {
        use recovery_core::block::BlockError::Invalid;
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Invalid("CANCELLED"));
        }
        if std::time::Instant::now() >= self.deadline {
            return Err(Invalid("DEVICE_TIMEOUT"));
        }
        Ok(())
    }
}
impl BlockSource for Stoppable<'_> {
    fn len(&self) -> u64 {
        self.inner.len()
    }
    fn sector_size(&self) -> u32 {
        self.inner.sector_size()
    }
    fn read_at(
        &self,
        offset: u64,
        out: &mut [u8],
    ) -> std::result::Result<(), recovery_core::block::BlockError> {
        self.check_stop()?;
        self.inner.read_at(offset, out)
    }
}
const DIAGNOSIS_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);

#[derive(Clone)]
pub(crate) struct Source {
    input: String,
    name: String,
    size: u64,
    key: String,
    fingerprint: String,
}
pub(crate) struct Migrating {
    source_id: u64,
    backup: PathBuf,
    plan: storage_manager::Plan,
}
pub(crate) struct Desktop {
    unlocked: Mutex<Option<Unlocked>>,
    reads: Mutex<Store>,
    writes: Arc<Mutex<Store>>,
    config: PathBuf,
    journal: Journal,
    /// Cancels the running export, image or migration copy (PERF-04).
    cancel: AtomicBool,
    migration: Mutex<Option<Migrating>>,
    next: AtomicU64,
    sources: Mutex<HashMap<u64, Source>>,
    controls: Mutex<HashMap<i64, Arc<AtomicU8>>>,
    _lock: std::fs::File,
    /// The last verified package offered by the portal, then where it was saved.
    update: Mutex<Option<(update::Asset, Option<PathBuf>)>>,
    update_cancel: AtomicBool,
    updates: PathBuf,
    /// Files picked for a support request. The interface only knows their names.
    attachments: Mutex<Vec<service::Attachment>>,
}
#[derive(Deserialize)]
struct Request {
    v: u8,
    id: u64,
    #[serde(flatten)]
    command: Command,
}
#[derive(Deserialize)]
#[serde(tag = "cmd", content = "params", rename_all = "snake_case")]
enum Command {
    OpenPortal {
        page: String,
    },
    ListDevices,
    UpdateCheck {
        preview: bool,
    },
    UpdateDownload,
    UpdateCancel,
    UpdateInstall,
    DonateCreate {
        id: String,
        amount: u64,
        country: String,
        #[serde(default)]
        email: Option<String>,
        locale: String,
    },
    DonateStatus {
        id: String,
    },
    SupportDiagnostics {
        locale: String,
    },
    SupportSend {
        id: String,
        category: String,
        email: String,
        #[serde(default)]
        name: Option<String>,
        subject: String,
        message: String,
        #[serde(default)]
        diagnostics: Option<String>,
        locale: String,
        #[serde(default)]
        attachments: Vec<u64>,
    },
    SupportAttach,
    SupportFiles {
        #[serde(default)]
        remove: Option<u64>,
    },
    Unlock {
        disk: String,
    },
    PickImage,
    Probe {
        disk: String,
    },
    History,
    Delete {
        job_id: i64,
    },
    StartScan {
        source_id: u64,
        mode: String,
        #[serde(default)]
        types: Vec<String>,
    },
    ResumeJob {
        source_id: u64,
        job_id: i64,
    },
    PauseJob {
        job_id: i64,
    },
    CancelJob {
        job_id: i64,
    },
    ListCandidates {
        job_id: i64,
        status: String,
        search: String,
        after: i64,
        limit: u32,
        #[serde(default)]
        sort: String,
        #[serde(default)]
        ext: String,
        #[serde(default)]
        folder: String,
        #[serde(default)]
        deleted: bool,
    },
    ListFolders {
        job_id: i64,
    },
    Summary {
        job_id: i64,
    },
    ExportSelection {
        source_id: u64,
        job_id: i64,
        ids: Vec<i64>,
        #[serde(default)]
        keep_folders: bool,
    },
    VerifyExport,
    DiskHealth {
        disk: String,
    },
    Smart {
        disk: String,
    },
    FormatOptions,
    FormatDrive {
        disk: String,
        filesystem: privileged_helper::format::Filesystem,
        label: String,
        expect: privileged_helper::format::Expected,
        phrase: String,
    },
    SupportBundle,
    Image {
        source_id: u64,
        resume: bool,
    },
    Cancel,
    Preview {
        source_id: u64,
        job_id: i64,
        id: i64,
    },
    Indicators {
        job_id: i64,
        id: i64,
    },
    ExportSession {
        job_id: i64,
    },
    ImportSession,
    Report {
        job_id: i64,
        format: String,
        operator: String,
    },
    ExportHistory,
    DeleteAll,
    GetSettings,
    Diagnostics,
    SaveSettings {
        settings: Settings,
    },
    CreateMigrationPlan {
        source_id: u64,
        target: String,
        accept_renames: bool,
    },
    RunMigration,
    MigrationStep {
        step: String,
        phrase: String,
    },
    RequestErasePlan {
        source_id: u64,
    },
}

impl Desktop {
    fn reader(&self, input: &str) -> Result<(Box<dyn BlockSource + Send>, String)> {
        if let Some(id) = input.strip_prefix("disk:") {
            let d = inventory::list()
                .map_err(|e| errors::code(&e))?
                .into_iter()
                .find(|v| v.id == id)
                .ok_or("DEVICE_GONE")?;
            let key = format!(
                "{}|{:?}|{}|{}",
                d.model, d.serial, d.bytes, d.physical_sector
            );
            let mut unlocked = self.unlocked.lock().map_err(|_| "BUSY")?;
            if let Some(active) = unlocked.as_ref().filter(|a| a.disk.id == id) {
                if active.source.alive() {
                    if active.disk == d {
                        return Ok((Box::new(active.clone()), key));
                    }
                    // Refused now; the next selection starts from a clean state.
                    *unlocked = None;
                    return Err("IDENTITY_CHANGED");
                }
                // The assistant stopped: the direct open below asks for it again.
                *unlocked = None;
            }
            drop(unlocked);
            Ok((
                Box::new(inventory::DeviceSource::open(&d).map_err(|e| errors::code(&e))?),
                key,
            ))
        } else {
            let path = Path::new(input).canonicalize().map_err(|_| "DEVICE_GONE")?;
            let key = path.to_string_lossy().to_string();
            Ok((
                Box::new(ImageSource::open(&path, 512).map_err(|e| errors::code(&e))?),
                key,
            ))
        }
    }
    fn unlock(&self, id: String) -> Result<Value> {
        let expected = inventory::list()
            .map_err(|_| "DEVICE_GONE")?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or("DEVICE_GONE")?;
        let channel = monthe_platform::channel::launch_reader().map_err(|e| {
            NATIVE.set(e.raw_os_error());
            launch_code(&e)
        })?;
        let mut client = monthe_reader::client::Client::new(channel);
        let list = client.inventory().map_err(|_| "READER_UNAVAILABLE")?;
        // Same medium, not the same list: the elevated process may see volume paths
        // that the standard account does not.
        let wanted = monthe_reader::Identity::from(&expected);
        if !list
            .iter()
            .any(|d| d.id == expected.id && monthe_reader::Identity::from(d) == wanted)
        {
            return Err("IDENTITY_CHANGED");
        }
        let source = client.open(&expected).map_err(|_| "READER_UNAVAILABLE")?;
        let active = Unlocked {
            disk: expected,
            source: Arc::new(source),
        };
        *self.unlocked.lock().map_err(|_| "BUSY")? = Some(active);
        let name = device_name(&id);
        self.select(format!("disk:{id}"), name)
    }
    /// Counters only the elevated reader may ask for; this shows the permission window.
    fn smart(&self, id: String) -> Result<Value> {
        let expected = inventory::list()
            .map_err(|_| "DEVICE_GONE")?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or("DEVICE_GONE")?;
        let channel = monthe_platform::channel::launch_reader().map_err(|e| {
            NATIVE.set(e.raw_os_error());
            launch_code(&e)
        })?;
        let report = monthe_reader::client::Client::new(channel)
            .health(&expected)
            .map_err(|_| "READER_UNAVAILABLE")?;
        Ok(json!(report))
    }
    /// Which removable media can be formatted here, and why the others cannot.
    fn format_options(&self) -> Result<Value> {
        let disks = inventory::list().map_err(|e| errors::code(&e))?;
        let program = std::env::current_exe().map_err(|_| "DISK_IN_USE")?;
        Ok(disks
            .iter()
            .filter_map(|d| {
                let refusal = privileged_helper::removable::refusal(d, &disks, &program);
                // Fixed disks are not offered at all.
                (refusal != Some("NOT_REMOVABLE")).then(|| {
                    let help = refusal.map(errors::guidance);
                    json!({"disk": d.id, "model": d.model, "serial": d.serial, "bytes": d.bytes,
                        "refusal": refusal, "help": help,
                        "filesystems": if cfg!(windows) { ["exfat", "fat32", "ntfs"] } else { ["exfat", "fat32", "ext4"] }})
                })
            })
            .collect::<Vec<_>>()
            .into())
    }
    fn format_drive(
        &self,
        id: String,
        filesystem: privileged_helper::format::Filesystem,
        label: String,
        expect: privileged_helper::format::Expected,
        phrase: String,
    ) -> Result<Value> {
        self.cancel.store(false, Ordering::Relaxed);
        // Never while a scan, an export or an image is running.
        let _writes = self.writes.try_lock().map_err(|_| "BUSY")?;
        if !self.controls.lock().map_err(|_| "BUSY")?.is_empty() {
            return Err("BUSY");
        }
        // Release our own read handle on that medium.
        // The lock is released at once: nothing else may wait on it for minutes.
        {
            let mut unlocked = self.unlocked.lock().map_err(|_| "BUSY")?;
            if unlocked.as_ref().is_some_and(|u| u.disk.id == id) {
                *unlocked = None;
            }
        }
        let mut channel = monthe_platform::channel::launch_formatter().map_err(|e| {
            NATIVE.set(e.raw_os_error());
            match launch_code(&e) {
                "READER_NOT_INSTALLED" => "FORMATTER_NOT_INSTALLED",
                "ELEVATION_REFUSED" => "ELEVATION_REFUSED",
                _ => "FORMAT_FAILED",
            }
        })?;
        let _awake = keep_awake(self.settings()?.eviter_veille);
        privileged_helper::removable::request(
            &mut channel,
            &id,
            filesystem,
            &label,
            expect,
            &phrase,
        )
        .map_err(|code| format_code(&code))?;
        self.log("FORMATTED", None);
        Ok(Value::Null)
    }
    fn update_download(&self, app: &AppHandle) -> Result<Value> {
        let (asset, _) = self
            .update
            .lock()
            .map_err(|_| "BUSY")?
            .clone()
            .ok_or("UPDATE_SIGNATURE")?;
        self.update_cancel.store(false, Ordering::Relaxed);
        let mut last = std::time::Instant::now();
        let path = update::download(
            &self.updates,
            &asset,
            &self.update_cancel,
            &mut |done, total| {
                if done == total || last.elapsed().as_millis() >= 250 {
                    last = std::time::Instant::now();
                    let _ = app.emit(
                        "update-progress",
                        json!({"bytes_done":done,"bytes_total":total}),
                    );
                }
            },
        )?;
        *self.update.lock().map_err(|_| "BUSY")? = Some((asset, Some(path)));
        Ok(Value::Null)
    }
    fn log(&self, code: &str, subject: Option<&str>) {
        // The journal must never make an operation fail.
        let _ = self.journal.record(code, subject);
    }
    /// Versions, settings, counts and event codes: no file names, paths or device identities.
    pub(crate) fn diagnostics(&self) -> Result<Value> {
        let mut sessions = std::collections::BTreeMap::new();
        for job in self.reads.lock().map_err(|_| "BUSY")?.jobs()? {
            *sessions.entry(job.state).or_insert(0u32) += 1;
        }
        Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "settings": self.settings()?,
            "sessions": sessions,
            "events": self.journal.codes(100),
        }))
    }
    fn settings(&self) -> Result<Settings> {
        Settings::load(&self.config)
    }
    fn select(&self, input: String, name: String) -> Result<Value> {
        self.cancel.store(false, Ordering::Relaxed);
        let (src, key) = self.reader(&input)?;
        let fingerprint = evidence::fingerprint(&*src, &key)?;
        // Diagnosis issues many small reads, costly over the read assistant. It can
        // be cancelled, and gives up on a medium that answers too slowly.
        let guarded = Stoppable {
            inner: &*src,
            cancel: &self.cancel,
            deadline: std::time::Instant::now() + DIAGNOSIS_LIMIT,
        };
        let diagnosis = diagnose(&block_io::cache::CachedSource::new(&guarded))
            .map_err(|e| errors::code(&e))?;
        // Volume checks record a read refusal as a finding: report the real reason.
        guarded.check_stop().map_err(|e| errors::code(&e))?;
        let format = diagnosis
            .volumes
            .first()
            .map_or("Unknown", |v| v.format.as_str())
            .to_owned();
        self.log("DIAGNOSE", Some(&input));
        let disk = input.strip_prefix("disk:").map(str::to_owned);
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let mut sources = self.sources.lock().map_err(|_| "BUSY")?;
        if sources.len() >= 64 {
            sources.clear()
        }
        sources.insert(
            id,
            Source {
                input,
                name: name.clone(),
                size: src.len(),
                key,
                fingerprint,
            },
        );
        Ok(
            json!({"id":id,"name":name,"size":src.len(),"sector":src.sector_size(),"format":format,"diagnosis":diagnosis,"disk":disk}),
        )
    }
    fn selected(&self, id: u64) -> Result<Source> {
        self.sources
            .lock()
            .map_err(|_| "BUSY")?
            .get(&id)
            .cloned()
            .ok_or("UNKNOWN_SOURCE")
    }
    fn start(
        &self,
        app: AppHandle,
        source_id: u64,
        mode: &str,
        prior: Option<i64>,
        types: &[String],
    ) -> Result<Value> {
        let source = self.selected(source_id)?;
        let (src, key) = self.reader(&source.input)?;
        if source.fingerprint != evidence::fingerprint(&*src, &key)? {
            return Err("IDENTITY_CHANGED");
        }
        let policy = self.settings()?.resource_mode;
        let awake = self.settings()?.eviter_veille;
        let mut db = self.writes.try_lock().map_err(|_| "BUSY")?;
        let mut controls = self.controls.lock().map_err(|_| "BUSY")?;
        if !controls.is_empty() {
            return Err("BUSY");
        }
        let id = if let Some(id) = prior {
            let job = db.checked(id, &*src, &key)?;
            if !matches!(
                job.state.as_str(),
                "interrupted" | "paused" | "failed" | "created"
            ) {
                return Err("JOB_STATE");
            }
            id
        } else {
            let id = db.create(&*src, &key, mode)?;
            db.restrict(id, types)?;
            id
        };
        let flag = Arc::new(AtomicU8::new(0));
        controls.insert(id, flag.clone());
        drop(controls);
        drop(db);
        let writes = self.writes.clone();
        let _ = app.emit("sessions-changed", id);
        self.log("SCAN_START", Some(&source.input));
        std::thread::spawn(move || {
            let _awake = keep_awake(awake);
            if policy == recovery_core::settings::ResourceMode::Eco
                && !monthe_platform::lower_worker_priority()
            {
                app.state::<Desktop>().log("PRIORITY_UNAVAILABLE", None);
            }
            let events = app.clone();
            let _ = writes.lock().map_err(|_| "BUSY").and_then(|db| db.run_with_mode(id, &*src, &key, &flag,policy, |done, total| {
                let _ = events.emit(
                    "progress",
                    json!({"v":1,"event":"progress","job_id":id,"bytes_done":done,"bytes_total":total}),
                );
            }));
            let desktop = app.state::<Desktop>();
            if let Ok(mut map) = desktop.controls.lock() {
                map.remove(&id);
            };
            let _ = app.emit("sessions-changed", id);
        });
        Ok(json!(id))
    }
    fn stop(&self, id: i64, signal: u8) -> Result<Value> {
        self.controls
            .lock()
            .map_err(|_| "BUSY")?
            .get(&id)
            .ok_or("JOB_STATE")?
            .store(signal, Ordering::Relaxed);
        Ok(Value::Null)
    }
    fn support_files(&self, remove: Option<u64>) -> Result<Value> {
        let mut listed = self.attachments.lock().map_err(|_| "BUSY")?;
        listed.retain(|a| Some(a.id) != remove);
        Ok(listed.iter().map(service::Attachment::listed).collect())
    }
    fn process(&self, app: AppHandle, cmd: Command) -> Result<Value> {
        match cmd {
            Command::Unlock { disk } => self.unlock(disk),
            Command::ListDevices => list_devices(),
            Command::UpdateCheck { preview } => {
                let (offer, asset) = update::check(preview)?;
                *self.update.lock().map_err(|_| "BUSY")? = asset.map(|a| (a, None));
                Ok(json!(offer))
            }
            Command::UpdateDownload => self.update_download(&app),
            Command::UpdateCancel => {
                self.update_cancel.store(true, Ordering::Relaxed);
                Ok(Value::Null)
            }
            Command::UpdateInstall => {
                let ready = self.update.lock().map_err(|_| "BUSY")?.clone();
                let Some((asset, Some(path))) = ready else {
                    return Err("UPDATE_CORRUPT");
                };
                update::install(&path, &asset)?;
                Ok(Value::Null)
            }
            Command::DonateCreate {
                id,
                amount,
                country,
                email,
                locale,
            } => service::donate(
                &service::Donation {
                    id,
                    amount,
                    country,
                    email,
                    locale,
                },
                portal::browse,
            ),
            Command::DonateStatus { id } => service::status(&id),
            Command::SupportDiagnostics { locale } => Ok(json!(service::diagnostics(
                &locale,
                &SEEN.lock().map_err(|_| "BUSY")?
            ))),
            Command::SupportSend {
                id,
                category,
                email,
                name,
                subject,
                message,
                diagnostics,
                locale,
                attachments,
            } => {
                let chosen = {
                    let listed = self.attachments.lock().map_err(|_| "BUSY")?;
                    attachments
                        .iter()
                        .map(|id| listed.iter().find(|a| a.id == *id).cloned())
                        .collect::<Option<Vec<_>>>()
                        .ok_or("PORTAL_REFUSED")?
                };
                let sent = service::send(&service::Ticket {
                    id,
                    category,
                    email,
                    name,
                    subject,
                    message,
                    diagnostics,
                    locale,
                    attachments: chosen,
                })?;
                self.attachments.lock().map_err(|_| "BUSY")?.clear();
                Ok(sent)
            }
            Command::SupportAttach => {
                if let Some(file) = app
                    .dialog()
                    .file()
                    .add_filter(
                        "PNG, JPEG, PDF, TXT",
                        &["png", "jpg", "jpeg", "pdf", "txt", "log"],
                    )
                    .blocking_pick_file()
                {
                    let path = file.into_path().map_err(|_| "INVALID_PATH")?;
                    let id = self.next.fetch_add(1, Ordering::Relaxed);
                    let mut listed = self.attachments.lock().map_err(|_| "BUSY")?;
                    let added = service::attach(id, &path, &listed)?;
                    listed.push(added);
                }
                self.support_files(None)
            }
            Command::SupportFiles { remove } => self.support_files(remove),
            Command::OpenPortal { page } => {
                portal::open(&page)?;
                Ok(json!(null))
            }
            Command::PickImage => {
                let Some(file) = app.dialog().file().blocking_pick_file() else {
                    return Ok(Value::Null);
                };
                let path = file.into_path().map_err(|_| "INVALID_PATH")?;
                self.select(
                    path.to_str().ok_or("INVALID_PATH")?.to_owned(),
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                )
            }
            Command::Probe { disk } => {
                let name = device_name(&disk);
                self.select(format!("disk:{disk}"), name)
            }
            Command::History => Ok(json!(self.reads.lock().map_err(|_| "BUSY")?.jobs()?)),
            Command::Delete { job_id } => {
                self.writes.try_lock().map_err(|_| "BUSY")?.delete(job_id)?;
                Ok(Value::Null)
            }
            Command::StartScan {
                source_id,
                mode,
                types,
            } => self.start(app, source_id, &mode, None, &types),
            Command::ResumeJob { source_id, job_id } => {
                self.start(app, source_id, "", Some(job_id), &[])
            }
            Command::PauseJob { job_id } => self.stop(job_id, 1),
            Command::CancelJob { job_id } => self.stop(job_id, 2),
            Command::ListCandidates {
                job_id,
                status,
                search,
                after,
                limit,
                sort,
                ext,
                folder,
                deleted,
            } => Ok(json!(self.reads.lock().map_err(|_| "BUSY")?.page_sorted(
                job_id, after, &status, &search, &ext, &sort, &folder, deleted, limit
            )?)),
            Command::Summary { job_id } => Ok(json!(self
                .reads
                .lock()
                .map_err(|_| "BUSY")?
                .summary(job_id)?)),
            Command::ListFolders { job_id } => Ok(json!(self
                .reads
                .lock()
                .map_err(|_| "BUSY")?
                .folders(job_id)?)),
            Command::ExportSelection {
                source_id,
                job_id,
                ids,
                keep_folders,
            } => self.export(&app, source_id, job_id, ids, keep_folders),
            Command::VerifyExport => self.verify_export(&app),
            Command::DiskHealth { disk } => Ok(json!(monthe_platform::bounded(
                std::time::Duration::from_secs(20),
                move || monthe_platform::health(&disk)
            )
            .unwrap_or("unknown"))),
            Command::Smart { disk } => self.smart(disk),
            Command::FormatOptions => self.format_options(),
            Command::FormatDrive {
                disk,
                filesystem,
                label,
                expect,
                phrase,
            } => self.format_drive(disk, filesystem, label, expect, phrase),
            Command::SupportBundle => self.support_bundle(&app),
            Command::Image { source_id, resume } => self.image(&app, source_id, resume),
            Command::Cancel => {
                self.cancel.store(true, Ordering::Relaxed);
                Ok(Value::Null)
            }
            Command::Preview {
                source_id,
                job_id,
                id,
            } => {
                let source = self.selected(source_id)?;
                let (src, key) = self.reader(&source.input)?;
                let db = self.reads.lock().map_err(|_| "BUSY")?;
                db.checked(job_id, &*src, &key)?;
                let (sample, total) =
                    db.preview_sample(job_id, id, &*src, self.settings()?.resource_mode)?;
                Ok(json!(preview::run(sample, total)?))
            }
            Command::Report {
                job_id,
                format,
                operator,
            } => self.report(&app, job_id, &format, &operator),
            Command::ExportHistory => self.export_history(&app),
            Command::Indicators { job_id, id } => Ok(json!(self
                .reads
                .lock()
                .map_err(|_| "BUSY")?
                .indicators(job_id, id)?)),
            Command::ExportSession { job_id } => self.export_session(&app, job_id),
            Command::ImportSession => self.import_session(&app),
            Command::DeleteAll => Ok(json!(self
                .writes
                .try_lock()
                .map_err(|_| "BUSY")?
                .delete_all()?)),
            Command::GetSettings => Ok(json!(self.settings()?)),
            // Versions, settings and counts only: no file names, paths or device identities.
            Command::Diagnostics => self.diagnostics(),
            Command::SaveSettings { mut settings } => {
                // Real erasure cannot be enabled from the interface (ADR 08).
                settings.simulation_effacement = true;
                settings.save(&self.config)?;
                Ok(Value::Null)
            }
            Command::CreateMigrationPlan {
                source_id,
                target,
                accept_renames,
            } => self.migration_plan(&app, source_id, &target, accept_renames),
            Command::RunMigration => self.migration_run(&app),
            Command::MigrationStep { step, phrase } => self.migration_step(&app, &step, &phrase),
            Command::RequestErasePlan { source_id } => self.erase_plan(source_id),
        }
    }
}

thread_local! {
    /// The system's own error number for the request running on this thread.
    static NATIVE: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

/// Why the elevated reader did not start.
fn launch_code(error: &std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::Unsupported => "READER_NOT_INSTALLED",
        ErrorKind::Interrupted => "ELEVATION_REFUSED",
        // ERROR_CANCELLED: the UAC window was closed or refused.
        _ if cfg!(windows) && error.raw_os_error() == Some(1223) => "ELEVATION_REFUSED",
        _ => "READER_UNAVAILABLE",
    }
}

/// The stable code for what the formatting assistant answered.
fn format_code(code: &str) -> &'static str {
    [
        "NOT_REMOVABLE",
        "SYSTEM_DISK",
        "WRITE_PROTECTED",
        "DISK_IN_USE",
        "IDENTITY_AMBIGUOUS",
        "IDENTITY_CHANGED",
        "NO_DRIVE_LETTER",
        "SEVERAL_VOLUMES",
        "VOLUME_MOUNTED",
        "FAT32_TOO_LARGE",
        "UNSUPPORTED_FEATURE",
        "PHRASE_MISMATCH",
        "INVALID_LABEL",
        "ACCESS_DENIED",
        "DEVICE_GONE",
        "DEVICE_BUSY",
        "DEVICE_TIMEOUT",
        "FORMAT_TIMEOUT",
    ]
    .into_iter()
    .find(|known| *known == code)
    .unwrap_or("FORMAT_FAILED")
}

/// Holds sleep off while the value lives, unless the user turned that off.
pub(crate) fn keep_awake(wanted: bool) -> Option<monthe_platform::Awake> {
    wanted.then(monthe_platform::Awake::new)
}

/// Every drive with what the system knows about its volumes.
fn list_devices() -> Result<Value> {
    let disks = inventory::list().map_err(|e| errors::code(&e))?;
    // Volume facts are a comfort: a drive that does not answer must not hide the list.
    let wait = std::time::Duration::from_secs(20);
    let seen = disks.clone();
    let details = monthe_platform::bounded(wait, move || monthe_platform::volume_details(&seen))
        .unwrap_or_default();
    let seen = disks.clone();
    let facts = monthe_platform::bounded(wait, move || monthe_platform::disk_details(&seen))
        .unwrap_or_default();
    Ok(disks
        .iter()
        .map(|d| {
            let mut value = json!(d);
            if let Some(f) = facts.iter().find(|f| f.disk == d.id) {
                value["media"] = json!(f.media);
                value["table"] = json!(f.table);
                value["unallocated"] = json!(f.unallocated);
            }
            value["volumes"] = json!(details
                .iter()
                .filter(|v| v.disk == d.id)
                .collect::<Vec<_>>());
            value
        })
        .collect::<Vec<_>>()
        .into())
}

/// The model a person recognises, with its drive letters or mount points.
fn device_name(id: &str) -> String {
    let fallback = || format!("Disk {id}");
    let Ok(disks) = inventory::list() else {
        return fallback();
    };
    let Some(disk) = disks.iter().find(|d| d.id == id) else {
        return fallback();
    };
    let mounts: Vec<_> = disk
        .volumes
        .iter()
        .flat_map(|v| &v.mounts)
        .filter(|m| !m.starts_with(r"\\?\"))
        .map(|m| m.trim_end_matches('\\'))
        .collect();
    let model = if disk.model.trim().is_empty() {
        fallback()
    } else {
        disk.model.trim().to_owned()
    };
    if mounts.is_empty() {
        model
    } else {
        format!("{model} ({})", mounts.join(", "))
    }
}

/// Error codes met since the start, for the diagnostics a person may choose to attach.
static SEEN: Mutex<Vec<&str>> = Mutex::new(Vec::new());

#[tauri::command]
async fn request(app: AppHandle, message: Request) -> std::result::Result<Value, String> {
    let id = message.id;
    if message.v != 1 {
        return Err("VERSION".into());
    }

    let response = tauri::async_runtime::spawn_blocking(move || {
        NATIVE.set(None);
        let response = app.state::<Desktop>().process(app.clone(), message.command);
        (response, NATIVE.take())
    })
    .await
    .map_err(|_| "WORKER")?;
    let (response, native) = response;
    Ok(match response {
        Ok(data) => json!({"v":1,"id":id,"ok":true,"data":data}),
        Err(code) => {
            if let Ok(mut seen) = SEEN.lock() {
                if !seen.contains(&code) && seen.len() < 20 {
                    seen.push(code);
                }
            }
            let help = errors::guidance(code);
            let access = errors::access(code);
            json!({"v":1,"id":id,"ok":false,"error":{"code":code,"message_fr":help.message_fr,"message_en":help.message_en,"action_fr":help.action_fr,"action_en":help.action_en,"access_fr":access.map(|a| a.0),"access_en":access.map(|a| a.1),"native":native}})
        }
    })
}

fn main() {
    if !monthe_platform::standard_account() {
        eprintln!("Use a standard account / Utilisez un compte standard.");
        std::process::exit(1)
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let drives = app.handle().clone();
            monthe_platform::watch_drives(move || {
                let _ = drives.emit("drives-changed", ());
            });
            let dir = app.path().local_data_dir()?.join(if cfg!(windows) {
                "MontheRecovery"
            } else {
                "monthe-recovery"
            });
            std::fs::create_dir_all(&dir)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
            }
            let lock = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(dir.join("session.lock"))?;
            lock.try_lock()?;
            // D5 p. 7 locations: one folder on Windows, XDG folders on Linux.
            let (config_dir, log_dir) = if cfg!(windows) {
                (dir.clone(), dir.join("logs"))
            } else {
                let home = app.path().home_dir()?;
                (
                    app.path().config_dir()?.join("monthe-recovery"),
                    home.join(".local/state/monthe-recovery/logs"),
                )
            };
            std::fs::create_dir_all(&config_dir)?;
            // Extra signatures, when the user wrote a valid file next to the settings.
            let extra = config_dir.join("signatures.toml");
            if extra
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 16 << 10)
            {
                if let Some(list) = std::fs::read_to_string(&extra)
                    .ok()
                    .and_then(|text| recovery_core::carve::custom::parse(&text).ok())
                {
                    recovery_core::carve::custom::install(list);
                }
            }
            let config = config_dir.join("config.toml");
            // A damaged settings file falls back to the safe defaults.
            let settings = Settings::load(&config).unwrap_or_default();
            let journal = Journal::open(
                &log_dir,
                settings.masquer_chemins,
                settings.conserver_journaux_jours,
            )?;
            let _ = journal.record("START", None);
            let db = dir.join("sessions.db");
            let writes = Store::open(&db).map_err(std::io::Error::other)?;
            writes.interrupt().map_err(std::io::Error::other)?;
            app.manage(Desktop {
                unlocked: Mutex::new(None),
                reads: Mutex::new(Store::open(&db).map_err(std::io::Error::other)?),
                writes: Arc::new(Mutex::new(writes)),
                config,
                journal,
                cancel: AtomicBool::new(false),
                migration: Mutex::default(),
                next: AtomicU64::new(1),
                sources: Mutex::default(),
                controls: Mutex::default(),
                _lock: lock,
                update: Mutex::default(),
                update_cancel: AtomicBool::new(false),
                updates: dir.join("updates"),
                attachments: Mutex::new(Vec::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![request])
        .run(tauri::generate_context!())
        .expect("desktop runtime");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_command_envelopes() {
        let m: Request = serde_json::from_value(json!({"cmd":"history","v":1,"id":1})).unwrap();
        assert!(matches!(m.command, Command::History));
        let m: Request = serde_json::from_value(
            json!({"cmd":"start_scan","v":1,"id":2,"params":{"source_id":3,"mode":"quick"}}),
        )
        .unwrap();
        assert!(matches!(m.command, Command::StartScan { source_id: 3, .. }));
        assert!(
            serde_json::from_value::<Request>(json!({"cmd":"write_device","v":1,"id":3})).is_err()
        );
    }
}

#[cfg(test)]
mod launch_tests {
    #[test]
    fn a_refusal_is_not_a_missing_assistant() {
        use std::io::{Error, ErrorKind};
        assert_eq!(
            super::launch_code(&Error::from(ErrorKind::Unsupported)),
            "READER_NOT_INSTALLED"
        );
        let refused = if cfg!(windows) {
            Error::from_raw_os_error(1223)
        } else {
            Error::from(ErrorKind::Interrupted)
        };
        assert_eq!(super::launch_code(&refused), "ELEVATION_REFUSED");
        assert_eq!(
            super::launch_code(&Error::from(ErrorKind::TimedOut)),
            "READER_UNAVAILABLE"
        );
    }
}
