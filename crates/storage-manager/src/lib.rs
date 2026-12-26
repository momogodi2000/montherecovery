//! MIG-01–05, UC5. Copy, compare, authorise, then restore. The source is only read and the
//! backup is never deleted: this crate contains no removal of backed-up data.
pub mod plan;
pub mod tree;

pub use plan::{plan, Plan, Problem, ProblemKind, TargetFs};
pub use tree::{DirTree, Tree, VolumeTree};

use recovery_core::{
    block::files::invalid,
    block::{BlockError, BlockSource},
    journal::now_utc,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, BlockError>;

const JOURNAL: &str = "migration.json";
const DATA: &str = "data";

/// D2 p. 9. A support never goes from `Copied` to `Reformatted` without `Compared`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Inventoried,
    Copied,
    Compared,
    Authorized,
    Reformatted,
    Restored,
    Verified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct File {
    pub source: String,
    pub stored: String,
    pub size: u64,
    pub sha256: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Migration {
    pub version: u8,
    pub label: String,
    pub target: TargetFs,
    pub stage: Stage,
    pub updated_utc: String,
    pub files: Vec<File>,
    /// MIG-05: every change of name, and what a file copy cannot carry over.
    pub transformations: Vec<String>,
}

/// Called before each file and each stage change; returning an error simulates or honours
/// an interruption. The journal on disk always describes a resumable state.
pub type Checkpoint<'a> = dyn FnMut(Stage, usize) -> Result<()> + 'a;

/// Copy through a temporary file so that a name never designates partial content.
fn copy_file(src: &dyn BlockSource, target: &Path) -> Result<String> {
    let parent = target.parent().ok_or(invalid("destination directory"))?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".monthe-")
        .suffix(".partial")
        .tempfile_in(parent)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    let mut pos = 0;
    while pos < src.len() {
        let n = (src.len() - pos).min(buf.len() as u64) as usize;
        src.read_at(pos, &mut buf[..n])?;
        hash.update(&buf[..n]);
        tmp.write_all(&buf[..n])?;
        pos += n as u64;
    }
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(target).map_err(|e| e.error)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn hash_file(path: &Path) -> Result<(u64, String)> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    let mut size = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok((size, format!("{:x}", hash.finalize())));
        }
        hash.update(&buf[..n]);
        size += n as u64;
    }
}

/// Entries that a freshly formatted volume may already hold.
fn system_entry(name: &std::ffi::OsStr) -> bool {
    name == "System Volume Information" || name == "lost+found" || name == "$RECYCLE.BIN"
}

impl Migration {
    pub fn phrase(&self) -> String {
        format!("REFORMATER {}", self.label)
    }

    /// Record the inventory in an empty backup folder. Blocking problems stop here (MIG-01).
    pub fn start(folder: &Path, label: &str, plan: &Plan) -> Result<Self> {
        if !plan.can_start() {
            return Err(invalid("MIGRATION_BLOCKED"));
        }
        if folder.read_dir()?.next().is_some() {
            return Err(invalid("empty folder required"));
        }
        let mut transformations: Vec<String> = plan
            .files
            .iter()
            .filter(|f| f.source != f.stored)
            .map(|f| format!("renamed: {} -> {}", f.source, f.stored))
            .collect();
        transformations.push(
            "not preserved: permissions, owners, links, alternate streams, empty folders".into(),
        );
        transformations.extend(plan.skipped.iter().map(|s| format!("not copied: {s}")));
        let migration = Self {
            version: 1,
            label: label.chars().filter(|c| !c.is_control()).take(64).collect(),
            target: plan.target,
            stage: Stage::Inventoried,
            updated_utc: now_utc(),
            files: plan.files.clone(),
            transformations,
        };
        migration.save(folder)?;
        Ok(migration)
    }

    pub fn load(folder: &Path) -> Result<Self> {
        let path = folder.join(JOURNAL);
        if fs::metadata(&path)?.len() > 512 << 20 {
            return Err(invalid("migration journal"));
        }
        let m: Self = serde_json::from_slice(&fs::read(path)?)
            .map_err(|_| invalid("migration journal"))?;
        let safe = |p: &str| {
            !p.is_empty()
                && p.split('/')
                    .all(|c| !c.is_empty() && recovery_core::export::safe_name(c) == c)
        };
        if m.version != 1 || !m.files.iter().all(|f| safe(&f.stored)) {
            return Err(invalid("migration journal"));
        }
        Ok(m)
    }

