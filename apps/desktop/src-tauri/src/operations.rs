// SPDX-License-Identifier: GPL-3.0-or-later
//! Long read-side operations: diagnosis, export, imaging, reports, migration and erase planning.
//! Folders are only ever chosen through native dialogs, never received from the interface.
use crate::{Desktop, Migrating, Result};
use evidence::report::Format;
use recovery_core::{
    block::{files::invalid, inventory},
    destination::RecoverySource,
    errors, export, image, manifest,
};
use serde_json::{json, Value};
use std::{io::Write, path::PathBuf, sync::atomic::Ordering};
use storage_manager::{Migration, Stage, TargetFs, VolumeTree};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

fn folder(app: &AppHandle) -> Result<Option<PathBuf>> {
    match app.dialog().file().blocking_pick_folder() {
        Some(f) => Ok(Some(f.into_path().map_err(|_| "INVALID_PATH")?)),
        None => Ok(None),
    }
}

fn save(app: &AppHandle, name: &str, bytes: &[u8]) -> Result<Value> {
    let Some(path) = app.dialog().file().set_file_name(name).blocking_save_file() else {
        return Ok(Value::Null);
    };
    let path = path.into_path().map_err(|_| "INVALID_PATH")?;
    // Never replace an existing file.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "EXISTS",
            _ => "IO_ERROR",
        })?;
    file.write_all(bytes).map_err(|_| "IO_ERROR")?;
    Ok(json!(true))
}

fn progress(app: &AppHandle, last: &mut Option<std::time::Instant>, done: u64, total: u64) {
    if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(250)) {
        return;
    }
    *last = Some(std::time::Instant::now());
    let _ = app.emit(
        "progress",
        json!({"v":1,"event":"progress","bytes_done":done,"bytes_total":total}),
    );
}

