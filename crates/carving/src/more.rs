// SPDX-License-Identifier: GPL-3.0-or-later
//! GZIP, TIFF, MP3, Matroska, ELF and PE. Structure is followed, nothing is executed.
//! `None` means the bytes are not such a file.
use super::{Confidence, MAX_FILE};
use block_io::{BlockError, BlockSource};
use std::io::{BufRead, Read};

type Found = Result<Option<(&'static str, u64, Confidence)>, BlockError>;

/// Bytes at `at` from the file start, `None` past the medium or the size limit.
fn bytes(
    src: &dyn BlockSource,
    start: u64,
    at: u64,
    len: usize,
) -> Result<Option<Vec<u8>>, BlockError> {
    let end = at.saturating_add(len as u64);
    if end > MAX_FILE || src.check(start.saturating_add(at), len).is_err() {
        return Ok(None);
    }
    let mut out = vec![0; len];
    src.read_at(start + at, &mut out)?;
    Ok(Some(out))
}

/// Little or big endian integer of `b`.
fn number(b: &[u8], little: bool) -> u64 {
    let fold = |n: u64, x: &u8| n << 8 | u64::from(*x);
    if little {
        b.iter().rev().fold(0, fold)
    } else {
        b.iter().fold(0, fold)
    }
}

/// A file ending at `len`, cut at the end of the medium.
fn ending(src: &dyn BlockSource, start: u64, ext: &'static str, len: u64) -> Found {
    let room = (src.len() - start).min(MAX_FILE);
    let confidence = if len <= room {
        Confidence::Validated
    } else {
        Confidence::Partial
    };
    Ok(Some((ext, len.min(room), confidence)))
}

/// Feeds the decompressor and counts what it really consumed.
struct Feed<'a> {
    src: &'a dyn BlockSource,
    at: u64,
    end: u64,
    buf: Vec<u8>,
    used: usize,
    failed: Option<BlockError>,
}
impl Read for Feed<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let data = self.fill_buf()?;
        let n = data.len().min(out.len());
        out[..n].copy_from_slice(&data[..n]);
        self.consume(n);
        Ok(n)
    }
}
impl BufRead for Feed<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.used == self.buf.len() {
            let n = (self.end - self.at).min(4096) as usize;
            self.buf.resize(n, 0);
            self.used = 0;
            if n > 0 {
                if let Err(e) = self.src.read_at(self.at, &mut self.buf) {
                    self.failed = Some(e);
                    return Err(std::io::Error::other("source"));
                }
                self.at += n as u64;
            }
        }
        Ok(&self.buf[self.used..])
    }
    fn consume(&mut self, n: usize) {
        self.used += n;
    }
}

/// Decompresses the first member; its CRC is the validation.
pub(crate) fn gzip(src: &dyn BlockSource, start: u64) -> Found {
    const MAX_OUTPUT: u64 = 256 << 20;
    // Reserved flag bits are zero in every real file.
    if !matches!(bytes(src, start, 3, 1)?, Some(f) if f[0] & 0xe0 == 0) {
        return Ok(None);
    }
    let mut feed = Feed {
        src,
        at: start,
        end: start + (src.len() - start).min(MAX_FILE),
        buf: Vec::new(),
        used: 0,
        failed: None,
    };
    let done = std::io::copy(
        &mut flate2::bufread::GzDecoder::new(&mut feed).take(MAX_OUTPUT + 1),
        &mut std::io::sink(),
    );
    if let Some(error) = feed.failed.take() {
        return Err(error);
    }
    let len = feed.at - start - (feed.buf.len() - feed.used) as u64;
    Ok(match done {
        Ok(n) if n <= MAX_OUTPUT => Some(("gz", len, Confidence::Validated)),
        _ => None,
    })
}

