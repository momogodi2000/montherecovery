// SPDX-License-Identifier: GPL-3.0-or-later
//! Garde-fous de l'export : nom sûr et destination distincte de la source.
#[derive(Debug, PartialEq, Eq)]
pub enum ExportError {
    SameDisk,
    NotEnoughSpace,
}

/// Refuse l'export sur le disque source ou sans espace suffisant (REC-06).
pub fn check_destination(
    src_disk: &str,
    dst_disk: &str,
    need: u64,
    free: u64,
) -> std::result::Result<(), ExportError> {
    if src_disk == dst_disk {
        return Err(ExportError::SameDisk);
    }
    if need > free {
        return Err(ExportError::NotEnoughSpace);
    }
    Ok(())
}

/// Neutralise séparateurs, « .. », caractères interdits et noms réservés Windows.
pub fn safe_name(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(200)
        .collect();
    s = s.trim_matches(|c| c == '.' || c == ' ').to_string();
    while s.len() > 200 {
        s.pop();
    }
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let numbered = (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.len() == 4
        && matches!(stem.as_bytes()[3], b'1'..=b'9');
    if s.is_empty() || numbered || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        s.insert(0, '_');
    }
    s
}

use crate::destination::RecoverySource;
use block_io::{files::*, BlockSource};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Seek, Write},
    path::Path,
};

#[derive(Debug)]
pub struct Receipt {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

/// Only export ranges selected from the same read-only source.
pub fn recover(source: &RecoverySource, entry: &Entry, folder: &Path) -> Result<Receipt> {
    recover_with(source, entry, folder, &|| false)
}

/// Create the entry's folders below `folder`, one sanitised name at a time.
/// An existing link is never followed.
pub fn subfolder(folder: &Path, entry_path: &str) -> Result<std::path::PathBuf> {
    let mut current = folder.to_owned();
    let mut parts: Vec<&str> = entry_path.split('/').filter(|p| !p.is_empty()).collect();
    parts.pop();
    if parts.len() > 32 {
        return Err(invalid("INVALID_PATH"));
    }
    for part in parts {
        current.push(safe_name(part));
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => (),
            Ok(_) => return Err(invalid("EXISTS")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(&current)?,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(current)
}

/// `cancelled` is polled before every block; a cancelled copy leaves no file behind.
pub fn recover_with(
    source: &RecoverySource,
    entry: &Entry,
    folder: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<Receipt> {
    let file = entry.view(source.reader())?;
    let dest = source.reserve(folder, file.len())?;
    let name = entry.path.rsplit('/').next().unwrap_or_default();
    write_verified(
        &file,
        name,
        dest.folder(),
        |path| {
            if cancelled() {
                return Err(invalid("CANCELLED"));
            }
            dest.confirm(path)
        },
        cancelled,
    )
}

fn write_verified(
    src: &dyn BlockSource,
    raw: &str,
    folder: &Path,
    confirm: impl Fn(&Path) -> Result<()>,
    cancelled: &dyn Fn() -> bool,
) -> Result<Receipt> {
    let name = safe_name(raw);
    let target = folder.join(&name);
    confirm(folder)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".monthe-")
        .suffix(".partial")
        .tempfile_in(folder)?;
    confirm(tmp.path())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1024 * 1024];
    let mut pos = 0;
    while pos < src.len() {
        if cancelled() {
            return Err(invalid("CANCELLED"));
        }
        let n = (src.len() - pos).min(buf.len() as u64) as usize;
        src.read_at(pos, &mut buf[..n])?;
        hash.update(&buf[..n]);
        tmp.write_all(&buf[..n])?;
        pos += n as u64;
    }
    tmp.as_file().sync_all()?;
    tmp.rewind()?;
    let mut compare = Sha256::new();
    let mut bytes = 0;
    loop {
        let n = tmp.read(&mut buf)?;
        if n == 0 {
            break;
        }
        compare.update(&buf[..n]);
        bytes += n as u64;
    }
    let digest = hash.finalize();
    if bytes != pos || digest != compare.finalize() {
        return Err(invalid("HASH_MISMATCH"));
    }
    confirm(folder)?;
    tmp.persist_noclobber(target).map_err(|e| e.error)?;
    Ok(Receipt {
        name,
        bytes,
        sha256: format!("{digest:x}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use block_io::{sha256, MemSource};
    #[test]
    fn verified_export_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let data = MemSource(vec![31; 1024 * 1024 + 3], 512);
        let receipt = write_verified(&data, "../NUL", dir.path(), |_| Ok(()), &|| false).unwrap();
        assert_eq!(receipt.sha256, sha256(&data).unwrap());
        let path = dir.path().join(&receipt.name);
        assert_eq!(std::fs::read(&path).unwrap(), data.0);
        assert!(write_verified(
            &MemSource(vec![1], 512),
            "../NUL",
            dir.path(),
            |_| Ok(()),
            &|| false
        )
        .is_err());
        assert_eq!(std::fs::read(path).unwrap(), data.0);
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
    #[test]
    fn substitution_aborts_before_publish() {
        let dir = tempfile::tempdir().unwrap();
        let calls = std::cell::Cell::new(0);
        let r = write_verified(
            &MemSource(vec![1; 100], 512),
            "file",
            dir.path(),
            |_| {
                calls.set(calls.get() + 1);
                if calls.get() == 3 {
                    Err(invalid("IDENTITY_CHANGED"))
                } else {
                    Ok(())
                }
            },
            &|| false,
        );
        assert!(r.is_err());
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}
