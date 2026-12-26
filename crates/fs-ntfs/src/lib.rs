// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only NTFS MFT and unnamed DATA streams. D3 p.14.
use block_io::{files::*, le16, le32, le64, BlockSource};
use std::collections::HashSet;

struct Layout {
    cluster: u64,
    record: usize,
    bytes: u64,
    mft: u64,
}
impl Layout {
    fn open(src: &dyn BlockSource) -> Result<Self> {
        let mut b = [0; 512];
        src.read_at(0, &mut b)?;
        let ss = block_io::geometry(u32::from(le16(&b, 11)))?;
        if &b[3..11] != b"NTFS    " || b[510..] != [0x55, 0xaa] || !b[13].is_power_of_two() {
            return Err(invalid("NTFS boot record"));
        }
        let cluster = ss * u64::from(b[13]);
        let bytes = le64(&b, 40)
            .checked_mul(ss)
            .ok_or(invalid("NTFS size overflow"))?;
        let mft = le64(&b, 48)
            .checked_mul(cluster)
            .ok_or(invalid("MFT overflow"))?;
        let size = b[64] as i8;
        let record = if size < 0 {
            1u64.checked_shl(size.unsigned_abs().into())
                .ok_or(invalid("MFT record exponent"))?
        } else {
            cluster * size as u64
        };
        if !record.is_power_of_two()
            || !(512..=65536).contains(&record)
            || bytes > src.len()
            || mft == 0
            || mft.checked_add(record).is_none_or(|end| end > bytes)
        {
            return Err(invalid("NTFS geometry"));
        }
        Ok(Self {
            cluster,
            record: record as usize,
            bytes,
            mft,
        })
    }

    fn runs(&self, a: &[u8]) -> Result<(u64, Vec<Extent>)> {
        if a.len() < 64 || le64(a, 16) != 0 || le64(a, 48) != le64(a, 56) || le16(a, 12) != 0 {
            return Err(invalid("unsupported NTFS stream"));
        }
        let size = le64(a, 48);
        let mut p = usize::from(le16(a, 32));
        if p < 64 || size > self.bytes {
            return Err(invalid("NTFS stream size"));
        }
        let mut lcn = 0i64;
        let mut mapped = 0u64;
        let mut out = vec![];
        loop {
            let tag = *a.get(p).ok_or(invalid("unterminated run list"))?;
            if tag == 0 {
                break;
            }
            p += 1;
            let (n, d) = ((tag & 15) as usize, (tag >> 4) as usize);
            if n == 0 || n > 8 || d == 0 || d > 8 || p + n + d > a.len() {
                return Err(invalid("invalid or sparse run"));
            }
            let mut length = [0; 8];
            length[..n].copy_from_slice(&a[p..p + n]);
            p += n;
            let mut delta = [if a[p + d - 1] & 128 != 0 { 255 } else { 0 }; 8];
            delta[..d].copy_from_slice(&a[p..p + d]);
            p += d;
            lcn = lcn
                .checked_add(i64::from_le_bytes(delta))
                .ok_or(invalid("LCN overflow"))?;
            let offset = u64::try_from(lcn)
                .ok()
                .and_then(|v| v.checked_mul(self.cluster))
                .ok_or(invalid("negative or invalid LCN"))?;
            let span = u64::from_le_bytes(length)
                .checked_mul(self.cluster)
                .ok_or(invalid("run overflow"))?;
            if span == 0 || offset.checked_add(span).is_none_or(|end| end > self.bytes) {
                return Err(invalid("run outside disk"));
            }
            if mapped < size {
                out.push(Extent {
                    offset,
                    bytes: span.min(size - mapped),
                })
            }
            mapped = mapped
                .checked_add(span)
                .ok_or(invalid("NTFS allocation overflow"))?;
        }
        if mapped < size
            || mapped != le64(a, 40)
            || mapped / self.cluster != le64(a, 24).checked_add(1).ok_or(invalid("VCN overflow"))?
        {
            return Err(invalid("incomplete NTFS mapping"));
        }
        Ok((size, out))
    }
}

