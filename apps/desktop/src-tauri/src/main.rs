#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use evidence::{Result, Store};
use recovery_core::{
    block::{inventory, BlockError, BlockSource, ImageSource},
    destination::RecoverySource,
    export, probe,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone)]
struct Source {
    input: String,
    key: String,
    fingerprint: String,
}
struct Desktop {
    db: PathBuf,
    next: AtomicU64,
    sources: Mutex<HashMap<u64, Source>>,
    controls: Mutex<HashMap<i64, Arc<AtomicU8>>>,
    _lock: std::fs::File,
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
    ListDevices,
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
    },
    ExportSelection {
        source_id: u64,
        job_id: i64,
        ids: Vec<i64>,
    },
    Image {
        source_id: u64,
        resume: bool,
    },
}

fn block(err: BlockError) -> &'static str {
    match err {
        BlockError::Invalid(s) => s,
        BlockError::OutOfBounds { .. } => "OUT_OF_BOUNDS",
        BlockError::Io(e) => match e.kind() {
            std::io::ErrorKind::PermissionDenied => "ACCESS_DENIED",
            std::io::ErrorKind::AlreadyExists => "EXISTS",
            std::io::ErrorKind::NotFound => "DEVICE_GONE",
            _ => "IO_ERROR",
        },
    }
}
fn reader(input: &str) -> Result<(Box<dyn BlockSource + Send>, String)> {
    if let Some(id) = input.strip_prefix("disk:") {
        let d = inventory::list()
            .map_err(block)?
            .into_iter()
            .find(|v| v.id == id)
            .ok_or("DEVICE_GONE")?;
        let key = format!(
            "{}|{:?}|{}|{}",
            d.model, d.serial, d.bytes, d.physical_sector
        );
        Ok((
            Box::new(inventory::DeviceSource::open(&d).map_err(block)?),
            key,
        ))
    } else {
        let path = Path::new(input).canonicalize().map_err(|_| "DEVICE_GONE")?;
        let key = path.to_string_lossy().to_string();
        Ok((Box::new(ImageSource::open(&path, 512).map_err(block)?), key))
    }
}
impl Desktop {
    fn select(&self, input: String, name: String) -> Result<Value> {
        let (src, key) = reader(&input)?;
        let fingerprint = evidence::fingerprint(&*src, &key)?;
        let kind = probe::probe(&*src, 0).map_err(block)?;
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let mut sources = self.sources.lock().map_err(|_| "BUSY")?;
        if sources.len() >= 64 {
            sources.clear()
        }
        sources.insert(
            id,
            Source {
                input,
                key,
                fingerprint,
            },
        );
        Ok(
            json!({"id":id,"name":name,"size":src.len(),"sector":src.sector_size(),"format":format!("{kind:?}")}),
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
    ) -> Result<Value> {
        let source = self.selected(source_id)?;
        let (src, key) = reader(&source.input)?;
        if source.fingerprint != evidence::fingerprint(&*src, &key)? {
            return Err("IDENTITY_CHANGED");
        }
        let mut db = Store::open(&self.db)?;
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
            db.create(&*src, &key, mode)?
        };
        let flag = Arc::new(AtomicU8::new(0));
        controls.insert(id, flag.clone());
        drop(controls);
        tauri::async_runtime::spawn_blocking(move || {
            let _ = db.run(id, &*src, &key, &flag, |_, _| {});
            let desktop = app.state::<Desktop>();
            if let Ok(mut map) = desktop.controls.lock() {
                map.remove(&id);
            };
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
    fn process(&self, app: AppHandle, cmd: Command) -> Result<Value> {
        match cmd {
            Command::ListDevices => Ok(json!(inventory::list().map_err(block)?)),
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
            Command::Probe { disk } => self.select(format!("disk:{disk}"), format!("Disk {disk}")),
            Command::History => Ok(json!(Store::open(&self.db)?.jobs()?)),
            Command::Delete { job_id } => {
                Store::open(&self.db)?.delete(job_id)?;
                Ok(Value::Null)
            }
            Command::StartScan { source_id, mode } => self.start(app, source_id, &mode, None),
            Command::ResumeJob { source_id, job_id } => {
                self.start(app, source_id, "", Some(job_id))
            }
            Command::PauseJob { job_id } => self.stop(job_id, 1),
            Command::CancelJob { job_id } => self.stop(job_id, 2),
            Command::ListCandidates {
                job_id,
                status,
                search,
                after,
                limit,
            } => Ok(json!(
                Store::open(&self.db)?.page(job_id, after, &status, &search, limit)?
            )),
            Command::ExportSelection {
                source_id,
                job_id,
                ids,
            } => {
                if ids.is_empty() || ids.len() > 500 {
                    return Err("PAGE_LIMIT");
                }
                let Some(folder) = app.dialog().file().blocking_pick_folder() else {
                    return Ok(Value::Null);
                };
                let folder = folder.into_path().map_err(|_| "INVALID_PATH")?;
                let src = self.selected(source_id)?;
                let input = RecoverySource::open(&src.input).map_err(block)?;
                let db = Store::open(&self.db)?;
                let job = db.checked(job_id, input.reader(), &src.key)?;
                if job.state != "done" || job.fingerprint != src.fingerprint {
                    return Err("JOB_STATE");
                }
                let mut files = Vec::new();
                let mut total = 0u64;
                for id in ids {
                    let file = db.selected(job_id, id)?;
                    file.view(input.reader()).map_err(block)?;
                    total = total.checked_add(file.size).ok_or("NO_SPACE")?;
                    files.push(file);
                }
                input.reserve(&folder, total).map_err(block)?;
                let mut report = vec![];
                for file in files {
                    match export::recover(&input, &file, &folder) {
                        Ok(r) => {
                            report.push(json!({"name":r.name,"bytes":r.bytes,"sha256":r.sha256}))
                        }
                        Err(e) => {
                            report.push(json!({"name":file.path,"error":block(e)}));
                            break;
                        }
                    }
                }
                Ok(json!(report))
            }
            Command::Image { source_id, resume } => {
                let Some(folder) = app.dialog().file().blocking_pick_folder() else {
                    return Ok(Value::Null);
                };
                let src = self.selected(source_id)?;
                let input = RecoverySource::open(&src.input).map_err(block)?;
                if evidence::fingerprint(input.reader(), &src.key)? != src.fingerprint {
                    return Err("IDENTITY_CHANGED");
                }
                let dir = folder.into_path().map_err(|_| "INVALID_PATH")?;
                Ok(json!(
                    recovery_core::image::create(&input, &dir, resume).map_err(block)?
                ))
            }
        }
    }
}

#[tauri::command]
async fn request(app: AppHandle, message: Request) -> std::result::Result<Value, String> {
    let id = message.id;
    if message.v != 1 {
        return Err("VERSION".into());
    }

    let response = tauri::async_runtime::spawn_blocking(move || {
        app.state::<Desktop>().process(app.clone(), message.command)
    })
    .await
    .map_err(|_| "WORKER")?;
    Ok(match response {
        Ok(data) => json!({"v":1,"id":id,"ok":true,"data":data}),
        Err(code) => json!({"v":1,"id":id,"ok":false,"error":{"code":code}}),
    })
}

#[cfg(windows)]
fn standard_account() -> bool {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return false;
    };
    std::process::Command::new(PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
 .args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; $p=[Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent(); if($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){exit 1}; exit 0"]).output().is_ok_and(|r|r.status.success())
}
#[cfg(target_os = "linux")]
fn standard_account() -> bool {
    std::process::Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .is_ok_and(|v| {
            v.status.success()
                && String::from_utf8_lossy(&v.stdout)
                    .trim()
                    .parse::<u32>()
                    .is_ok_and(|uid| uid != 0)
        })
}
fn main() {
    if !standard_account() {
        eprintln!("Use a standard account / Utilisez un compte standard.");
        std::process::exit(1)
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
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
            let db = dir.join("sessions.db");
            Store::open(&db)
                .and_then(|s| s.interrupt())
                .map_err(std::io::Error::other)?;
            app.manage(Desktop {
                db,
                next: AtomicU64::new(1),
                sources: Mutex::default(),
                controls: Mutex::default(),
                _lock: lock,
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
