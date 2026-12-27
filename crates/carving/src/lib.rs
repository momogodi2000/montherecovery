// SPDX-License-Identifier: GPL-3.0-or-later
//! Recherche de fichiers par signature, avec validation structurelle.
use block_io::{crc32, BlockError, BlockSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    Validated,
    Partial,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub offset: u64,
    pub len: u64,
    pub ext: &'static str,
    pub confidence: Confidence,
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPG: &[u8] = b"\xFF\xD8\xFF";
const MAX_FILE: u64 = 64 * 1024 * 1024;
const SQLITE: &[u8] = b"SQLite format 3\0";

fn be32(b: &[u8]) -> u64 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64
}

/// Suit les chunks PNG et vérifie chaque CRC jusqu'à IEND.
fn png(src: &dyn BlockSource, start: u64) -> Result<(u64, Confidence), BlockError> {
    let mut pos = start + 8;
    let mut pixels = false;
    loop {
        let mut h = [0u8; 8];
        if src.check(pos, 8).is_err() {
            return Ok((pos - start, Confidence::Partial));
        }
        src.read_at(pos, &mut h)?;
        let n = be32(&h);
        if n > MAX_FILE
            || pos - start + 12 + n > MAX_FILE
            || src.check(pos, n as usize + 12).is_err()
        {
            return Ok((pos - start, Confidence::Partial));
        }
        let mut body = vec![0u8; n as usize + 8]; // type + données + CRC
        src.read_at(pos + 4, &mut body)?;
        let (data, crc) = body.split_at(n as usize + 4);
        if crc32(data) as u64 != be32(crc) {
            return Ok((pos - start, Confidence::Partial));
        }
        match &data[..4] {
            b"IHDR"
                if pos == start + 8 && n == 13 && be32(&data[4..]) > 0 && be32(&data[8..]) > 0 => {}
            _ if pos == start + 8 => return Ok((8, Confidence::Partial)),
            b"IHDR" => return Ok((pos - start, Confidence::Partial)),
            b"IDAT" => pixels |= n > 0,
            b"IEND" if !pixels || n != 0 => return Ok((pos - start, Confidence::Partial)),
            _ => (),
        }
        pos += 12 + n;
        if &data[..4] == b"IEND" {
            return Ok((pos - start, Confidence::Validated));
        }
    }
}

/// Suit les segments JPEG, puis cherche le marqueur de fin EOI.
fn jpeg(src: &dyn BlockSource, start: u64) -> Result<(u64, Confidence), BlockError> {
    let end = src.len().min(start.saturating_add(MAX_FILE));
    let mut pos = start + 2;
    let mut in_scan = false;
    let mut b = [0u8; 4];
    let mut chunk = [0; 16384];
    while end.saturating_sub(pos) >= 2 {
        src.read_at(pos, &mut b[..2])?;
        if b[0] != 0xFF {
            if !in_scan {
                return Ok((pos - start, Confidence::Partial));
            }
            let n = (end - pos).min(chunk.len() as u64) as usize;
            src.read_at(pos, &mut chunk[..n])?;
            pos += memchr::memchr(0xff, &chunk[..n]).unwrap_or(n) as u64;
            continue;
        }
        match b[1] {
            0xD9 => {
                let c = if in_scan {
                    Confidence::Validated
                } else {
                    Confidence::Partial
                };
                return Ok((pos + 2 - start, c));
            }
            0x00 | 0xD0..=0xD7 if in_scan => pos += 2,
            0xFF => pos += 1,
            m => {
                if end - pos < 4 {
                    break;
                }
                src.read_at(pos, &mut b)?;
                let n = u16::from_be_bytes([b[2], b[3]]) as u64;
                if n < 2 {
                    break;
                }
                in_scan = m == 0xDA;
                pos = pos.saturating_add(2 + n);
            }
        }
    }
    Ok((pos.min(end) - start, Confidence::Partial))
}

mod archive;
mod containers;
pub mod custom;
mod document;
mod media;
mod more;

/// Process each signature start in precisely one window, including boundary hits.
/// The consumer may persist candidates in batches instead of keeping the whole scan.
pub fn scan(
    src: &dyn BlockSource,
    window: usize,
    emit: impl FnMut(Candidate) -> Result<(), BlockError>,
) -> Result<(), BlockError> {
    scan_from(src, window, 0, emit, |_| Ok(()))
}