struct Record {
    bytes: Vec<u8>,
    usa: usize,
    start: usize,
    end: usize,
}
impl Record {
    fn parse(mut bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() < 512 || &bytes[..4] != b"FILE" {
            return Err(invalid("MFT signature"));
        }
        let usa = usize::from(le16(&bytes, 4));
        let count = usize::from(le16(&bytes, 6));
        let start = usize::from(le16(&bytes, 20));
        let end = le32(&bytes, 24) as usize;
        if count != bytes.len() / 512 + 1
            || usa < 42
            || usa + 2 * count > start
            || usa + 2 * count > 510
            || start + 4 > end
            || end > bytes.len()
        {
            return Err(invalid("MFT header bounds"));
        }
        let seq = le16(&bytes, usa);
        for i in 1..count {
            let pos = i * 512 - 2;
            if le16(&bytes, pos) != seq {
                return Err(invalid("MFT fixup mismatch"));
            }
            bytes.copy_within(usa + 2 * i..usa + 2 * i + 2, pos);
        }
        Ok(Self {
            bytes,
            usa,
            start,
            end,
        })
    }
    fn attrs(&self) -> Result<Vec<&[u8]>> {
        let mut pos = self.start;
        let mut out = vec![];
        while pos + 4 <= self.end {
            let kind = le32(&self.bytes, pos);
            if kind == u32::MAX {
                return Ok(out);
            }
            if pos + 16 > self.end {
                return Err(invalid("short attribute"));
            }
            let len = le32(&self.bytes, pos + 4) as usize;
            if len < 24 || !len.is_multiple_of(8) || len > self.end - pos {
                return Err(invalid("attribute length"));
            }
            let a = &self.bytes[pos..pos + len];
            if a[8] > 1 || a[8] == 1 && len < 64 {
                return Err(invalid("attribute form"));
            }
            out.push(a);
            pos += len;
        }
        Err(invalid("MFT attribute terminator"))
    }
    fn filename(&self) -> Result<Option<(String, u64)>> {
        let mut name = None;
        for a in self.attrs()? {
            if le32(a, 0) != 0x30 {
                continue;
            }
            let f = resident(a)?;
            if f.len() < 66 || f[64] == 0 || 66 + 2 * usize::from(f[64]) > f.len() {
                return Err(invalid("NTFS name length"));
            }
            if f[65] == 2 && name.is_some() {
                continue;
            }
            let chars: Vec<_> = f[66..66 + 2 * usize::from(f[64])]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|w| u16::from_le_bytes(*w))
                .collect();
            let text = String::from_utf16(&chars).map_err(|_| invalid("NTFS name encoding"))?;
            if text.contains(['\0', '/', '\\']) || matches!(text.as_str(), "." | "..") {
                return Err(invalid("NTFS path component"));
            }
            name = Some((text, le64(f, 0)));
            if f[65] != 2 {
                break;
            }
        }
        Ok(name)
    }
}
fn resident(a: &[u8]) -> Result<&[u8]> {
    let start = usize::from(le16(a, 20));
    if a[8] != 0 || start < 24 {
        return Err(invalid("resident offset"));
    }
    a.get(start..start + le32(a, 16) as usize)
        .ok_or(invalid("resident bounds"))
}

fn entry(size: u64, extents: Vec<Extent>) -> Entry {
    Entry {
        size,
        extents,
        path: String::new(),
        modified: None,
        deleted: false,
        status: "unverifiable",
        reason: "NTFS data mapped, content unchecked",
    }
}

struct Table<'a> {
    layout: Layout,
    src: &'a dyn BlockSource,
    map: Entry,
}
impl<'a> Table<'a> {
    fn open(src: &'a dyn BlockSource) -> Result<Self> {
        let layout = Layout::open(src)?;
        let mut header = vec![0; layout.record];
        src.read_at(layout.mft, &mut header)?;
        let root = Record::parse(header)?;
        let attrs = root.attrs()?;
        if attrs.iter().any(|a| le32(a, 0) == 0x20) {
            return Err(invalid("segmented MFT unsupported"));
        }
        let a = attrs
            .into_iter()
            .find(|a| le32(a, 0) == 0x80 && a[8] == 1 && a[9] == 0)
            .ok_or(invalid("MFT DATA missing"))?;
        let (size, ranges) = layout.runs(a)?;
        if !size.is_multiple_of(layout.record as u64)
            || ranges.first().is_none_or(|r| r.offset != layout.mft)
        {
            return Err(invalid("MFT origin"));
        }
        Ok(Self {
            layout,
            src,
            map: entry(size, ranges),
        })
    }
    fn get(&self, id: u64) -> Result<Option<Record>> {
        let pos = id
            .checked_mul(self.layout.record as u64)
            .ok_or(invalid("record number overflow"))?;
        let mut bytes = vec![0; self.layout.record];
        self.map.view(self.src)?.read_at(pos, &mut bytes)?;
        if bytes.iter().all(|b| *b == 0) {
            return Ok(None);
        }
        Record::parse(bytes).map(Some)
    }
    fn path(&self, mut name: String, mut parent: u64) -> Result<String> {
        let mut seen = HashSet::new();
        loop {
            let num = parent & 0xffff_ffff_ffff;
            if num == 5 {
                return Ok(name);
            }
            if !seen.insert(num) || seen.len() > 128 || name.len() > 4096 {
                return Err(invalid("NTFS directory cycle or depth"));
            }
            let dir = self.get(num)?.ok_or(invalid("parent absent"))?;
            if le16(&dir.bytes, 22) & 3 != 3 || u64::from(le16(&dir.bytes, 16)) != parent >> 48 {
                return Err(invalid("stale parent"));
            }
            let (component, ancestor) = dir.filename()?.ok_or(invalid("unnamed directory"))?;
            name = format!("{component}/{name}");
            parent = ancestor;
        }
    }
    // The two bytes at the end of each 512-byte sector are stored in the update
    // sequence array on disk. Map those bytes separately for resident content.
    fn inline(&self, id: u64, r: &Record, a: &[u8]) -> Result<Entry> {
        let data = resident(a)?;
        let mut pos = data.as_ptr() as usize - r.bytes.as_ptr() as usize;
        let end = pos + data.len();
        let mut ranges = vec![];
        while pos < end {
            let sector = pos / 512;
            let fix = sector * 512 + 510;
            let (physical, n) = if pos < fix {
                (pos, fix - pos)
            } else {
                (r.usa + 2 * (sector + 1) + (pos - fix), fix + 2 - pos)
            };
            let len = n.min(end - pos);
            let mut logical = id * self.layout.record as u64 + physical as u64;
            let mut left = len as u64;
            for e in &self.map.extents {
                if logical >= e.bytes {
                    logical -= e.bytes;
                    continue;
                }
                let bytes = left.min(e.bytes - logical);
                ranges.push(Extent {
                    offset: e.offset + logical,
                    bytes,
                });
                left -= bytes;
                logical = 0;
                if left == 0 {
                    break;
                }
            }
            if left != 0 {
                return Err(invalid("inline MFT mapping"));
            }
            pos += len;
        }
        Ok(entry(data.len() as u64, ranges))
    }
}

