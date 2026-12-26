// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded PDF carving. Validate classic cross-reference offsets without rendering.
use super::{Confidence, MAX_FILE};
use block_io::{BlockError, BlockSource};
use memchr::memmem::{find, rfind};

fn check(data: &[u8]) -> Option<()> {
    let footer = rfind(data, b"startxref")?;
    let offset = std::str::from_utf8(&data[footer + 9..])
        .ok()?
        .trim()
        .parse::<usize>()
        .ok()?;
    let xref = data.get(offset..footer)?.strip_prefix(b"xref")?;
    let trailer = find(xref, b"trailer")?;
    let mut tokens = std::str::from_utf8(&xref[..trailer])
        .ok()?
        .split_ascii_whitespace();
    let mut objects = 0;
    while let Some(id) = tokens.next() {
        let first = id.parse::<u32>().ok()?;
        let count = tokens.next()?.parse::<u32>().ok()?;
        if count > 1_000_000 {
            return None;
        }
        for j in 0..count {
            let pos = tokens.next()?.parse::<usize>().ok()?;
            let generation = tokens.next()?.parse::<u16>().ok()?;
            match tokens.next()? {
                "f" => continue,
                "n" => {
                    let expected = format!("{} {} obj", first.checked_add(j)?, generation);
                    if !data.get(pos..offset)?.starts_with(expected.as_bytes()) {
                        return None;
                    }
                    objects += 1;
                }
                _ => return None,
            }
        }
    }
    let trailer = &xref[trailer..];
    (objects > 0 && find(trailer, b"/Root").is_some() && find(trailer, b"/Size").is_some())
        .then_some(())
}
/// What earlier headers already learnt: no `%%EOF` starts in `from..to`, and one starts at
/// `to` when `found`. Without it, each stray header would rescan up to `MAX_FILE` bytes.
#[derive(Default)]
pub(super) struct Markers {
    from: u64,
    to: u64,
    found: bool,
}

impl Markers {
    fn end_after(
        &mut self,
        src: &dyn BlockSource,
        start: u64,
        stop: u64,
    ) -> Result<Option<u64>, BlockError> {
        if start < self.from || start > self.to {
            *self = Markers {
                from: start,
                to: start,
                found: false,
            };
        }
        let mut buffer = vec![0; 65536];
        while !self.found && self.to + 5 <= stop {
            let n = (stop - self.to).min(buffer.len() as u64) as usize;
            src.read_at(self.to, &mut buffer[..n])?;
            match find(&buffer[..n], b"%%EOF") {
                Some(pos) => {
                    self.to += pos as u64;
                    self.found = true;
                }
                // Keep four bytes so that a marker across two reads is seen.
                None => self.to += n as u64 - 4,
            }
        }
        Ok((self.found && self.to + 5 <= stop).then_some(self.to))
    }
}

/// Cheap test of the trailer before loading the whole document.
fn plausible(src: &dyn BlockSource, start: u64, end: u64) -> Result<bool, BlockError> {
    let from = end.saturating_sub(1024).max(start);
    let mut tail = vec![0; (end - from) as usize];
    src.read_at(from, &mut tail)?;
    let Some(xref) = rfind(&tail, b"startxref").and_then(|at| {
        std::str::from_utf8(&tail[at + 9..])
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    }) else {
        return Ok(false);
    };
    if xref.checked_add(4).is_none_or(|x| x > end - start) {
        return Ok(false);
    }
    let mut word = [0; 4];
    src.read_at(start + xref, &mut word)?;
    Ok(&word == b"xref")
}

pub(super) fn pdf(
    src: &dyn BlockSource,
    start: u64,
    markers: &mut Markers,
) -> Result<(u64, Confidence), BlockError> {
    let limit = (src.len() - start).min(MAX_FILE);
    let mut head = [0; 8];
    let n = limit.min(8) as usize;
    src.read_at(start, &mut head[..n])?;
    if !matches!(head.get(5..8), Some([b'1' | b'2', b'.', b'0'..=b'9'])) {
        return Ok((5, Confidence::Partial));
    }
    let Some(end) = markers.end_after(src, start, start + limit)? else {
        return Ok((limit, Confidence::Partial));
    };
    let mut size = end + 5 - start;
    let mut newline = [0; 2];
    let n = (limit - size).min(2) as usize;
    src.read_at(start + size, &mut newline[..n])?;
    let mut rest = &newline[..n];
    for byte in *b"\r\n" {
        if rest.first() == Some(&byte) {
            size += 1;
            rest = &rest[1..];
        }
    }
    let mut status = Confidence::Partial;
    if plausible(src, start, end)? {
        let mut data = vec![0; (end - start) as usize];
        src.read_at(start, &mut data)?;
        if check(&data).is_some() {
            status = Confidence::Validated;
        }
    }
    Ok((size, status))
}
