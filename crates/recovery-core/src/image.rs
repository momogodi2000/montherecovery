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
/// The second pass reads by this much first, then sector by sector around an error.
const BLOCK: usize = 64 << 10;
const MAX_BAD_SECTORS: u64 = 256;
/// A chunk that takes this long points at a weak area.
const SLOW: std::time::Duration = std::time::Duration::from_secs(3);
#[derive(Debug, Serialize, Deserialize)]
struct Segment {
    version: u8,
    source: String,
    offset: u64,
    len: usize,
    digest: Option<String>,
    #[serde(default)]
    slow: bool,
}
/// Result of the sector pass over a failed chunk, kept so bad sectors are not read again.
#[derive(Debug, Serialize, Deserialize)]
struct Fine {
    source: String,
    offset: u64,
    digest: String,
    holes: Vec<Extent>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ZoneState {
    Good,
    Slow,
    Unreadable,
}
#[derive(Debug, Serialize)]
pub struct Zone {
    pub offset: u64,
    pub bytes: u64,
    pub state: ZoneState,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub source: String,
    pub bytes: u64,
    pub sector: u32,
    pub complete: bool,
    pub sha256: String,
    pub unreadable: Vec<Extent>,
    /// The whole source in order: read normally, read slowly, or not readable.
    pub map: Vec<Zone>,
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
fn zone(map: &mut Vec<Zone>, offset: u64, bytes: u64, state: ZoneState) {
    if bytes == 0 {
        return;
    }
    match map.last_mut() {
        Some(last) if last.state == state && last.offset + last.bytes == offset => {
            last.bytes += bytes
        }
        _ => map.push(Zone {
            offset,
            bytes,
            state,
        }),
    }
}
fn attempt(src: &dyn BlockSource, at: u64, buf: &mut [u8], tries: u8) -> Result<bool> {
    for _ in 0..tries {
        match src.read_at(at, buf) {
            Ok(()) => return Ok(true),
            Err(BlockError::Io(_)) => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}
/// Second pass over a chunk that failed: what cannot be read is zeroed and listed.
fn salvage(
    src: &dyn BlockSource,
    offset: u64,
    bytes: &mut [u8],
    sector: usize,
    bad: &mut u64,
) -> Result<Vec<Extent>> {
    let mut holes: Vec<Extent> = vec![];
    for (b, block) in bytes.chunks_mut(BLOCK).enumerate() {
        let base = offset + (b * BLOCK) as u64;
        if attempt(src, base, block, 1)? {
            continue;
        }
        for (i, part) in block.chunks_mut(sector).enumerate() {
            let at = base + (i * sector) as u64;
            if attempt(src, at, part, 2)? {
                continue;
            }
            *bad += 1;
            if *bad > MAX_BAD_SECTORS {
                return Err(invalid("STOP_DEVICE_ERRORS"));
            }
            part.fill(0);
            match holes.last_mut().filter(|h| h.offset + h.bytes == at) {
                Some(last) => last.bytes += part.len() as u64,
                None => holes.push(Extent {
                    offset: at,
                    bytes: part.len() as u64,
                }),
            }
        }
    }
    Ok(holes)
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
            let started = std::time::Instant::now();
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
                    ) || matches!(e.raw_os_error(), Some(5 | 23 | 27 | 483 | 1117)) =>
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
                slow: started.elapsed() >= SLOW,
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
    let mut bad = 0;
    let mut holes: Vec<Extent> = vec![];
    let mut map: Vec<Zone> = vec![];
    offset = 0;
    while offset < src.len() {
        let len = (src.len() - offset).min(CHUNK as u64) as usize;
        let bytes = &mut buf[..len];
        let record = load(dir, offset, len, &source)?;
        let found = if let Some(digest) = &record.digest {
            read_segment(dir, offset, bytes, digest)?;
            vec![]
        } else {
            let name = format!("{offset:016x}.fine");
            let path = dir.join(&name);
            if path.try_exists()? {
                if !path.symlink_metadata()?.is_file() || path.metadata()?.len() > 32 << 10 {
                    return Err(invalid("invalid checkpoint"));
                }
                let fine: Fine = serde_json::from_reader(File::open(path)?.take(32 << 10))
                    .map_err(|_| invalid("invalid checkpoint"))?;
                let end = offset + len as u64;
                if fine.source != source
                    || fine.offset != offset
                    || fine.holes.iter().any(|h| {
                        h.offset < offset || h.offset.checked_add(h.bytes).is_none_or(|e| e > end)
                    })
                {
                    return Err(invalid("invalid checkpoint"));
                }
                read_segment(dir, offset, bytes, &fine.digest)?;
                bad += fine.holes.iter().map(|h| h.bytes).sum::<u64>() / sector as u64;
                fine.holes
            } else {
                let found = salvage(src, offset, bytes, sector, &mut bad)?;
                let digest = format!("{:x}", Sha256::digest(&*bytes));
                let part = format!("{offset:016x}.part");
                if dir.join(&part).try_exists()? {
                    read_segment(dir, offset, bytes, &digest)?
                } else {
                    publish(dir, &part, bytes)?
                }
                let fine = Fine {
                    source: source.clone(),
                    offset,
                    digest,
                    holes: found,
                };
                publish(
                    dir,
                    &name,
                    &serde_json::to_vec(&fine).map_err(|_| invalid("checkpoint"))?,
                )?;
                fine.holes
            }
        };
        // What was read of this chunk is good, or slow when the chunk was.
        let read = if record.slow {
            ZoneState::Slow
        } else {
            ZoneState::Good
        };
        let mut at = offset;
        for hole in found {
            zone(&mut map, at, hole.offset.saturating_sub(at), read);
            zone(&mut map, hole.offset, hole.bytes, ZoneState::Unreadable);
            at = hole.offset + hole.bytes;
            holes.push(hole);
        }
        zone(&mut map, at, (offset + len as u64).saturating_sub(at), read);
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
        map,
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
