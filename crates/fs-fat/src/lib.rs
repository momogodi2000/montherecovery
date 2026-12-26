// SPDX-License-Identifier: GPL-3.0-or-later
//! FAT32 read-only directory traversal. D3 p.14, REC-02/04.
use block_io::{files::*, le16, le32, BlockSource};
use std::collections::HashSet;

pub struct Layout<'a> {
    pub src: &'a dyn BlockSource,
    pub fat: u64,
    pub fat_bytes: u64,
    pub copies: u8,
    pub heap: u64,
    pub count: u32,
    pub cluster: u64,
    pub exfat: bool,
}
impl Layout<'_> {
    pub fn validate(&self, total: u64) -> Result<()> {
        if self.count == 0
            || self.count > 0xfffffff5
            || self.cluster == 0
            || self.cluster > 32 * 1024 * 1024
            || self.fat_bytes < (u64::from(self.count) + 2) * 4
            || self
                .fat_bytes
                .checked_mul(self.copies.into())
                .and_then(|n| n.checked_add(self.fat))
                .is_none_or(|end| end > self.heap)
            || self
                .heap
                .checked_add(self.cluster * u64::from(self.count))
                .is_none_or(|end| end > total)
            || total > self.src.len()
        {
            return Err(invalid("invalid allocation geometry"));
        }
        Ok(())
    }
    pub fn offset(&self, c: u32) -> Result<u64> {
        if c < 2 || c - 2 >= self.count {
            return Err(invalid("cluster out of bounds"));
        }
        Ok(self.heap + u64::from(c - 2) * self.cluster)
    }
    pub fn next(&self, c: u32) -> Result<u32> {
        self.offset(c)?;
        let mut b = [0; 4];
        let pos = self.fat + u64::from(c) * 4;
        self.src.read_at(pos, &mut b)?;
        let mask = if self.exfat { u32::MAX } else { 0x0fffffff };
        let value = le32(&b, 0) & mask;
        if self.copies == 2 {
            self.src.read_at(pos + self.fat_bytes, &mut b)?;
            if le32(&b, 0) & mask != value {
                return Err(invalid("FAT copies differ"));
            }
        }
        Ok(value)
    }
    fn eoc(&self, c: u32) -> bool {
        if self.exfat {
            c == u32::MAX
        } else {
            c >= 0x0ffffff8
        }
    }
    pub fn directory(&self, mut c: u32, contiguous_len: Option<u64>) -> Result<Vec<u8>> {
        let mut data = vec![];
        let mut seen = HashSet::new();
        loop {
            if !seen.insert(c) {
                return Err(invalid("directory cycle"));
            }
            let len = data.len();
            if len + self.cluster as usize > 16 * 1024 * 1024 {
                return Err(invalid("directory limit"));
            }
            data.resize(len + self.cluster as usize, 0);
            self.src.read_at(self.offset(c)?, &mut data[len..])?;
            if let Some(n) = contiguous_len {
                if data.len() as u64 >= n {
                    data.truncate(n as usize);
                    break;
                }
                c += 1;
            } else {
                c = self.next(c)?;
                if self.eoc(c) {
                    break;
                }
            }
        }
        Ok(data)
    }
    pub fn chain(
        &self,
        mut c: u32,
        mut size: u64,
        deleted: bool,
        no_fat: bool,
        allocated: impl Fn(u32) -> Result<bool>,
    ) -> Result<Vec<Extent>> {
        let mut out: Vec<Extent> = vec![];
        let mut seen = HashSet::new();
        let mut contiguous = no_fat;
        while size > 0 {
            if seen.len() >= 1_000_000 || !seen.insert(c) {
                return Err(invalid("chain limit or cycle"));
            }
            let offset = self.offset(c)?;
            let n = size.min(self.cluster);
            let next = if no_fat { 0 } else { self.next(c)? };
            if self.exfat {
                if allocated(c)? == deleted {
                    return Err(invalid("bitmap conflict"));
                }
            } else if deleted {
                if next != 0 {
                    return Err(invalid("deleted cluster reused"));
                }
                contiguous = true;
            } else if next == 0 {
                return Err(invalid("free cluster in live chain"));
            }
            if let Some(last) = out.last_mut().filter(|e| e.offset + e.bytes == offset) {
                last.bytes += n
            } else {
                out.push(Extent { offset, bytes: n })
            }
            size -= n;
            if size == 0 && !contiguous && !self.eoc(next) {
                return Err(invalid("chain length mismatch"));
            }
            c = if contiguous { c + 1 } else { next };
        }
        Ok(out)
    }
}
fn long_name(entries: &[[u8; 32]], short: &[u8]) -> Option<String> {
    if entries.is_empty() || entries.len() > 20 || entries[0][0] != (0x40 | entries.len() as u8) {
        return None;
    }
    let sum = short[..11]
        .iter()
        .fold(0u8, |a, b| a.rotate_right(1).wrapping_add(*b));
    let mut words = vec![];
    for (i, e) in entries.iter().rev().enumerate() {
        if (e[0] & 0x3f) as usize != i + 1 || e[13] != sum {
            return None;
        }
        for j in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30] {
            let w = le16(e, j);
            if w == 0 || w == 0xffff {
                break;
            }
            words.push(w)
        }
    }
    String::from_utf16(&words).ok()
}
/// The verified boot record and allocation geometry of a FAT32 volume.
fn open(src: &dyn BlockSource) -> Result<([u8; 512], Layout<'_>)> {
    let mut b = [0; 512];
    src.read_at(0, &mut b)?;
    let ss = block_io::geometry(le16(&b, 11).into())?;
    let fat = ss * u64::from(le16(&b, 14));
    let fat_bytes = ss * u64::from(le32(&b, 36));
    let copies = b[16];
    let heap = fat + fat_bytes * u64::from(copies);
    let total = ss * u64::from(le32(&b, 32));
    let cluster = ss * u64::from(b[13]);
    if b[510..] != [0x55, 0xaa]
        || fat == 0
        || !matches!(copies, 1 | 2)
        || le16(&b, 17) != 0
        || le16(&b, 22) != 0
        || le16(&b, 40) & 0x80 != 0
        || !b[13].is_power_of_two()
        || total <= heap
    {
        return Err(invalid("FAT32 boot record"));
    }
    let count = u32::try_from((total - heap) / cluster).map_err(|_| invalid("cluster count"))?;
    if !(65525..=0x0fffffee).contains(&count) {
        return Err(invalid("FAT32 cluster count"));
    }
    let fs = Layout {
        src,
        fat,
        fat_bytes,
        copies,
        heap,
        count,
        cluster,
        exfat: false,
    };
    fs.validate(total)?;
    Ok((b, fs))
}
/// Byte ranges of the unallocated clusters.
pub fn free(src: &dyn BlockSource) -> Result<Vec<Extent>> {
    let (_, fs) = open(src)?;
    let mut table = vec![0; 1 << 20];
    let mut loaded = u64::MAX;
    free_runs(fs.count.into(), fs.cluster, fs.heap, |n| {
        let at = (n + 2) * 4;
        let page = at >> 20;
        if page != loaded {
            let start = page << 20;
            let len = (fs.fat_bytes - start).min(1 << 20) as usize;
            fs.src.read_at(fs.fat + start, &mut table[..len])?;
            loaded = page;
        }
        Ok(le32(&table, (at & 0xf_ffff) as usize) & 0x0fff_ffff == 0)
    })
}
pub fn list(src: &dyn BlockSource, emit: &mut dyn FnMut(Entry) -> Result<()>) -> Result<()> {
    let (b, fs) = open(src)?;
    let mut pending = vec![(le32(&b, 44), String::new())];
    let mut visited = HashSet::new();
    while let Some((root, path)) = pending.pop() {
        if !visited.insert(root) || visited.len() > 100_000 {
            return Err(invalid("directory loop or limit"));
        }
        let dir = fs.directory(root, None)?;
        let mut lfn: Vec<[u8; 32]> = vec![];
        for e in dir.as_chunks::<32>().0 {
            if e[0] == 0 {
                break;
            }
            if e[11] == 15 {
                if lfn.len() == 20 {
                    lfn.clear()
                }
                let mut part = [0; 32];
                part.copy_from_slice(e);
                lfn.push(part);
                continue;
            }
            let deleted = e[0] == 0xe5;
            let long = long_name(&lfn, e);
            lfn.clear();
            if e[11] & 8 != 0 || e[0] == b'.' {
                continue;
            }
            let name = long.unwrap_or_else(|| {
                let mut base = e[..8].to_vec();
                if deleted {
                    base[0] = b'_'
                }
                let stem = String::from_utf8_lossy(&base);
                let ext = String::from_utf8_lossy(&e[8..11]);
                if ext.trim_end().is_empty() {
                    stem.trim_end().into()
                } else {
                    format!("{}.{}", stem.trim_end(), ext.trim_end())
                }
            });
            if name.is_empty()
                || name.contains(['/', '\\', '\0'])
                || matches!(name.as_str(), "." | "..")
            {
                return Err(invalid("directory name"));
            }
            let full = format!("{path}{name}");
            let c = (u32::from(le16(e, 20) & 0xfff) << 16) | u32::from(le16(e, 26));
            if e[11] & 16 != 0 {
                if !deleted {
                    if full.len() > 4096 || pending.len() >= 4096 {
                        return Err(invalid("directory depth or breadth"));
                    }
                    pending.push((c, full + "/"))
                }
                continue;
            }
            let size = u64::from(le32(e, 28));
            let chain = fs.chain(c, size, deleted, false, |_| Ok(false));
            let (extents, status, reason) = match chain {
                Ok(x) if deleted => (x, "suspect", "contiguous free clusters inferred"),
                Ok(x) => (x, "unverifiable", "FAT chain consistent, content unchecked"),
                Err(block_io::BlockError::Invalid(s)) => (vec![], "suspect", s),
                Err(err) => return Err(err),
            };
            emit(Entry {
                path: full,
                size,
                deleted,
                modified: dos_time(le16(e, 24), le16(e, 22)),
                extents,
                status,
                reason,
            })?
        }
    }
    Ok(())
}
