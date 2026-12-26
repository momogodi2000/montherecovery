// SPDX-License-Identifier: GPL-3.0-or-later
//! IMG-01–03. Immutable checkpoint segments, then verified RAW assembly.
use crate::destination::RecoverySource;
use block_io::{files::*, BlockError, BlockSource};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    path::Path,
};

const CHUNK: usize = 8 << 20;
const MAX_FAILURES: usize = 64;
#[derive(Debug, Serialize, Deserialize)]
struct Segment {
    version: u8,
    source: String,
    offset: u64,
    len: usize,
    digest: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub source: String,
    pub bytes: u64,
    pub sector: u32,
    pub complete: bool,
    pub sha256: String,
    pub unreadable: Vec<Extent>,
    pub fill: &'static str,
    pub resumed: u64,
    pub retry_limit: u8,
    pub warning: Option<&'static str>,
}
fn identity(src: &dyn BlockSource, hardware: &str) -> Result<String> {
    let mut h = Sha256::new();
    h.update(hardware.as_bytes());
    h.update(src.len().to_le_bytes());
    h.update(src.sector_size().to_le_bytes());
    let n = src.len().min(4096);
    let mut buf = vec![0; n as usize];
    for offset in [0, (src.len() - n) / 2, src.len() - n] {
        match src.read_at(offset, &mut buf) {
            Ok(()) => {
                h.update([1]);
                h.update(&buf)
            }
            Err(BlockError::Io(_)) => h.update([0]),
            Err(e) => return Err(e),
        }
    }
    Ok(format!("{:x}", h.finalize()))
}
fn publish(folder: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(folder.join(name))
        .map_err(|e| e.error)?;
    Ok(())
}
fn read_segment(dir: &Path, offset: u64, buf: &mut [u8], hash: &str) -> Result<()> {
    let path = dir.join(format!("{offset:016x}.part"));
    if !path.symlink_metadata()?.is_file() || path.metadata()?.len() != buf.len() as u64 {
        return Err(invalid("invalid checkpoint"));
    }
    File::open(path)?.read_exact(buf)?;
    if format!("{:x}", Sha256::digest(&*buf)) != hash {
        return Err(invalid("HASH_MISMATCH"));
    }
    Ok(())
}
fn load(dir: &Path, offset: u64, size: usize, source: &str) -> Result<Segment> {
    let path = dir.join(format!("{offset:016x}.json"));
    if !path.symlink_metadata()?.is_file() || path.metadata()?.len() > 2048 {
        return Err(invalid("invalid checkpoint"));
    }
    let segment: Segment = serde_json::from_reader(File::open(path)?.take(2048))
        .map_err(|_| invalid("invalid checkpoint"))?;
    if segment.version != 1
        || segment.source != source
        || segment.offset != offset
        || segment.len != size
    {
        return Err(invalid("IDENTITY_CHANGED"));
    }
    Ok(segment)
}
fn capture(
    src: &dyn BlockSource,
    hardware: &str,
    dir: &Path,
    mut progress: impl FnMut(u64) -> Result<()>,
) -> Result<Report> {
    if src.is_empty() {
        return Err(invalid("empty image"));
    }
    let sector = block_io::geometry(src.sector_size())? as usize;
    let source = identity(src, hardware)?;
    let mut buf = vec![0; CHUNK];
    let mut offset = 0;
    let mut resumed = 0;
    let mut failures = 0;
    while offset < src.len() {
        let len = (src.len() - offset).min(CHUNK as u64) as usize;
        let bytes = &mut buf[..len];
        let name = format!("{offset:016x}.json");
        if dir.join(&name).try_exists()? {
            let record = load(dir, offset, len, &source)?;
            if let Some(digest) = record.digest {
                read_segment(dir, offset, bytes, &digest)?;
                resumed += len as u64
            } else {
                failures += 1
            }
        } else {
            let digest = match src.read_at(offset, bytes) {
                Ok(()) => {
                    let part = format!("{offset:016x}.part");
                    let hash = format!("{:x}", Sha256::digest(&*bytes));
                    if dir.join(&part).try_exists()? {
                        read_segment(dir, offset, bytes, &hash)?
                    } else {
                        publish(dir, &part, bytes)?
                    }
                    Some(hash)
                }
                Err(BlockError::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::Other | std::io::ErrorKind::InvalidData
                    ) || matches!(e.raw_os_error(), Some(5 | 23 | 1117)) =>
                {
                    failures += 1;
                    None
                }
                Err(e) => return Err(e),
            };
            let meta = Segment {
                source: source.clone(),
                version: 1,
                offset,
                len,
                digest,
            };
            publish(
                dir,
                &name,
                &serde_json::to_vec(&meta).map_err(|_| invalid("checkpoint"))?,
            )?;
        }
        if failures > MAX_FAILURES {
            return Err(invalid("STOP_DEVICE_ERRORS"));
        }
        offset += len as u64;
        progress(offset)?;
    }
    if identity(src, hardware)? != source {
        return Err(invalid("IDENTITY_CHANGED"));
    }
    let mut image = tempfile::Builder::new()
        .suffix(".partial")
        .tempfile_in(dir)?;
    let mut hash = Sha256::new();
    let mut unreadable_sectors = 0;
    let mut holes: Vec<Extent> = vec![];
    offset = 0;
    while offset < src.len() {
        let len = (src.len() - offset).min(CHUNK as u64) as usize;
        let bytes = &mut buf[..len];
        let record = load(dir, offset, len, &source)?;
        if let Some(digest) = record.digest {
            read_segment(dir, offset, bytes, &digest)?
        } else {
            for (i, part) in bytes.chunks_mut(sector).enumerate() {
                let at = offset + (i * sector) as u64;
                let mut ok = false;
                for _ in 0..2 {
                    match src.read_at(at, part) {
                        Ok(()) => {
                            ok = true;
                            break;
                        }
                        Err(BlockError::Io(_)) => continue,
                        Err(e) => return Err(e),
                    }
                }
                if !ok {
                    unreadable_sectors += 1;
                    if unreadable_sectors > 256 {
                        return Err(invalid("STOP_DEVICE_ERRORS"));
                    }
                    part.fill(0);
                    if let Some(last) = holes.last_mut().filter(|h| h.offset + h.bytes == at) {
                        last.bytes += part.len() as u64
                    } else {
                        holes.push(Extent {
                            offset: at,
                            bytes: part.len() as u64,
                        })
                    }
                }
            }
        }
        image.write_all(bytes)?;
        hash.update(bytes);
        offset += len as u64;
        progress(offset)?;
    }
    image.as_file().sync_all()?;
    image.rewind()?;
    let mut check = Sha256::new();
    loop {
        let n = image.read(&mut buf)?;
        if n == 0 {
            break;
        }
        check.update(&buf[..n])
    }
    let digest = hash.finalize();
    if digest != check.finalize() || image.as_file().metadata()?.len() != src.len() {
        return Err(invalid("HASH_MISMATCH"));
    }
    if identity(src, hardware)? != source {
        return Err(invalid("IDENTITY_CHANGED"));
    }
    let complete = holes.is_empty();
    let report = Report {
        source,
        bytes: src.len(),
        sector: src.sector_size(),
        complete,
        sha256: format!("{digest:x}"),
        unreadable: holes,
        fill: "zero",
        resumed,
        retry_limit: 2,
        warning: (!complete)
            .then_some("Incomplete image. Stop if mechanical failure is suspected."),
    };
    let name = if complete {
        "image.raw"
    } else {
        "incomplete.raw"
    };
    progress(src.len())?;
    image
        .persist_noclobber(dir.join(name))
        .map_err(|e| e.error)?;
    publish(
        dir,
        "report.json",
        &serde_json::to_vec_pretty(&report).map_err(|_| invalid("report"))?,
    )?;
    Ok(report)
}