pub fn scan_from(
    src: &dyn BlockSource,
    window: usize,
    start: u64,
    emit: impl FnMut(Candidate) -> Result<(), BlockError>,
    checkpoint: impl FnMut(u64) -> Result<(), BlockError>,
) -> Result<(), BlockError> {
    scan_selected(src, window, start, &[], emit, checkpoint)
}

/// The families a scan can be limited to. An empty selection means all of them.
pub const TYPES: [&str; 17] = [
    "png", "jpg", "pdf", "zip", "gif", "mp4", "riff", "sqlite", "7z", "rar", "gzip", "tiff", "mp3",
    "mkv", "elf", "exe", "custom",
];

/// (signature, family). Order matters: the index selects the validator.
const SIGNATURES: [(&[u8], &str); 19] = [
    (PNG, "png"),
    (JPG, "jpg"),
    (b"%PDF-", "pdf"),
    (b"PK\x05\x06", "zip"),
    (b"GIF87a", "gif"),
    (b"GIF89a", "gif"),
    (b"ftyp", "mp4"),
    (b"RIFF", "riff"),
    (SQLITE, "sqlite"),
    (b"7z\xbc\xaf\x27\x1c", "7z"),
    (b"Rar!\x1a\x07\x01\x00", "rar"),
    (b"Rar!\x1a\x07\x00", "rar"),
    (b"\x1f\x8b\x08", "gzip"),
    (b"II*\x00", "tiff"),
    (b"MM\x00*", "tiff"),
    (b"ID3", "mp3"),
    (b"\x1a\x45\xdf\xa3", "mkv"),
    (b"\x7fELF", "elf"),
    (b"MZ", "exe"),
];

/// Like [`scan_from`], but signatures of unselected families are not even searched.
pub fn scan_selected(
    src: &dyn BlockSource,
    window: usize,
    start: u64,
    types: &[String],
    emit: impl FnMut(Candidate) -> Result<(), BlockError>,
    checkpoint: impl FnMut(u64) -> Result<(), BlockError>,
) -> Result<(), BlockError> {
    scan_within(src, window, start, types, None, emit, checkpoint)
}