    fn save(&self, folder: &Path) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
        tmp.write_all(
            &serde_json::to_vec_pretty(self).map_err(|_| invalid("migration journal"))?,
        )?;
        tmp.as_file().sync_all()?;
        tmp.persist(folder.join(JOURNAL)).map_err(|e| e.error)?;
        Ok(())
    }

    fn advance(&mut self, folder: &Path, stage: Stage, check: &mut Checkpoint) -> Result<()> {
        check(stage, self.files.len())?;
        self.stage = stage;
        self.updated_utc = now_utc();
        self.save(folder)
    }

    fn require(&self, allowed: &[Stage]) -> Result<()> {
        allowed
            .contains(&self.stage)
            .then_some(())
            .ok_or(invalid("MIGRATION_STAGE"))
    }

    fn backup(&self, folder: &Path, file: &File) -> PathBuf {
        folder.join(DATA).join(&file.stored)
    }

    /// Resumable: files already recorded and still identical are not copied again.
    pub fn copy(&mut self, folder: &Path, tree: &dyn Tree, check: &mut Checkpoint) -> Result<()> {
        self.require(&[Stage::Inventoried, Stage::Copied])?;
        for i in 0..self.files.len() {
            check(Stage::Copied, i)?;
            let file = self.files[i].clone();
            let target = self.backup(folder, &file);
            if target.try_exists()? {
                // Written before an interruption: accept only an identical copy.
                let (size, digest) = hash_file(&target)?;
                let source = tree.digest(&file.source)?;
                if size != file.size || digest != source {
                    return Err(invalid("HASH_MISMATCH"));
                }
                self.files[i].sha256 = Some(digest);
            } else {
                let mut digest = String::new();
                tree.with_file(&file.source, &mut |src| {
                    if src.len() != file.size {
                        return Err(invalid("SOURCE_CHANGED"));
                    }
                    digest = copy_file(src, &target)?;
                    Ok(())
                })?;
                self.files[i].sha256 = Some(digest);
            }
            self.save(folder)?;
        }
        self.advance(folder, Stage::Copied, check)
    }

    /// MIG-02: sizes and SHA-256 of the source and of the backup, both read again.
    pub fn compare(
        &mut self,
        folder: &Path,
        tree: &dyn Tree,
        check: &mut Checkpoint,
    ) -> Result<()> {
        self.require(&[Stage::Copied, Stage::Compared])?;
        for (i, file) in self.files.iter().enumerate() {
            check(Stage::Compared, i)?;
            let (size, digest) = hash_file(&self.backup(folder, file))?;
            if size != file.size
                || Some(&digest) != file.sha256.as_ref()
                || digest != tree.digest(&file.source)?
            {
                return Err(invalid("HASH_MISMATCH"));
            }
        }
        self.advance(folder, Stage::Compared, check)
    }

    /// MIG-03, RG-12: the only door to reformatting.
    pub fn authorize(&mut self, folder: &Path, typed: &str, check: &mut Checkpoint) -> Result<()> {
        self.require(&[Stage::Compared])?;
        if typed != self.phrase() {
            return Err(invalid("PHRASE_MISMATCH"));
        }
        self.advance(folder, Stage::Authorized, check)
    }

    /// The user reformats with the operating system tool; we verify the volume is now empty.
    pub fn confirm_reformatted(
        &mut self,
        folder: &Path,
        volume: &Path,
        check: &mut Checkpoint,
    ) -> Result<()> {
        self.require(&[Stage::Authorized])?;
        for entry in volume.read_dir()? {
            if !system_entry(&entry?.file_name()) {
                return Err(invalid("TARGET_NOT_EMPTY"));
            }
        }
        self.advance(folder, Stage::Reformatted, check)
    }

    /// Resumable and never overwrites a different file.
    pub fn restore(
        &mut self,
        folder: &Path,
        volume: &Path,
        check: &mut Checkpoint,
    ) -> Result<()> {
        self.require(&[Stage::Reformatted, Stage::Restored])?;
        self.copy_back(folder, volume, check)?;
        self.advance(folder, Stage::Restored, check)
    }

    /// Roll back: put the verified backup into any folder, without changing the stage.
    pub fn copy_back(&self, folder: &Path, to: &Path, check: &mut Checkpoint) -> Result<()> {
        if self.stage < Stage::Compared {
            return Err(invalid("MIGRATION_STAGE"));
        }
        for (i, file) in self.files.iter().enumerate() {
            check(Stage::Restored, i)?;
            let target = to.join(&file.stored);
            if target.try_exists()? {
                if Some(&hash_file(&target)?.1) != file.sha256.as_ref() {
                    return Err(invalid("EXISTS"));
                }
                continue;
            }
            let backup = DirTree::new(&folder.join(DATA))?;
            backup.with_file(&file.stored, &mut |src| {
                if Some(copy_file(src, &target)?) != file.sha256 {
                    return Err(invalid("HASH_MISMATCH"));
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn verify(&mut self, folder: &Path, volume: &Path, check: &mut Checkpoint) -> Result<()> {
        self.require(&[Stage::Restored, Stage::Verified])?;
        for (i, file) in self.files.iter().enumerate() {
            check(Stage::Verified, i)?;
            let (size, digest) = hash_file(&volume.join(&file.stored))?;
            if size != file.size || Some(digest) != file.sha256 {
                return Err(invalid("HASH_MISMATCH"));
            }
        }
        self.advance(folder, Stage::Verified, check)
    }
}
