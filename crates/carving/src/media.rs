// SPDX-License-Identifier: GPL-3.0-or-later
//! GIF block walk and ISO BMFF (MP4) box walk. Structure only, nothing is decoded.
use super::{Confidence, MAX_FILE};
use block_io::{BlockError, BlockSource};

/// Bounded forward reader. `None` means the file ends or exceeds the limit.
struct Cursor<'a> {
    src: &'a dyn BlockSource,
    start: u64,
    pos: u64,
}
impl Cursor<'_> {
    fn take<const N: usize>(&mut self) -> Result<Option<[u8; N]>, BlockError> {
        let mut buf = [0; N];
        if self.pos - self.start + N as u64 > MAX_FILE || self.src.check(self.pos, N).is_err() {
            return Ok(None);
        }
        self.src.read_at(self.pos, &mut buf)?;
        self.pos += N as u64;
        Ok(Some(buf))
    }
    fn skip(&mut self, n: u64) -> bool {
        let next = self.pos.saturating_add(n);
        if next > self.src.len() || next - self.start > MAX_FILE {
            return false;
        }
        self.pos = next;
        true
    }
    fn len(&self) -> u64 {
        self.pos - self.start
    }
    /// GIF data sub-blocks end with a zero length byte.
    fn sub_blocks(&mut self) -> Result<bool, BlockError> {
        loop {
            match self.take::<1>()? {
                Some([0]) => return Ok(true),
                Some([n]) if self.skip(n.into()) => (),
                _ => return Ok(false),
            }
        }
    }
}

fn color_table(flags: u8) -> u64 {
    if flags & 0x80 == 0 {
        0
    } else {
        3 * (2u64 << (flags & 7))
    }
}

pub(super) fn gif(src: &dyn BlockSource, start: u64) -> Result<(u64, Confidence), BlockError> {
    let mut c = Cursor {
        src,
        start,
        pos: start,
    };
    let Some(head) = c.take::<13>()? else {
        return Ok((c.len(), Confidence::Partial));
    };
    if !c.skip(color_table(head[10])) || head[6..10].starts_with(&[0, 0]) {
        return Ok((c.len(), Confidence::Partial));
    }
    let mut frames = 0u32;
    loop {
        let ok = match c.take::<1>()? {
            Some([0x3B]) if frames > 0 => return Ok((c.len(), Confidence::Validated)),
            Some([0x21]) => c.skip(1) && c.sub_blocks()?,
            Some([0x2C]) => match c.take::<9>()? {
                Some(image) => {
                    frames += 1;
                    // Local color table, then the LZW minimum code size.
                    c.skip(color_table(image[8]) + 1) && c.sub_blocks()?
                }
                None => false,
            },
            _ => false,
        };
        if !ok {
            return Ok((c.len(), Confidence::Partial));
        }
    }
}

/// `start` is the box holding the `ftyp` tag. Returns `None` for an implausible header.
pub(super) fn mp4(
    src: &dyn BlockSource,
    start: u64,
) -> Result<Option<(u64, Confidence)>, BlockError> {
    let mut c = Cursor {
        src,
        start,
        pos: start,
    };
    let (mut movie, mut data, mut boxes) = (false, false, 0u32);
    let mut broken = false;
    while boxes < 4096 {
        let before = c.pos;
        let Some(h) = c.take::<8>()? else { break };
        let kind: &[u8] = &h[4..];
        let known = matches!(
            kind,
            b"ftyp" | b"moov" | b"mdat" | b"free" | b"skip" | b"wide" | b"udta" | b"meta"
        ) || matches!(
            kind,
            b"uuid" | b"pdin" | b"moof" | b"mfra" | b"sidx" | b"styp" | b"prft" | b"emsg"
        );
        // A second `ftyp` belongs to the next file.
        if !known || (boxes > 0 && kind == b"ftyp") {
            c.pos = before;
            break;
        }
        let mut size = u64::from(u32::from_be_bytes([h[0], h[1], h[2], h[3]]));
        let mut header = 8;
        if size == 1 {
            let Some(large) = c.take::<8>()? else {
                broken = true;
                break;
            };
            size = u64::from_be_bytes(large);
            header = 16;
        }
        if boxes == 0 && !(16..=512).contains(&size) {
            return Ok(None);
        }
        if size < header || !c.skip(size - header) {
            broken = true;
            break;
        }
        movie |= kind == b"moov";
        data |= matches!(kind, b"mdat" | b"moof");
        boxes += 1;
    }
    let confidence = if movie && data && !broken {
        Confidence::Validated
    } else {
        Confidence::Partial
    };
    Ok((boxes > 0).then_some((c.len(), confidence)))
}
