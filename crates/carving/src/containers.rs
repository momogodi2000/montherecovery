// SPDX-License-Identifier: GPL-3.0-or-later
//! RIFF, SQLite, 7z, RAR 4 and RAR 5. Only declared structure and checksums are read.
use super::{Confidence, MAX_FILE};
use block_io::{crc32, le32, BlockError, BlockSource};

type Found = Option<(u64, Confidence)>;

fn read<const N: usize>(src: &dyn BlockSource, at: u64) -> Result<Option<[u8; N]>, BlockError> {
    let mut out = [0; N];
    if src.check(at, N).is_err() {
        return Ok(None);
    }
    src.read_at(at, &mut out)?;
    Ok(Some(out))
}

/// A declared length, cut at the end of the medium and at the size limit.
fn sized(src: &dyn BlockSource, start: u64, len: u64) -> (u64, Confidence) {
    let room = (src.len() - start).min(MAX_FILE);
    if len <= room {
        (len, Confidence::Validated)
    } else {
        (room, Confidence::Partial)
    }
}

/// WAVE, AVI or WebP: the chunk list must fill the declared size and hold the mandatory chunk.
pub(crate) fn riff(
    src: &dyn BlockSource,
    start: u64,
) -> Result<Option<(&'static str, u64, Confidence)>, BlockError> {
    let Some(head) = read::<12>(src, start)? else {
        return Ok(None);
    };
    let (ext, required): (_, &[u8]) = match &head[8..12] {
        b"WAVE" => ("wav", b"data"),
        b"AVI " => ("avi", b"LIST"),
        b"WEBP" => ("webp", b"VP8"),
        _ => return Ok(None),
    };
    let (len, mut confidence) = sized(src, start, 8 + u64::from(le32(&head, 4)));
    let mut pos = 12;
    let mut seen = false;
    for _ in 0..100_000 {
        if pos + 8 > len {
            break;
        }
        let Some(chunk) = read::<8>(src, start + pos)? else {
            break;
        };
        if !chunk[..4].iter().all(|b| (0x20..0x7f).contains(b)) {
            break;
        }
        seen |= chunk[..4].starts_with(required);
        let n = u64::from(le32(&chunk, 4));
        pos += 8 + n + (n & 1);
    }
    if !seen || pos < len {
        confidence = Confidence::Partial;
    }
    Ok(Some((ext, len, confidence)))
}

/// The header gives page size and page count; both must be current and consistent.
pub(crate) fn sqlite(src: &dyn BlockSource, start: u64) -> Result<Found, BlockError> {
    let Some(h) = read::<100>(src, start)? else {
        return Ok(None);
    };
    let be = |at: usize| u32::from_be_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    let page = match u16::from_be_bytes([h[16], h[17]]) {
        1 => 65536u64,
        n if n >= 512 && n.is_power_of_two() => n.into(),
        _ => return Ok(None),
    };
    // Fixed payload fractions, and a page count written by the last change.
    if h[21..24] != [64, 32, 32] || be(28) == 0 || be(24) != be(92) {
        return Ok(None);
    }
    Ok(Some(sized(src, start, page * u64::from(be(28)))))
}

/// The start header locates the end header; both carry a CRC.
pub(crate) fn seven_zip(src: &dyn BlockSource, start: u64) -> Result<Found, BlockError> {
    let Some(h) = read::<32>(src, start)? else {
        return Ok(None);
    };
    if h[6] != 0 || crc32(&h[12..32]) != le32(&h, 8) {
        return Ok(None);
    }
    let le = |at: usize| u64::from(le32(&h, at)) | u64::from(le32(&h, at + 4)) << 32;
    let (offset, size) = (le(12), le(20));
    let Some(total) = offset.checked_add(size).and_then(|n| n.checked_add(32)) else {
        return Ok(None);
    };
    let (len, mut confidence) = sized(src, start, total);
    if confidence == Confidence::Validated {
        if size > 1 << 20 {
            confidence = Confidence::Partial;
        } else {
            let mut end = vec![0; size as usize];
            src.read_at(start + 32 + offset, &mut end)?;
            if crc32(&end) != le32(&h, 28) {
                confidence = Confidence::Partial;
            }
        }
    }
    Ok(Some((len, confidence)))
}

