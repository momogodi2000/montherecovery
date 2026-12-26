//! Strict single-disk ZIP validation. No entry is extracted or executed.
use super::{Candidate, Confidence, MAX_FILE};
use block_io::{le16, le32, BlockError, BlockSource};
use std::collections::HashSet;
use std::io::Read;

fn filename(raw: &[u8]) -> Option<String> {
    let name = std::str::from_utf8(raw).ok()?;
    if name.len() > 1024 || name.contains(['\\', ':']) || name.chars().any(char::is_control) {
        return None;
    }
    let path = name.strip_suffix('/').unwrap_or(name);
    if path.split('/').count() > 32 {
        return None;
    }
    for part in path.split('/') {
        let stem = part.split('.').next()?.trim_end().to_ascii_uppercase();
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || matches!(stem.as_str(), "CON" | "NUL" | "AUX" | "PRN")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit())
        {
            return None;
        }
    }
    Some(path.to_lowercase())
}

/// Office Open XML packages are ZIP files recognised by their mandatory parts.
fn kind(names: &HashSet<String>) -> &'static str {
    let office = names.contains("[content_types].xml");
    if office && names.contains("word/document.xml") {
        "docx"
    } else if office && names.contains("xl/workbook.xml") {
        "xlsx"
    } else {
        "zip"
    }
}

/// Bytes used by the data descriptor that follows a streamed entry.
fn descriptor(data: &[u8], at: usize, expected: &[u8]) -> Option<usize> {
    if data.get(at..at + 4) == Some(b"PK\x07\x08") && data.get(at + 4..at + 16) == Some(expected) {
        Some(16)
    } else {
        (data.get(at..at + 12) == Some(expected)).then_some(12)
    }
}

fn valid(data: &[u8], directory: usize, count: usize) -> Option<&'static str> {
    let mut pos = directory;
    let mut previous = 0;
    let mut total = 0usize;
    let mut names = HashSet::new();
    for _ in 0..count {
        let Some(h) = data.get(pos..pos + 46) else {
            return None;
        };
        if &h[..4] != b"PK\x01\x02" || le16(h, 34) != 0 || le32(h, 38) >> 28 == 0xa {
            return None;
        }
        let flags = le16(h, 8);
        let method = le16(h, 10);
        let compressed = le32(h, 20) as usize;
        let size = le32(h, 24) as usize;
        total += size;
        if flags & !0x80e != 0
            || !matches!(method, 0 | 8)
            || total > 128 * 1024 * 1024
            || size > compressed.saturating_mul(200)
        {
            return None;
        }
        let n = le16(h, 28) as usize;
        let Some(name) = data.get(pos + 46..pos + 46 + n) else {
            return None;
        };
        let Some(key) = filename(name) else {
            return None;
        };
        if !names.insert(key) {
            return None;
        }
        let local = le32(h, 42) as usize;
        if local != previous {
            return None;
        }
        let Some(l) = data.get(local..local + 30) else {
            return None;
        };
        if &l[..4] != b"PK\x03\x04"
            || l[6..10] != h[8..12]
            || (flags & 8 == 0 && l[14..26] != h[16..28])
            || le16(l, 26) as usize != n
            || data.get(local + 30..local + 30 + n) != Some(name)
        {
            return None;
        }
        let begin = local + 30 + n + le16(l, 28) as usize;
        previous = begin + compressed;
        if previous > directory {
            return None;
        }
        let body = &data[begin..previous];
        let expected = le32(h, 16);
        if method == 0 {
            if compressed != size || crc32fast::hash(body) != expected {
                return None;
            }
        } else {
            let mut decoder = flate2::read::DeflateDecoder::new(body);
            let mut hash = crc32fast::Hasher::new();
            let mut buf = [0u8; 16384];
            let mut expanded = 0;
            loop {
                let Ok(m) = decoder.read(&mut buf) else {
                    return None;
                };
                if m == 0 {
                    break;
                }
                expanded += m;
                if expanded > size {
                    return None;
                }
                hash.update(&buf[..m]);
            }
            if expanded != size
                || decoder.total_in() != compressed as u64
                || hash.finalize() != expected
            {
                return None;
            }
        }
        if flags & 8 != 0 {
            previous += descriptor(data, previous, &h[16..28])?;
            if previous > directory {
                return None;
            }
        }
        pos += 46 + n + le16(h, 30) as usize + le16(h, 32) as usize;
    }
    (previous == directory && pos == data.len()).then(|| kind(&names))
}

// Starting at EOCD avoids interpreting every local header as another archive.
pub(super) fn end_record(src: &dyn BlockSource, at: u64) -> Result<Option<Candidate>, BlockError> {
    let mut h = [0; 22];
    if src.check(at, h.len()).is_err() {
        return Ok(None);
    }
    src.read_at(at, &mut h)?;
    let count = le16(&h, 10) as usize;
    let directory = le32(&h, 16) as usize;
    let prefix = directory + le32(&h, 12) as usize;
    let len = prefix + 22 + le16(&h, 20) as usize;
    if count == 0
        || count > 4096
        || le32(&h, 4) != 0
        || le16(&h, 8) as usize != count
        || len as u64 > MAX_FILE
        || prefix as u64 > at
        || directory < 30
        || prefix - directory < 46 * count
    {
        return Ok(None);
    }
    let offset = at - prefix as u64;
    if src.check(offset, len).is_err() {
        return Ok(None);
    }
    let mut magic = [0; 4];
    src.read_at(offset, &mut magic)?;
    if &magic != b"PK\x03\x04" {
        return Ok(None);
    }
    let mut data = vec![0; prefix];
    src.read_at(offset, &mut data)?;
    let Some(ext) = valid(&data, directory, count) else {
        return Ok(None);
    };
    Ok(Some(Candidate {
        offset,
        len: len as u64,
        ext,
        confidence: Confidence::Validated,
    }))
}
