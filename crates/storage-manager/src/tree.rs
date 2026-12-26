// SPDX-License-Identifier: GPL-3.0-or-later
//! Readable file trees: a parsed volume (no driver needed) or an ordinary folder.
use crate::Result;
use recovery_core::{
    block::{
        files::{invalid, Entry},
        sha256, BlockSource, ImageSource,
    },
    quick,
};
use std::{collections::HashMap, path::Path, path::PathBuf};

pub trait Tree {
    /// `(path with '/' separators, size)` for every live file.
    fn files(&self) -> Result<Vec<(String, u64)>>;
    /// Names of items that cannot be copied, reported in the manifest.
    fn skipped(&self) -> Vec<String> {
        Vec::new()
    }
    fn with_file(
        &self,
        path: &str,
        read: &mut dyn FnMut(&dyn BlockSource) -> Result<()>,
    ) -> Result<()>;
    fn digest(&self, path: &str) -> Result<String> {
        let mut digest = String::new();
        self.with_file(path, &mut |src| {
            digest = sha256(src)?;
            Ok(())
        })?;
        Ok(digest)
    }
}

const MAX_FILES: usize = 1_000_000;

/// Live files of a FAT32, exFAT, NTFS or EXT4 volume read by our own parsers.
pub struct VolumeTree<'a> {
    source: &'a dyn BlockSource,
    entries: HashMap<String, Entry>,
}

impl<'a> VolumeTree<'a> {
    pub fn new(source: &'a dyn BlockSource) -> Result<Self> {
        let mut entries = HashMap::new();
        quick::list(source, &mut |e| {
            if e.deleted {
                return Ok(());
            }
            if entries.len() >= MAX_FILES {
                return Err(invalid("too many files"));
            }
            // Two partitions may hold the same path: never silently drop one.
            if entries.insert(e.path.clone(), e).is_some() {
                return Err(invalid("AMBIGUOUS_PATH"));
            }
            Ok(())
        })?;
        Ok(Self { source, entries })
    }
}

impl Tree for VolumeTree<'_> {
    fn files(&self) -> Result<Vec<(String, u64)>> {
        let mut out: Vec<_> = self
            .entries
            .values()
            .map(|e| (e.path.trim_start_matches('/').to_owned(), e.size))
            .collect();
        out.sort();
        Ok(out)
    }
    fn with_file(
        &self,
        path: &str,
        read: &mut dyn FnMut(&dyn BlockSource) -> Result<()>,
    ) -> Result<()> {
        let entry = self
            .entries
            .get(path)
            .or_else(|| self.entries.get(&format!("/{path}")))
            .ok_or(invalid("SOURCE_CHANGED"))?;
        read(&entry.view(self.source)?)
    }
}

pub struct DirTree {
    root: PathBuf,
}

impl DirTree {
    pub fn new(root: &Path) -> Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
        })
    }
    fn walk(&self, files: &mut Vec<(String, u64)>, skipped: &mut Vec<String>) -> Result<()> {
        let mut pending = vec![(self.root.clone(), String::new(), 0)];
        while let Some((dir, prefix, depth)) = pending.pop() {
            if depth > 64 {
                return Err(invalid("directory depth or breadth"));
            }
            for entry in dir.read_dir()? {
                let entry = entry?;
                let Some(name) = entry.file_name().to_str().map(String::from) else {
                    return Err(invalid("non-UTF8 name"));
                };
                let path = format!("{prefix}{name}");
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    pending.push((entry.path(), format!("{path}/"), depth + 1));
                } else if kind.is_file() {
                    files.push((path, entry.metadata()?.len()));
                } else {
                    skipped.push(path);
                }
                if files.len() > MAX_FILES {
                    return Err(invalid("too many files"));
                }
            }
        }
        files.sort();
        Ok(())
    }
}

impl Tree for DirTree {
    fn files(&self) -> Result<Vec<(String, u64)>> {
        let mut files = Vec::new();
        self.walk(&mut files, &mut Vec::new())?;
        Ok(files)
    }
    fn skipped(&self) -> Vec<String> {
        let mut skipped = Vec::new();
        // A walk error is reported by `files`, which every plan calls first.
        let _ = self.walk(&mut Vec::new(), &mut skipped);
        skipped
    }
    fn with_file(
        &self,
        path: &str,
        read: &mut dyn FnMut(&dyn BlockSource) -> Result<()>,
    ) -> Result<()> {
        if path
            .split('/')
            .any(|c| c.is_empty() || c == "." || c == ".." || c.contains(['\\', ':']))
        {
            return Err(invalid("path encoding"));
        }
        let full = self.root.join(path);
        // Links could point outside the chosen folder.
        if !full.canonicalize()?.starts_with(&self.root) {
            return Err(invalid("path encoding"));
        }
        read(&ImageSource::open(&full, 512)?)
    }
}