/// Like [`scan_selected`], keeping only signatures that start inside `ranges`
/// (sorted, disjoint). Windows holding none are not even read.
pub fn scan_within(
    src: &dyn BlockSource,
    window: usize,
    start: u64,
    types: &[String],
    ranges: Option<&[(u64, u64)]>,
    mut emit: impl FnMut(Candidate) -> Result<(), BlockError>,
    mut checkpoint: impl FnMut(u64) -> Result<(), BlockError>,
) -> Result<(), BlockError> {
    if start > src.len() {
        return Err(BlockError::Invalid("checkpoint bounds"));
    }
    // One byte less than the longest signature, so none is split between windows.
    let overlap = SQLITE.len().max(custom::MAX_HEADER) - 1;
    if window <= overlap || window > 16 * 1024 * 1024 {
        return Err(BlockError::Invalid("scan window"));
    }
    let custom: &[custom::Signature] = custom::installed();
    let all = SIGNATURES
        .iter()
        .copied()
        .chain(custom.iter().map(|c| (c.header.as_slice(), "custom")));
    let patterns: Vec<_> = all
        .clone()
        .map(|(needle, _)| memchr::memmem::Finder::new(needle))
        .collect();
    let wanted: Vec<bool> = all
        .map(|(_, f)| types.is_empty() || types.iter().any(|t| t == f))
        .collect();
    let mut pos = start;
    let mut buf = vec![0; window];
    let mut markers = document::Markers::default();
    while pos < src.len() {
        let n = (src.len() - pos).min(window as u64) as usize;
        let skip = ranges.is_some_and(|r| {
            let at = r.partition_point(|&(_, end)| end <= pos);
            r.get(at).is_none_or(|&(begin, _)| begin >= pos + n as u64)
        });
        if !skip {
            src.read_at(pos, &mut buf[..n])?;
        }
        let step = if pos + n as u64 == src.len() {
            n
        } else {
            n - overlap
        };
        // Merge one match per signature. SIMD search handles sparse windows and
        // advancing by a single byte retains overlapping JPEG markers.
        let data = if skip { &[][..] } else { &buf[..n] };
        let mut hits: Vec<Option<usize>> = patterns
            .iter()
            .zip(&wanted)
            .map(|(p, wanted)| wanted.then(|| p.find(data)).flatten())
            .collect();
        while let Some((kind, at)) = hits
            .iter()
            .enumerate()
            .filter_map(|(kind, hit)| hit.map(|at| (kind, at)))
            .min_by_key(|&(kind, at)| at + patterns[kind].needle().len())
        {
            let next = at + 1;
            hits[kind] = patterns[kind].find(&data[next..]).map(|delta| next + delta);
            if at >= step {
                continue;
            }
            let offset = pos + at as u64;
            if ranges.is_some_and(|r| {
                let at = r.partition_point(|&(_, end)| end <= offset);
                r.get(at).is_none_or(|&(begin, _)| begin > offset)
            }) {
                continue;
            }
            let (ext, (len, confidence)) = match kind {
                0 => ("png", png(src, offset)?),
                1 => ("jpg", jpeg(src, offset)?),
                2 => ("pdf", document::pdf(src, offset, &mut markers)?),
                4 | 5 => ("gif", media::gif(src, offset)?),
                6 => {
                    // The tag sits four bytes after the start of its box.
                    let Some(start) = offset.checked_sub(4) else {
                        continue;
                    };
                    if let Some((len, confidence)) = media::mp4(src, start)? {
                        let mut brand = [0; 4];
                        src.read_at(start + 8, &mut brand)?;
                        emit(Candidate {
                            offset: start,
                            len,
                            ext: if &brand == b"qt  " { "mov" } else { "mp4" },
                            confidence,
                        })?
                    }
                    continue;
                }
                7 => {
                    if let Some((ext, len, confidence)) = containers::riff(src, offset)? {
                        emit(Candidate {
                            offset,
                            len,
                            ext,
                            confidence,
                        })?
                    }
                    continue;
                }
                8..=11 => {
                    let (ext, found) = match kind {
                        8 => ("sqlite", containers::sqlite(src, offset)?),
                        9 => ("7z", containers::seven_zip(src, offset)?),
                        10 => ("rar", containers::rar5(src, offset)?),
                        _ => ("rar", containers::rar4(src, offset)?),
                    };
                    if let Some((len, confidence)) = found {
                        emit(Candidate {
                            offset,
                            len,
                            ext,
                            confidence,
                        })?
                    }
                    continue;
                }
                3 => {
                    if let Some(entry) = archive::end_record(src, offset)? {
                        emit(entry)?
                    }
                    continue;
                }
                12..=18 => {
                    let found = match kind {
                        12 => more::gzip(src, offset)?,
                        13 | 14 => more::tiff(src, offset)?,
                        15 => more::mp3(src, offset)?,
                        16 => more::mkv(src, offset)?,
                        17 => more::elf(src, offset)?,
                        _ => more::pe(src, offset)?,
                    };
                    if let Some((ext, len, confidence)) = found {
                        emit(Candidate {
                            offset,
                            len,
                            ext,
                            confidence,
                        })?
                    }
                    continue;
                }
                _ => {
                    let signature = &custom[kind - SIGNATURES.len()];
                    let (len, confidence) = signature.measure(src, offset)?;
                    emit(Candidate {
                        offset,
                        len,
                        ext: signature.ext,
                        confidence,
                    })?;
                    continue;
                }
            };
            emit(Candidate {
                offset,
                len,
                ext,
                confidence,
            })?;
        }
        pos += step as u64;
        checkpoint(pos)?;
    }
    Ok(())
}

pub fn carve(src: &dyn BlockSource, window: usize) -> Result<Vec<Candidate>, BlockError> {
    let mut out = Vec::new();
    scan(src, window, |entry| {
        if out.len() >= 1_000_000 {
            return Err(BlockError::Invalid("use streaming scan"));
        }
        out.push(entry);
        Ok(())
    })?;
    out.sort_unstable_by_key(|e| e.offset);
    Ok(out)
}