/// Folder is a dedicated image case, never a user-selected output filename.
pub fn create(source: &RecoverySource, folder: &Path, resume: bool) -> Result<Report> {
    create_with(source, folder, resume, &mut |_| Ok(()))
}

/// `progress` receives the position; returning an error stops and keeps the resumable map.
pub fn create_with(
    source: &RecoverySource,
    folder: &Path,
    resume: bool,
    progress: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<Report> {
    let len = source.reader().len();
    let required = if resume {
        len
    } else {
        len.checked_mul(2).ok_or(invalid("NO_SPACE"))?
    };
    let destination = source.reserve(folder, required)?;
    let dir = destination.folder();
    if !resume && dir.read_dir()?.next().is_some() {
        return Err(invalid("empty folder required"));
    }
    if resume && !dir.join("0000000000000000.json").is_file() {
        return Err(invalid("checkpoint missing"));
    }
    for name in ["image.raw", "incomplete.raw", "report.json"] {
        if dir.join(name).try_exists()? {
            return Err(invalid("output exists"));
        }
    }
    let mut checked = std::time::Instant::now();
    destination.confirm(dir)?;
    capture(source.reader(), &source.identity_key(), dir, |offset| {
        progress(offset)?;
        if checked.elapsed().as_secs() >= 30 || offset == len {
            destination.confirm(dir)?;
            checked = std::time::Instant::now();
        }
        Ok(())
    })
}
#[cfg(test)]
mod tests;
