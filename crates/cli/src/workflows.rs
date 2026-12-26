// SPDX-License-Identifier: GPL-3.0-or-later
//! Reports, migration and erase planning. Planning commands write nothing on the source.
use recovery_core::{
    block::{files::invalid, inventory, BlockError, BlockSource, ImageSource},
    destination::RecoverySource,
};
use serde_json::{json, Value};
use std::path::Path;
use storage_manager::{Migration, Stage, TargetFs, VolumeTree};

fn sessions(db: &str) -> Result<evidence::Store, BlockError> {
    // Opening must not create a database as a side effect of a typo.
    if !Path::new(db).is_file() {
        return Err(invalid("UNKNOWN_JOB"));
    }
    evidence::Store::open(Path::new(db)).map_err(invalid)
}

pub fn history(db: &str) -> Result<Value, BlockError> {
    Ok(json!({"sessions":sessions(db)?.jobs().map_err(invalid)?}))
}

/// `report <db> <job> <json|csv|pdf> <new file> <operator>`
pub fn report(args: &[String]) -> Result<Value, BlockError> {
    let job = args[2].parse().map_err(|_| invalid("UNKNOWN_JOB"))?;
    let format = evidence::report::Format::parse(&args[3]).map_err(invalid)?;
    let bytes = sessions(&args[1])?
        .report(job, format, &args[5], true)
        .map_err(invalid)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&args[4])?;
    std::io::Write::write_all(&mut file, &bytes)?;
    Ok(json!({"written":bytes.len(),"paths_masked":true}))
}

// A file and its own directory cannot satisfy the separate-disk policy.
// Reject this case even on runners where the OS cannot resolve a physical disk.
fn migration_source(input: &str, folder: &Path) -> Result<RecoverySource, BlockError> {
    if !input.starts_with("disk:") {
        let path = Path::new(input).canonicalize()?;
        if path.is_file() && path.parent() == Some(folder.canonicalize()?.as_path()) {
            return Err(invalid("DEST_SAME_DISK"));
        }
    }
    RecoverySource::open(input)
}

/// `migrate-plan <source> <fat32|exfat|ntfs|ext4> <backup folder> [--accept-renames]`
pub fn migrate_plan(args: &[String], renames: bool) -> Result<Value, BlockError> {
    let source = migration_source(&args[1], Path::new(&args[3]))?;
    let tree = VolumeTree::new(source.reader())?;
    let free = source.reserve(Path::new(&args[3]), 0)?;
    let plan = storage_manager::plan(
        &tree,
        TargetFs::parse(&args[2])?,
        fs_free(free.folder())?,
        renames,
    )?;
    let mut value = serde_json::to_value(&plan).map_err(|_| invalid("report"))?;
    value["can_start"] = json!(plan.can_start());
    Ok(value)
}

fn fs_free(folder: &Path) -> Result<u64, BlockError> {
    Ok(fs2::available_space(folder)?)
}

/// Inventory, copy and compare. Resumes an interrupted folder.
pub fn migrate(args: &[String], renames: bool) -> Result<Value, BlockError> {
    let source = migration_source(&args[1], Path::new(&args[3]))?;
    let tree = VolumeTree::new(source.reader())?;
    let folder = Path::new(&args[3]);
    let guard = source.reserve(folder, 0)?;
    let folder = guard.folder();
    let mut migration = if folder.join("migration.json").is_file() {
        Migration::load(folder)?
    } else {
        let plan =
            storage_manager::plan(&tree, TargetFs::parse(&args[2])?, fs_free(folder)?, renames)?;
        Migration::start(folder, "SOURCE", &plan)?
    };
    let mut last = std::time::Instant::now();
    let mut check = |_: Stage, _: usize| {
        if last.elapsed().as_secs() >= 30 {
            guard.confirm(folder)?;
            last = std::time::Instant::now();
        }
        Ok(())
    };
    if migration.stage <= Stage::Copied {
        migration.copy(folder, &tree, &mut check)?;
        migration.compare(folder, &tree, &mut check)?;
    }
    Ok(state(&migration))
}

fn state(m: &Migration) -> Value {
    json!({"stage":m.stage,"files":m.files.len(),"phrase":m.phrase(),"transformations":m.transformations,"backup_kept":true})
}

/// `migration <folder> status|authorize <phrase>|reformatted <volume>|restore <volume>|rollback <folder>`
pub fn migration(args: &[String]) -> Result<Value, BlockError> {
    let folder = Path::new(&args[1]);
    let mut m = Migration::load(folder)?;
    let mut go = |_: Stage, _: usize| Ok(());
    match (args[2].as_str(), args.get(3)) {
        ("status", None) => (),
        ("authorize", Some(phrase)) => m.authorize(folder, phrase, &mut go)?,
        ("reformatted", Some(volume)) => {
            m.confirm_reformatted(folder, Path::new(volume), &mut go)?
        }
        ("restore", Some(volume)) => {
            m.restore(folder, Path::new(volume), &mut go)?;
            m.verify(folder, Path::new(volume), &mut go)?;
        }
        ("rollback", Some(to)) => m.copy_back(folder, Path::new(to), &mut go)?,
        _ => return Err(invalid("BAD_REQUEST")),
    }
    Ok(state(&m))
}

/// `erase-plan <image|disk:id>`: identity, method, limits and refusals. Nothing is written.
pub fn erase_plan(target: &str) -> Result<Value, BlockError> {
    if let Some(id) = target.strip_prefix("disk:") {
        let disk = inventory::list()?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or(invalid("DEVICE_GONE"))?;
        let identity = sanitize::Identity {
            model: disk.model.clone(),
            serial: disk.serial.clone(),
            size: disk.bytes,
            sector: disk.sector,
            physical_sector: disk.physical_sector,
            metadata: String::new(),
        };
        let hazards = sanitize::engine::Hazards {
            system: disk.system,
            mounted: disk.volumes.iter().any(|v| !v.mounts.is_empty()),
            read_only: disk.read_only,
            ..Default::default()
        };
        return Ok(describe(identity, hazards));
    }
    // Described from a read-only handle: the CLI never links the write assistant (SAFE-01).
    let path = Path::new(target)
        .canonicalize()
        .map_err(|_| invalid("DEVICE_GONE"))?;
    let source = ImageSource::open(&path, 512)?;
    let identity = sanitize::Identity {
        model: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        serial: None,
        size: source.len(),
        sector: 512,
        physical_sector: 512,
        metadata: String::new(),
    };
    let hazards = sanitize::engine::Hazards {
        read_only: path.metadata()?.permissions().readonly(),
        ..Default::default()
    };
    Ok(describe(identity, hazards))
}

fn describe(identity: sanitize::Identity, hazards: sanitize::engine::Hazards) -> Value {
    let refusals = sanitize::engine::refusals(&identity, &hazards);
    json!({
        "method":sanitize::engine::METHOD,
        "limits":sanitize::engine::LIMITS,
        "phrase":sanitize::ErasePlan::new(identity.clone()).phrase,
        "identity":identity,
        "refusals":refusals,
        "simulation":true,
        "bytes_written":0,
    })
}
