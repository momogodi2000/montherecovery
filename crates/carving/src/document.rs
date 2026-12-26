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
pub(super) fn pdf(src: &dyn BlockSource, start: u64) -> Result<(u64, Confidence), BlockError> {
    let limit = (src.len() - start).min(MAX_FILE) as usize;
    let mut data = Vec::new();
    while data.len() < limit {
        let old = data.len();
        data.resize((old + 65536).min(limit), 0);
        src.read_at(start + old as u64, &mut data[old..])?;
        if !matches!(data.get(5..8), Some([b'1' | b'2', b'.', b'0'..=b'9'])) {
            return Ok((5, Confidence::Partial));
        }
        let from = old.saturating_sub(4);
        if let Some(pos) = find(&data[from..], b"%%EOF") {
            let end = from + pos;
            let mut size = end + 5;
            if size + 2 > data.len() && data.len() < limit {
                let old = data.len();
                data.resize((old + 2).min(limit), 0);
                src.read_at(start + old as u64, &mut data[old..])?;
            }
            if data.get(size) == Some(&b'\r') {
                size += 1
            }
            if data.get(size) == Some(&b'\n') {
                size += 1
            }
            let status = if check(&data[..end]).is_some() {
                Confidence::Validated
            } else {
                Confidence::Partial
            };
            return Ok((size as u64, status));
        }
    }
    Ok((limit as u64, Confidence::Partial))
}