/// Follows the directory chain; the file ends after its furthest value or strip.
pub(crate) fn tiff(src: &dyn BlockSource, start: u64) -> Found {
    let Some(head) = bytes(src, start, 0, 8)? else {
        return Ok(None);
    };
    let le = head[0] == b'I';
    let mut next = number(&head[4..8], le);
    let mut end = 8;
    let (mut width, mut height) = (false, false);
    for _ in 0..64 {
        if next < 8 {
            break;
        }
        let Some(count) = bytes(src, start, next, 2)? else {
            return Ok(None);
        };
        let count = number(&count, le);
        if count == 0 || count > 1000 {
            return Ok(None);
        }
        let Some(dir) = bytes(src, start, next + 2, count as usize * 12 + 4)? else {
            return Ok(None);
        };
        end = end.max(next + 2 + count * 12 + 4);
        let (mut offsets, mut sizes) = (Vec::new(), Vec::new());
        for e in dir[..count as usize * 12].as_chunks::<12>().0 {
            let tag = number(&e[..2], le);
            let kind = number(&e[2..4], le);
            let n = number(&e[4..8], le);
            let unit = match kind {
                1 | 2 | 6 | 7 => 1,
                3 | 8 => 2,
                4 | 9 | 11 | 13 => 4,
                5 | 10 | 12 => 8,
                _ => return Ok(None),
            };
            let Some(size) = n.checked_mul(unit) else {
                return Ok(None);
            };
            let at = number(&e[8..12], le);
            if size > 4 {
                end = end.max(at.saturating_add(size));
            }
            width |= tag == 256;
            height |= tag == 257;
            // Strip or tile positions (273, 324) and their sizes (279, 325).
            if matches!(tag, 273 | 279 | 324 | 325) && matches!(kind, 3 | 4) && n <= 65536 {
                let raw = if size <= 4 {
                    e[8..8 + size as usize].to_vec()
                } else {
                    match bytes(src, start, at, size as usize)? {
                        Some(raw) => raw,
                        None => return Ok(None),
                    }
                };
                let values = raw.chunks_exact(unit as usize).map(|v| number(v, le));
                if matches!(tag, 273 | 324) {
                    offsets.extend(values)
                } else {
                    sizes.extend(values)
                }
            }
        }
        for (at, size) in offsets.iter().zip(&sizes) {
            end = end.max(at.saturating_add(*size));
        }
        next = number(&dir[count as usize * 12..], le);
    }
    if !width || !height {
        return Ok(None);
    }
    ending(src, start, "tif", end)
}

/// Length in bytes of an MPEG audio layer III frame, from its header.
fn frame(h: &[u8]) -> Option<u64> {
    if h[0] != 0xff || h[1] & 0xe0 != 0xe0 || h[1] & 0x06 != 0x02 {
        return None;
    }
    let version = (h[1] >> 3) & 3;
    let rates: [u64; 3] = match version {
        3 => [44100, 48000, 32000],
        2 => [22050, 24000, 16000],
        0 => [11025, 12000, 8000],
        _ => return None,
    };
    let kbps: [u64; 15] = if version == 3 {
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
        ]
    } else {
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]
    };
    let bitrate = *kbps.get(usize::from(h[2] >> 4))? * 1000;
    let rate = *rates.get(usize::from((h[2] >> 2) & 3))?;
    if bitrate == 0 {
        return None;
    }
    let factor = if version == 3 { 144 } else { 72 };
    Some(factor * bitrate / rate + u64::from((h[2] >> 1) & 1))
}

/// An ID3v2 tag followed by consecutive frames. Files without a tag are not searched.
pub(crate) fn mp3(src: &dyn BlockSource, start: u64) -> Found {
    let Some(h) = bytes(src, start, 0, 10)? else {
        return Ok(None);
    };
    if !(2..=4).contains(&h[3]) || h[6..10].iter().any(|b| b & 0x80 != 0) {
        return Ok(None);
    }
    let size = h[6..10].iter().fold(0, |n, b| n << 7 | u64::from(*b));
    let mut pos = 10 + size + if h[5] & 0x10 != 0 { 10 } else { 0 };
    let mut frames = 0u32;
    while frames < 1_000_000 {
        let Some(head) = bytes(src, start, pos, 4)? else {
            break;
        };
        let Some(length) = frame(&head) else { break };
        pos += length;
        frames += 1;
    }
    if frames < 4 {
        return Ok(None);
    }
    if bytes(src, start, pos, 3)?.is_some_and(|t| t == b"TAG") {
        pos += 128;
    }
    ending(src, start, "mp3", pos)
}

/// EBML variable-size integer: the value and its length. `None` value means unknown size.
fn vint(src: &dyn BlockSource, start: u64, at: u64) -> Result<Option<(u64, u64)>, BlockError> {
    let Some(first) = bytes(src, start, at, 1)? else {
        return Ok(None);
    };
    let len = u64::from(first[0].leading_zeros()) + 1;
    if len > 8 {
        return Ok(None);
    }
    let Some(all) = bytes(src, start, at, len as usize)? else {
        return Ok(None);
    };
    let mask = (1u64 << (7 * len)) - 1;
    let value = number(&all, false) & mask;
    Ok((value != mask).then_some((value, len)))
}

