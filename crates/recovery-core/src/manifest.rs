// SPDX-License-Identifier: GPL-3.0-or-later
//! `SHA256SUMS` beside exported files, and the later check against it.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

const PREFIX: &str = "SHA256SUMS";
const LIMIT: u64 = 4 << 20;

/// Write `(relative path, digest)` lines to a new file; nothing is ever replaced.
pub fn write(folder: &Path, entries: &[(String, String)]) -> std::io::Result<PathBuf> {
    for n in 1..1000 {
        let name = if n == 1 {
            PREFIX.to_owned()
        } else {
            format!("{PREFIX}-{n}")
        };
        let path = folder.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                for (name, digest) in entries {
                    writeln!(file, "{digest}  {name}")?;
                }
                file.sync_all()?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Verification {
    pub ok: u32,
    pub changed: Vec<String>,
    pub missing: Vec<String>,
    /// Lines that are malformed or point outside the folder.
    pub rejected: u32,
}

fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    let relative = Path::new(name);
    let plain = !name.is_empty()
        && !name.contains(['\\', ':'])
        && relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    plain.then(|| folder.join(relative))
}

fn digest(path: &Path) -> std::io::Result<String> {
    // A link could point anywhere: only real files are read.
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    loop {
        match file.read(&mut buf)? {
            0 => return Ok(format!("{:x}", hash.finalize())),
            n => hash.update(&buf[..n]),
        }
    }
}

/// Check every manifest of `folder`.
pub fn verify(folder: &Path, cancelled: &dyn Fn() -> bool) -> Result<Verification, &'static str> {
    let mut out = Verification::default();
    let mut found = false;
    for entry in fs::read_dir(folder).map_err(|_| "IO_ERROR")?.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|n| n.starts_with(PREFIX)) else {
            continue;
        };
        let meta = fs::symlink_metadata(folder.join(name)).map_err(|_| "IO_ERROR")?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err("INVALID_PATH");
        }
        found = true;
        for line in fs::read_to_string(folder.join(name))
            .map_err(|_| "IO_ERROR")?
            .lines()
        {
            if cancelled() {
                return Err("CANCELLED");
            }
            let parsed = line
                .split_once("  ")
                .filter(|(hex, _)| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
            let Some((hex, file)) = parsed else {
                out.rejected += 1;
                continue;
            };
            let Some(path) = inside(folder, file) else {
                out.rejected += 1;
                continue;
            };
            match digest(&path) {
                Ok(actual) if actual.eq_ignore_ascii_case(hex) => out.ok += 1,
                Ok(_) => out.changed.push(file.to_owned()),
                Err(_) => out.missing.push(file.to_owned()),
            }
        }
    }
    if found {
        Ok(out)
    } else {
        Err("DEVICE_GONE")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_changes_missing_files_and_escapes() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a/one"), b"one").unwrap();
        fs::write(dir.path().join("two"), b"two").unwrap();
        let one = digest(&dir.path().join("a/one")).unwrap();
        let entries = [
            ("a/one".to_owned(), one.clone()),
            ("two".to_owned(), digest(&dir.path().join("two")).unwrap()),
        ];
        write(dir.path(), &entries).unwrap();
        write(dir.path(), &[("../outside".to_owned(), one.clone())]).unwrap();
        write(dir.path(), &[("gone".to_owned(), one)]).unwrap();
        fs::write(dir.path().join("two"), b"2wo").unwrap();
        let result = verify(dir.path(), &|| false).unwrap();
        assert_eq!(
            (result.ok, result.rejected, result.changed, result.missing),
            (1, 1, vec!["two".to_owned()], vec!["gone".to_owned()])
        );
    }
}