/// Byte ranges of the unallocated clusters, from the `$Bitmap` file.
pub fn free(src: &dyn BlockSource) -> Result<Vec<Extent>> {
    let table = Table::open(src)?;
    let record = table.get(6)?.ok_or(invalid("$Bitmap absent"))?;
    let attrs = record.attrs()?;
    let a = attrs
        .into_iter()
        .find(|a| le32(a, 0) == 0x80 && a[8] == 1 && a[9] == 0)
        .ok_or(invalid("$Bitmap data"))?;
    let (size, ranges) = table.layout.runs(a)?;
    let count = table.layout.bytes / table.layout.cluster;
    if size < count.div_ceil(8) || size > 64 << 20 {
        return Err(invalid("$Bitmap size"));
    }
    let mut bits = vec![0; size as usize];
    entry(size, ranges).view(src)?.read_at(0, &mut bits)?;
    free_runs(count, table.layout.cluster, 0, |n| {
        Ok(bits[(n / 8) as usize] & (1 << (n % 8)) == 0)
    })
}

pub fn list(src: &dyn BlockSource, emit: &mut dyn FnMut(Entry) -> Result<()>) -> Result<()> {
    let table = Table::open(src)?;
    for id in 16..table.map.size / table.layout.record as u64 {
        let Some(record) = table.get(id)? else {
            continue;
        };
        let flags = le16(&record.bytes, 22);
        if flags & 2 != 0 || le64(&record.bytes, 32) != 0 {
            continue;
        }
        let Some((name, parent)) = record.filename()? else {
            continue;
        };
        if name.starts_with('$') && id < 27 {
            continue;
        }
        let attrs = record.attrs()?;
        let Some(a) = attrs.iter().find(|a| le32(a, 0) == 0x80 && a[9] == 0) else {
            continue;
        };
        let mut file = if attrs.iter().any(|a| le32(a, 0) == 0x20) || le16(a, 12) != 0 {
            return Err(invalid(
                "segmented, compressed or encrypted NTFS stream unsupported",
            ));
        } else if a[8] == 0 {
            table.inline(id, &record, a)?
        } else {
            let (size, ranges) = table.layout.runs(a)?;
            entry(size, ranges)
        };
        file.deleted = flags & 1 == 0;
        if file.deleted {
            file.status = "suspect";
            file.reason = "deleted MFT record, cluster reuse possible";
        }
        file.path = match table.path(name.clone(), parent) {
            Ok(path) => path,
            Err(block_io::BlockError::Invalid(_)) if file.deleted => format!("_orphan_{id}/{name}"),
            Err(e) => return Err(e),
        };
        if let Some(a) = attrs.iter().find(|a| le32(a, 0) == 16) {
            let data = resident(a)?;
            if data.len() >= 16 {
                let ticks = le64(data, 8);
                if ticks > 0 {
                    file.modified = utc((ticks / 10_000_000) as i64 - 11_644_473_600)
                }
            }
        }
        emit(file)?
    }
    Ok(())
}
#[cfg(test)]
mod tests;
