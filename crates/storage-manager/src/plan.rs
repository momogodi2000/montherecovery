// SPDX-License-Identifier: GPL-3.0-or-later
//! MIG-01: space, maximum size, forbidden names and collisions are listed before copying.
use crate::{File, Result, Tree};
use recovery_core::{block::files::invalid, export::safe_name};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetFs {
    Fat32,
    Exfat,
    Ntfs,
    Ext4,
}

impl TargetFs {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "fat32" => Ok(Self::Fat32),
            "exfat" => Ok(Self::Exfat),
            "ntfs" => Ok(Self::Ntfs),
            "ext4" => Ok(Self::Ext4),
            _ => Err(invalid("UNSUPPORTED_FEATURE")),
        }
    }
    pub fn max_file(self) -> u64 {
        match self {
            Self::Fat32 => u64::from(u32::MAX),
            _ => i64::MAX as u64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    TooLarge,
    ForbiddenName,
    Collision,
    NoSpace,
}

#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub kind: ProblemKind,
    pub path: String,
    /// True when accepting renames resolves it.
    pub renamable: bool,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub target: TargetFs,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub files: Vec<File>,
    pub problems: Vec<Problem>,
    pub skipped: Vec<String>,
    pub accept_renames: bool,
}

impl Plan {
    pub fn can_start(&self) -> bool {
        self.problems
            .iter()
            .all(|p| p.renamable && self.accept_renames)
    }
}

/// The backup is made on the host file system, so names must also be valid there.
fn component(name: &str) -> String {
    let mut s = safe_name(name);
    while s.encode_utf16().count() > 255 {
        s.pop();
    }
    s
}

fn numbered(path: &str, n: u32) -> String {
    let (dir, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
    let name = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
        _ => format!("{name} ({n})"),
    };
    if dir.is_empty() {
        name
    } else {
        format!("{dir}/{name}")
    }
}

/// `free_bytes` is the space available for the backup.
pub fn plan(
    tree: &dyn Tree,
    target: TargetFs,
    free_bytes: u64,
    accept_renames: bool,
) -> Result<Plan> {
    let listed = tree.files()?;
    let mut taken = HashSet::new();
    // A folder and a file cannot share a name once case is ignored.
    for (path, _) in &listed {
        let mut parts: Vec<_> = path.split('/').map(component).collect();
        parts.pop();
        while !parts.is_empty() {
            taken.insert(parts.join("/").to_lowercase());
            parts.pop();
        }
    }
    let (mut files, mut problems, mut total) = (Vec::new(), Vec::new(), 0u64);
    for (path, size) in listed {
        total = total.checked_add(size).ok_or(invalid("NO_SPACE"))?;
        let mut stored = path.split('/').map(component).collect::<Vec<_>>().join("/");
        if stored != path {
            problems.push(Problem {
                kind: ProblemKind::ForbiddenName,
                path: path.clone(),
                renamable: true,
            });
        }
        if !taken.insert(stored.to_lowercase()) {
            problems.push(Problem {
                kind: ProblemKind::Collision,
                path: path.clone(),
                renamable: true,
            });
            let base = stored.clone();
            let mut n = 2;
            while {
                stored = numbered(&base, n);
                !taken.insert(stored.to_lowercase())
            } {
                n += 1;
            }
        }
        if size > target.max_file() {
            problems.push(Problem {
                kind: ProblemKind::TooLarge,
                path: path.clone(),
                renamable: false,
            });
        }
        files.push(File {
            source: path,
            stored,
            size,
            sha256: None,
        });
    }
    if total > free_bytes {
        problems.push(Problem {
            kind: ProblemKind::NoSpace,
            path: String::new(),
            renamable: false,
        });
    }
    Ok(Plan {
        target,
        total_bytes: total,
        free_bytes,
        files,
        problems,
        skipped: tree.skipped(),
        accept_renames,
    })
}