impl Desktop {
    fn input(&self, source_id: u64) -> Result<(crate::Source, RecoverySource)> {
        let source = self.selected(source_id)?;
        let unlocked = self.unlocked.lock().map_err(|_| "BUSY")?.clone();
        let input = match unlocked
            .filter(|a| source.input.strip_prefix("disk:") == Some(a.disk.id.as_str()))
            .filter(|a| a.source.alive())
        {
            Some(active) => {
                RecoverySource::from_verified_device(active.disk.clone(), Box::new(active))
            }
            None => RecoverySource::open(&source.input),
        }
        .map_err(|e| errors::code(&e))?;
        Ok((source, input))
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn export(
        &self,
        app: &AppHandle,
        source_id: u64,
        job_id: i64,
        ids: Vec<i64>,
        keep_folders: bool,
    ) -> Result<Value> {
        if ids.is_empty() || ids.len() > 500 {
            return Err("PAGE_LIMIT");
        }
        let Some(folder) = folder(app)? else {
            return Ok(Value::Null);
        };
        let (source, input) = self.input(source_id)?;
        let db = self.writes.try_lock().map_err(|_| "BUSY")?;
        let job = db.checked(job_id, input.reader(), &source.key)?;
        if job.state != "done" || job.fingerprint != source.fingerprint {
            return Err("JOB_STATE");
        }
        let mut files = Vec::new();
        let mut total = 0u64;
        for id in ids {
            let file = db.selected(job_id, id)?;
            file.view(input.reader()).map_err(|e| errors::code(&e))?;
            total = total.checked_add(file.size).ok_or("NO_SPACE")?;
            files.push(file);
        }
        input
            .reserve(&folder, total)
            .map_err(|e| errors::code(&e))?;
        self.cancel.store(false, Ordering::Relaxed);
        let mut last = None;
        let mut report = vec![];
        let mut sums = vec![];
        let _awake = crate::keep_awake(self.settings()?.eviter_veille);
        let (count, mut done) = (files.len(), 0u64);
        for file in files {
            progress(app, &mut last, done, total);
            let target = if keep_folders {
                export::subfolder(&folder, &file.path)
            } else {
                Ok(folder.clone())
            };
            match target.and_then(|to| {
                let r = export::recover_with(&input, &file, &to, &|| self.cancelled())?;
                Ok((to, r))
            }) {
                Ok((to, r)) => {
                    let relative = to
                        .strip_prefix(&folder)
                        .unwrap_or(std::path::Path::new(""))
                        .join(&r.name);
                    sums.push((
                        relative.to_string_lossy().replace('\\', "/"),
                        r.sha256.clone(),
                    ));
                    db.record_export(job_id, &r.name, r.bytes, Ok(&r.sha256))?;
                    report.push(json!({"name":r.name,"bytes":r.bytes,"sha256":r.sha256}))
                }
                Err(e) => {
                    let code = errors::code(&e);
                    db.record_export(job_id, &file.path, file.size, Err(code))?;
                    report.push(json!({"name":file.path,"error":code}));
                    break;
                }
            }
            done += file.size;
        }
        self.log("EXPORT", Some(&source.input));
        let manifest = !sums.is_empty() && manifest::write(&folder, &sums).is_ok();
        // What was not done is stated, not hidden.
        Ok(json!({"receipts":report,"requested":count,"manifest":manifest}))
    }

    /// Re-read the files of an earlier export and compare them with its manifest.
    pub fn verify_export(&self, app: &AppHandle) -> Result<Value> {
        let Some(folder) = folder(app)? else {
            return Ok(Value::Null);
        };
        self.cancel.store(false, Ordering::Relaxed);
        let result = manifest::verify(&folder, &|| self.cancelled())?;
        self.log("VERIFY_EXPORT", None);
        Ok(json!(result))
    }

    pub fn support_bundle(&self, app: &AppHandle) -> Result<Value> {
        let bytes = serde_json::to_vec_pretty(&self.diagnostics()?).map_err(|_| "IO_ERROR")?;
        save(app, "monthe-support.json", &bytes)
    }

    pub fn image(&self, app: &AppHandle, source_id: u64, resume: bool) -> Result<Value> {
        let Some(dir) = folder(app)? else {
            return Ok(Value::Null);
        };
        let (source, input) = self.input(source_id)?;
        if evidence::fingerprint(input.reader(), &source.key)? != source.fingerprint {
            return Err("IDENTITY_CHANGED");
        }
        self.cancel.store(false, Ordering::Relaxed);
        let mut last = None;
        let total = input.reader().len();
        let _awake = crate::keep_awake(self.settings()?.eviter_veille);
        let report = image::create_with(&input, &dir, resume, &mut |offset| {
            progress(app, &mut last, offset, total);
            if self.cancelled() {
                return Err(invalid("CANCELLED"));
            }
            Ok(())
        })
        .map_err(|e| errors::code(&e))?;
        self.log("IMAGE", Some(&source.input));
        Ok(json!(report))
    }

    pub fn report(
        &self,
        app: &AppHandle,
        job_id: i64,
        format: &str,
        operator: &str,
    ) -> Result<Value> {
        let format = Format::parse(format)?;
        let mask = self.settings()?.masquer_chemins;
        let bytes = self
            .reads
            .lock()
            .map_err(|_| "BUSY")?
            .report(job_id, format, operator, mask)?;
        save(
            app,
            &format!("monthe-session-{job_id}.{}", format.extension()),
            &bytes,
        )
    }

    pub fn export_history(&self, app: &AppHandle) -> Result<Value> {
        let jobs = self.reads.lock().map_err(|_| "BUSY")?.jobs()?;
        let bytes = serde_json::to_vec_pretty(&jobs).map_err(|_| "IO_ERROR")?;
        save(app, "monthe-history.json", &bytes)
    }

    pub fn export_session(&self, app: &AppHandle, job_id: i64) -> Result<Value> {
        let bytes = self
            .reads
            .lock()
            .map_err(|_| "BUSY")?
            .export_session(job_id)?;
        save(app, &format!("monthe-session-{job_id}.monthe.json"), &bytes)
    }

    pub fn import_session(&self, app: &AppHandle) -> Result<Value> {
        let Some(file) = app.dialog().file().blocking_pick_file() else {
            return Ok(Value::Null);
        };
        let path = file.into_path().map_err(|_| "INVALID_PATH")?;
        let meta = path.symlink_metadata().map_err(|_| "IO_ERROR")?;
        if !meta.is_file() || meta.len() > 64 << 20 {
            return Err("BAD_REQUEST");
        }
        let data = std::fs::read(path).map_err(|_| "IO_ERROR")?;
        let id = self
            .writes
            .try_lock()
            .map_err(|_| "BUSY")?
            .import_session(&data)?;
        Ok(json!(id))
    }

    /// MIG-01: list every problem before anything is copied.
    pub fn migration_plan(
        &self,
        app: &AppHandle,
        source_id: u64,
        target: &str,
        renames: bool,
    ) -> Result<Value> {
        let target = TargetFs::parse(target).map_err(|_| "UNSUPPORTED_FEATURE")?;
        let Some(backup) = folder(app)? else {
            return Ok(Value::Null);
        };
        let (_, input) = self.input(source_id)?;
        let guard = input.reserve(&backup, 0).map_err(|e| errors::code(&e))?;
        let tree = VolumeTree::new(input.reader()).map_err(|e| errors::code(&e))?;
        let free = fs2::available_space(guard.folder()).map_err(|_| "IO_ERROR")?;
        let plan =
            storage_manager::plan(&tree, target, free, renames).map_err(|e| errors::code(&e))?;
        let resumable = Migration::load(guard.folder()).ok().map(|m| m.stage);
        let summary = json!({
            "files":plan.files.len(),
            "total_bytes":plan.total_bytes,
            "free_bytes":plan.free_bytes,
            "problems":plan.problems.iter().take(500).collect::<Vec<_>>(),
            "problem_count":plan.problems.len(),
            "can_start":plan.can_start(),
            "resumable":resumable,
        });
        *self.migration.lock().map_err(|_| "BUSY")? = Some(Migrating {
            source_id,
            backup: guard.folder().to_owned(),
            plan,
        });
        Ok(summary)
    }

    /// Copy then compare (MIG-02). Safe to call again after an interruption.
    pub fn migration_run(&self, app: &AppHandle) -> Result<Value> {
        let state = self.migration.lock().map_err(|_| "BUSY")?;
        let active = state.as_ref().ok_or("UNKNOWN_JOB")?;
        let (source, input) = self.input(active.source_id)?;
        let tree = VolumeTree::new(input.reader()).map_err(|e| errors::code(&e))?;
        let backup = &active.backup;
        input.reserve(backup, 0).map_err(|e| errors::code(&e))?;
        let mut migration = match Migration::load(backup) {
            Ok(m) => m,
            Err(_) => {
                Migration::start(backup, "SOURCE", &active.plan).map_err(|e| errors::code(&e))?
            }
        };
        self.cancel.store(false, Ordering::Relaxed);
        let mut last = None;
        let mut check = |_: Stage, done: usize| {
            progress(app, &mut last, done as u64, active.plan.files.len() as u64);
            if self.cancelled() {
                return Err(invalid("CANCELLED"));
            }
            Ok(())
        };
        if migration.stage <= Stage::Copied {
            migration
                .copy(backup, &tree, &mut check)
                .and_then(|()| migration.compare(backup, &tree, &mut check))
                .map_err(|e| errors::code(&e))?;
        }
        self.log("MIGRATION_COMPARED", Some(&source.input));
        Ok(view(&migration))
    }

    /// `authorize` needs the typed phrase; the other steps need a folder chosen by the user.
    pub fn migration_step(&self, app: &AppHandle, step: &str, phrase: &str) -> Result<Value> {
        let backup = match self.migration.lock().map_err(|_| "BUSY")?.as_ref() {
            Some(active) => active.backup.clone(),
            None => return Err("UNKNOWN_JOB"),
        };
        let mut migration = Migration::load(&backup).map_err(|e| errors::code(&e))?;
        let mut go = |_: Stage, _: usize| Ok(());
        let result = match step {
            "authorize" => migration.authorize(&backup, phrase, &mut go),
            "reformatted" | "restore" => {
                let Some(volume) = folder(app)? else {
                    return Ok(view(&migration));
                };
                if step == "reformatted" {
                    migration.confirm_reformatted(&backup, &volume, &mut go)
                } else {
                    migration
                        .restore(&backup, &volume, &mut go)
                        .and_then(|()| migration.verify(&backup, &volume, &mut go))
                }
            }
            _ => return Err("BAD_REQUEST"),
        };
        result.map_err(|e| errors::code(&e))?;
        self.log("MIGRATION_STEP", None);
        Ok(view(&migration))
    }

    /// Simulation only: this process holds no code able to write on a support (SAFE-01).
    pub fn erase_plan(&self, source_id: u64) -> Result<Value> {
        let source = self.selected(source_id)?;
        let (identity, hazards) = match source.input.strip_prefix("disk:") {
            Some(id) => {
                let disk = inventory::list()
                    .map_err(|e| errors::code(&e))?
                    .into_iter()
                    .find(|d| d.id == id)
                    .ok_or("DEVICE_GONE")?;
                let hazards = sanitize::engine::Hazards {
                    system: disk.system,
                    mounted: disk.volumes.iter().any(|v| !v.mounts.is_empty()),
                    read_only: disk.read_only,
                    ..Default::default()
                };
                (
                    sanitize::Identity {
                        model: disk.model,
                        serial: disk.serial,
                        size: disk.bytes,
                        sector: disk.sector,
                        physical_sector: disk.physical_sector,
                        metadata: source.fingerprint,
                    },
                    hazards,
                )
            }
            None => (
                sanitize::Identity {
                    model: source.name,
                    serial: None,
                    size: source.size,
                    sector: 512,
                    physical_sector: 512,
                    metadata: source.fingerprint,
                },
                Default::default(),
            ),
        };
        let refusals = sanitize::engine::refusals(&identity, &hazards);
        Ok(json!({
            "method":sanitize::engine::METHOD,
            "limits":sanitize::engine::LIMITS,
            "phrase":sanitize::ErasePlan::new(identity.clone()).phrase,
            "identity":identity,
            "refusals":refusals,
            "simulation":true,
        }))
    }
}

fn view(m: &Migration) -> Value {
    json!({"stage":m.stage,"files":m.files.len(),"phrase":m.phrase(),"transformations":m.transformations.iter().take(500).collect::<Vec<_>>()})
}