/// RAR variable-length integer: seven bits per byte, little end first.
fn vint(data: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..63).step_by(7) {
        let byte = *data.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

/// RAR 5: walk the headers, check each CRC, stop at the end-of-archive header.
pub(crate) fn rar5(src: &dyn BlockSource, start: u64) -> Result<Found, BlockError> {
    let mut pos = 8u64;
    let room = (src.len() - start).min(MAX_FILE);
    for count in 0..100_000 {
        let mut peek = [0; 7];
        let have = (room - pos.min(room)).min(7) as usize;
        src.read_at(start + pos, &mut peek[..have])?;
        let mut at = 4;
        let size = match vint(&peek[..have], &mut at) {
            Some(n) if n > 0 && n <= 1 << 20 => n,
            _ => return Ok((count > 0).then_some((pos.min(room), Confidence::Partial))),
        };
        let block = at as u64 + size;
        if pos + block > room {
            return Ok((count > 0).then_some((room, Confidence::Partial)));
        }
        let mut data = vec![0; block as usize];
        src.read_at(start + pos, &mut data)?;
        if crc32(&data[4..]) != le32(&data, 0) {
            return Ok((count > 0).then_some((pos, Confidence::Partial)));
        }
        let mut i = at;
        let (Some(kind), Some(flags)) = (vint(&data, &mut i), vint(&data, &mut i)) else {
            return Ok(Some((pos, Confidence::Partial)));
        };
        if flags & 1 != 0 && vint(&data, &mut i).is_none() {
            return Ok(Some((pos, Confidence::Partial)));
        }
        let body = if flags & 2 != 0 {
            match vint(&data, &mut i) {
                Some(n) => n,
                None => return Ok(Some((pos, Confidence::Partial))),
            }
        } else {
            0
        };
        pos = pos.saturating_add(block).saturating_add(body);
        if kind == 5 {
            return Ok(Some((pos.min(room), Confidence::Validated)));
        }
        if pos >= room {
            break;
        }
    }
    Ok(Some((pos.min(room), Confidence::Partial)))
}

/// RAR 4: each block header carries the low half of its CRC-32; a terminator ends it.
pub(crate) fn rar4(src: &dyn BlockSource, start: u64) -> Result<Found, BlockError> {
    let mut pos = 7u64;
    let room = (src.len() - start).min(MAX_FILE);
    for count in 0..100_000 {
        let partial = |end: u64| Ok((count > 0).then_some((end.min(room), Confidence::Partial)));
        if pos + 7 > room {
            return partial(room);
        }
        let Some(head) = read::<7>(src, start + pos)? else {
            return partial(room);
        };
        let (kind, flags) = (head[2], u16::from_le_bytes([head[3], head[4]]));
        let size = u64::from(u16::from_le_bytes([head[5], head[6]]));
        if !(0x72..=0x7b).contains(&kind) || size < 7 || pos + size > room {
            return partial(pos);
        }
        let mut data = vec![0; size as usize];
        src.read_at(start + pos, &mut data)?;
        if crc32(&data[2..]) as u16 != u16::from_le_bytes([head[0], head[1]]) {
            return partial(pos);
        }
        let mut body = 0;
        if flags & 0x8000 != 0 {
            if size < 11 {
                return partial(pos);
            }
            body = u64::from(le32(&data, 7));
            // Large files keep the high half of the packed size further on.
            if kind == 0x74 && flags & 0x100 != 0 {
                if size < 36 {
                    return partial(pos);
                }
                body |= u64::from(le32(&data, 32)) << 32;
            }
        }
        pos = pos.saturating_add(size).saturating_add(body);
        if kind == 0x7b {
            return Ok(Some((pos.min(room), Confidence::Validated)));
        }
    }
    Ok(Some((pos.min(room), Confidence::Partial)))
}