/// The EBML header, then a segment whose declared size gives the end.
pub(crate) fn mkv(src: &dyn BlockSource, start: u64) -> Found {
    let Some((header, n)) = vint(src, start, 4)? else {
        return Ok(None);
    };
    if header > 4096 {
        return Ok(None);
    }
    let Some(body) = bytes(src, start, 4 + n, header as usize)? else {
        return Ok(None);
    };
    let ext = if body.windows(8).any(|w| w == b"matroska") {
        "mkv"
    } else if body.windows(4).any(|w| w == b"webm") {
        "webm"
    } else {
        return Ok(None);
    };
    let at = 4 + n + header;
    if bytes(src, start, at, 4)?.is_none_or(|id| id != [0x18, 0x53, 0x80, 0x67]) {
        return Ok(None);
    }
    let Some((size, m)) = vint(src, start, at + 4)? else {
        return Ok(None);
    };
    ending(
        src,
        start,
        ext,
        at.saturating_add(4 + m).saturating_add(size),
    )
}

/// The file ends after its furthest section, segment or header table.
pub(crate) fn elf(src: &dyn BlockSource, start: u64) -> Found {
    let Some(h) = bytes(src, start, 0, 64)? else {
        return Ok(None);
    };
    let (wide, le) = match (h[4], h[5], h[6]) {
        (class @ (1 | 2), order @ (1 | 2), 1) => (class == 2, order == 1),
        _ => return Ok(None),
    };
    let at = |o: usize, n: usize| number(&h[o..o + n], le);
    let (phoff, shoff) = if wide {
        (at(32, 8), at(40, 8))
    } else {
        (at(28, 4), at(32, 4))
    };
    let base = if wide { 54 } else { 42 };
    let (phsize, phnum) = (at(base, 2), at(base + 2, 2));
    let (shsize, shnum) = (at(base + 4, 2), at(base + 6, 2));
    let minimum = if wide { (56, 64) } else { (32, 40) };
    if (phnum > 0 && phsize < minimum.0) || (shnum > 0 && shsize < minimum.1) {
        return Ok(None);
    }
    let mut end: u64 = if wide { 64 } else { 52 };
    for (table, size, count, sections) in
        [(phoff, phsize, phnum, false), (shoff, shsize, shnum, true)]
    {
        if count == 0 {
            continue;
        }
        if count > 4096 || size > 256 {
            return Ok(None);
        }
        end = end.max(table.saturating_add(size * count));
        let Some(rows) = bytes(src, start, table, (size * count) as usize)? else {
            return ending(src, start, "elf", end);
        };
        for row in rows.chunks_exact(size as usize) {
            let field = |o: usize| number(&row[o..o + if wide { 8 } else { 4 }], le);
            let (offset, length) = match (sections, wide) {
                // A NOBITS section takes no room in the file.
                (true, _) if number(&row[4..8], le) == 8 => continue,
                (true, true) => (field(24), field(32)),
                (true, false) => (field(16), field(20)),
                (false, true) => (field(8), field(32)),
                (false, false) => (field(4), field(16)),
            };
            end = end.max(offset.saturating_add(length));
        }
    }
    ending(src, start, "elf", end)
}

/// Windows programs and libraries: the sections say where the file ends.
pub(crate) fn pe(src: &dyn BlockSource, start: u64) -> Found {
    let Some(h) = bytes(src, start, 0, 64)? else {
        return Ok(None);
    };
    let pe = number(&h[60..64], true);
    if !(64..4096).contains(&pe) {
        return Ok(None);
    }
    let Some(coff) = bytes(src, start, pe, 24)? else {
        return Ok(None);
    };
    let (count, optional) = (number(&coff[6..8], true), number(&coff[20..22], true));
    if coff[..4] != *b"PE\0\0" || count == 0 || count > 96 {
        return Ok(None);
    }
    let table = pe + 24 + optional;
    let Some(rows) = bytes(src, start, table, count as usize * 40)? else {
        return Ok(None);
    };
    let mut end = table + count * 40;
    for row in rows.as_chunks::<40>().0 {
        let size = number(&row[16..20], true);
        if size > 0 {
            end = end.max(number(&row[20..24], true) + size);
        }
    }
    // A signature or data appended after the last section is not counted.
    let ext = if number(&coff[22..24], true) & 0x2000 != 0 {
        "dll"
    } else {
        "exe"
    };
    ending(src, start, ext, end)
}
