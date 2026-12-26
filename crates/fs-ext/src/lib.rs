// SPDX-License-Identifier: GPL-3.0-or-later
//! EXT4 read-only traversal. D3 p.14, STO-10. No journal replay or driver.
use block_io::{files::*, le16, le32, BlockSource};
use std::collections::HashSet;

fn crc(mut seed: u32, data: &[u8]) -> u32 {
    for &byte in data {
        seed ^= u32::from(byte);
        for _ in 0..8 {
            seed = (seed >> 1) ^ if seed & 1 != 0 { 0x82f63b78 } else { 0 }
        }
    }
    seed
}
fn u32at(data: &[u8], i: usize) -> u64 {
    u64::from(le32(data, i))
}
struct Fs<'a> {
    src: &'a dyn BlockSource,
    block: u64,
    blocks: u64,
    table: u64,
    inode_size: usize,
    descriptor: usize,
    per_group: u32,
    inodes: u32,
    seed: Option<u32>,
}
impl<'a> Fs<'a> {
    fn open(src: &'a dyn BlockSource) -> Result<Self> {
        let mut s = [0; 1024];
        src.read_at(1024, &mut s)?;
        let features = le32(&s, 96);
        let ro = le32(&s, 100);
        // filetype, extents, 64-bit, flex_bg, csum_seed. Reject dirty journals and unsupported layouts.
        if le16(&s, 56) != 0xef53
            || features & 0x42 != 0x42
            || features & !0x22c2 != 0
            || ro & !0x47f != 0
            || le16(&s, 58) & 3 != 1
            || le32(&s, 24) > 5
        {
            return Err(invalid("UNSUPPORTED_FEATURE"));
        }
        let seed = if ro & 0x400 != 0 {
            if s[373] != 1 || crc(!0, &s[..1020]) != le32(&s, 1020) {
                return Err(invalid("EXT4 superblock checksum"));
            }
            Some(if features & 0x2000 != 0 {
                le32(&s, 624)
            } else {
                crc(!0, &s[104..120])
            })
        } else {
            if ro & 0x10 != 0 {
                return Err(invalid("legacy GDT checksum unsupported"));
            }
            None
        };
        let block = 1024u64 << le32(&s, 24);
        let large = features & 0x80 != 0;
        let blocks = u32at(&s, 4) | if large { u32at(&s, 336) << 32 } else { 0 };
        let descriptor = if large {
            usize::from(le16(&s, 254))
        } else {
            32
        };
        let inode_size = usize::from(le16(&s, 88));
        let per_group = le32(&s, 40);
        let inodes = le32(&s, 0);
        let first = u32at(&s, 20);
        if first != u64::from(block == 1024)
            || blocks <= first + 1
            || blocks > src.len() / block
            || per_group == 0
            || inodes < 2
            || !matches!((large, descriptor), (true, 64) | (false, 32))
            || !inode_size.is_power_of_two()
            || inode_size < 128
            || inode_size > block as usize
            || le32(&s, 32) == 0
            || u64::from(inodes.div_ceil(per_group)) > (blocks - first).div_ceil(u32at(&s, 32))
        {
            return Err(invalid("EXT4 geometry"));
        }
        Ok(Self {
            src,
            block,
            blocks,
            table: (first + 1) * block,
            inode_size,
            descriptor,
            per_group,
            inodes,
            seed,
        })
    }
    fn read(&self, offset: u64, b: &mut [u8]) -> Result<()> {
        if offset
            .checked_add(b.len() as u64)
            .is_none_or(|end| end > self.blocks * self.block)
        {
            return Err(invalid("EXT4 bounds"));
        }
        self.src.read_at(offset, b)
    }
    fn inode(&self, num: u32) -> Result<(Vec<u8>, Option<u32>)> {
        if num == 0 || num > self.inodes {
            return Err(invalid("inode number"));
        }
        let group = (num - 1) / self.per_group;
        let mut desc = vec![0; self.descriptor];
        self.read(
            self.table + u64::from(group) * self.descriptor as u64,
            &mut desc,
        )?;
        if let Some(seed) = self.seed {
            let wanted = le16(&desc, 30);
            desc[30..32].fill(0);
            if crc(crc(seed, &group.to_le_bytes()), &desc) as u16 != wanted {
                return Err(invalid("EXT4 descriptor checksum"));
            }
        }
        let start = u32at(&desc, 8)
            | if self.descriptor == 64 {
                u32at(&desc, 40) << 32
            } else {
                0
            };
        if start == 0 || start >= self.blocks {
            return Err(invalid("inode table"));
        }
        let delta = u64::from((num - 1) % self.per_group) * self.inode_size as u64;
        let mut data = vec![0; self.inode_size];
        self.read(
            (start * self.block)
                .checked_add(delta)
                .ok_or(invalid("inode offset"))?,
            &mut data,
        )?;
        let seed = self
            .seed
            .map(|s| crc(crc(s, &num.to_le_bytes()), &data[100..104]));
        if let Some(s) = seed {
            let low = le16(&data, 124);
            data[124..126].fill(0);
            let high = if data.len() >= 132 && le16(&data, 128) >= 4 {
                let high = le16(&data, 130);
                data[130..132].fill(0);
                Some(high)
            } else {
                None
            };
            let sum = crc(s, &data);
            if sum as u16 != low || high.is_some_and(|h| h != (sum >> 16) as u16) {
                return Err(invalid("EXT4 inode checksum"));
            }
        }
        if le16(&data, 26) == 0 || le32(&data, 20) != 0 {
            return Err(invalid("inactive inode"));
        }
        Ok((data, seed))
    }
    fn ranges(&self, inode: &[u8], size: u64, seed: Option<u32>) -> Result<Vec<Extent>> {
        if size == 0 {
            return Ok(vec![]);
        }
        if le32(inode, 32) & 0x10000804 != 0 {
            return Err(invalid("unsupported inode storage"));
        }
        let mut tree = Tree {
            fs: self,
            size,
            seed,
            next: 0,
            out: vec![],
            seen: HashSet::new(),
        };
        if le32(inode, 32) & 0x80000 != 0 {
            tree.walk(&inode[40..100], le16(inode, 46), true)?;
        } else {
            for i in 0usize..15 {
                if tree.next == size {
                    break;
                }
                tree.pointer(u32at(inode, 40 + 4 * i), i.saturating_sub(11))?;
            }
        }
        if tree.next != size {
            return Err(invalid("incomplete extents"));
        }
        Ok(tree.out)
    }
}

struct Tree<'a> {
    fs: &'a Fs<'a>,
    size: u64,
    seed: Option<u32>,
    next: u64,
    out: Vec<Extent>,
    seen: HashSet<u64>,
}
impl Tree<'_> {
    fn pointer(&mut self, addr: u64, level: usize) -> Result<()> {
        if addr == 0
            || addr >= self.fs.blocks
            || self.seen.len() >= 1_000_000
            || !self.seen.insert(addr)
        {
            return Err(invalid("invalid or duplicate block pointer"));
        }
        let offset = addr * self.fs.block;
        if level == 0 {
            let bytes = self.fs.block.min(self.size - self.next);
            if let Some(last) = self.out.last_mut().filter(|e| e.offset + e.bytes == offset) {
                last.bytes += bytes
            } else {
                self.out.push(Extent { offset, bytes })
            }
            self.next += bytes;
        } else {
            let mut data = vec![0; self.fs.block as usize];
            self.fs.read(offset, &mut data)?;
            for ptr in data.as_chunks::<4>().0 {
                if self.next == self.size {
                    break;
                }
                self.pointer(u32at(ptr, 0), level - 1)?;
            }
        }
        Ok(())
    }

    fn walk(&mut self, node: &[u8], depth: u16, root: bool) -> Result<()> {
        let count = usize::from(le16(node, 2));
        let max = usize::from(le16(node, 4));
        if depth > 5
            || le16(node, 0) != 0xf30a
            || le16(node, 6) != depth
            || count == 0
            || count > max
            || max > (node.len() - 12) / 12
        {
            return Err(invalid("EXT4 extent header"));
        }
        if !root {
            let tail = 12 + 12 * max;
            if let Some(seed) = self.seed {
                if tail + 4 > node.len() || crc(seed, &node[..tail]) != le32(node, tail) {
                    return Err(invalid("EXT4 extent checksum"));
                }
            }
        }
        let block = self.fs.block;
        for e in node[12..12 + count * 12].as_chunks::<12>().0 {
            if self.next != u32at(e, 0) * block || self.next >= self.size {
                return Err(invalid("sparse or overlapping extents"));
            }
            if depth > 0 {
                let address = u32at(e, 4) | (u64::from(le16(e, 8)) << 32);
                if address == 0
                    || address >= self.fs.blocks
                    || self.seen.len() >= 65536
                    || !self.seen.insert(address)
                {
                    return Err(invalid("extent tree cycle or range"));
                }
                let mut child = vec![0; block as usize];
                self.fs.read(address * block, &mut child)?;
                self.walk(&child, depth - 1, false)?;
            } else {
                let count = u64::from(le16(e, 4));
                let physical = u32at(e, 8) | (u64::from(le16(e, 6)) << 32);
                if physical == 0
                    || count == 0
                    || count > 32768
                    || physical + count > self.fs.blocks
                    || self.out.len() >= 1_000_000
                {
                    return Err(invalid("unwritten or invalid extent"));
                }
                let bytes = (count * block).min(self.size - self.next);
                self.out.push(Extent {
                    offset: physical * block,
                    bytes,
                });
                self.next += bytes;
            }
        }
        Ok(())
    }
}

/// Byte ranges of the unallocated blocks, from the group bitmaps.
pub fn free(src: &dyn BlockSource) -> Result<Vec<Extent>> {
    let fs = Fs::open(src)?;
    let mut s = [0; 1024];
    src.read_at(1024, &mut s)?;
    let (first, per_group) = (u32at(&s, 20), u32at(&s, 32));
    if per_group > fs.block * 8 {
        return Err(invalid("EXT4 group size"));
    }
    let mut bits = vec![0; fs.block as usize];
    let mut loaded = u64::MAX;
    let mut uninit = false;
    free_runs(fs.blocks - first, fs.block, first * fs.block, |n| {
        let group = n / per_group;
        if group != loaded {
            let mut desc = vec![0; fs.descriptor];
            fs.read(fs.table + group * fs.descriptor as u64, &mut desc)?;
            // An uninitialised group has no written bitmap: read all of it.
            uninit = le16(&desc, 18) & 2 != 0;
            if !uninit {
                let high = if fs.descriptor == 64 {
                    u32at(&desc, 32) << 32
                } else {
                    0
                };
                let at = u32at(&desc, 0) | high;
                if at == 0 || at >= fs.blocks {
                    return Err(invalid("block bitmap"));
                }
                fs.read(at * fs.block, &mut bits)?;
            }
            loaded = group;
        }
        let bit = n % per_group;
        Ok(uninit || bits[(bit / 8) as usize] & (1 << (bit % 8)) == 0)
    })
}

pub fn list(src: &dyn BlockSource, emit: &mut dyn FnMut(Entry) -> Result<()>) -> Result<()> {
    let fs = Fs::open(src)?;
    let mut pending = vec![(2u32, String::new())];
    let mut dirs = HashSet::new();
    while let Some((num, path)) = pending.pop() {
        let (inode, seed) = fs.inode(num)?;
        let mode = le16(&inode, 0) & 0xf000;
        if !matches!(mode, 0x4000 | 0x8000) {
            continue;
        }
        let size = u32at(&inode, 4) | (u32at(&inode, 108) << 32);
        let ranges = fs.ranges(&inode, size, seed)?;
        if mode == 0x8000 {
            let mut secs = i64::from(le32(&inode, 16) as i32);
            if inode.len() >= 140 && le16(&inode, 128) >= 12 {
                secs += i64::from(le32(&inode, 136) & 3) << 32
            }
            emit(Entry {
                path,
                size,
                deleted: false,
                extents: ranges,
                modified: utc(secs),
                status: "unverifiable",
                reason: "EXT4 extents mapped, content unchecked",
            })?;
            continue;
        }
        if !dirs.insert(num)
            || dirs.len() > 100_000
            || size == 0
            || !size.is_multiple_of(fs.block)
            || le32(&inode, 32) & 0x1000 != 0
        {
            return Err(invalid("indexed, malformed or repeated directory"));
        }
        let mut buf = vec![0; fs.block as usize];
        for r in ranges {
            for index in 0..r.bytes / fs.block {
                fs.read(r.offset + index * fs.block, &mut buf)?;
                let mut limit = buf.len();
                if let Some(seed) = seed {
                    limit -= 12;
                    if buf[limit..limit + 8] != [0, 0, 0, 0, 12, 0, 0, 0xde]
                        || crc(seed, &buf[..limit]) != le32(&buf, limit + 8)
                    {
                        return Err(invalid("EXT4 directory checksum"));
                    }
                }
                let mut pos = 0;
                while pos < limit {
                    if limit - pos < 8 {
                        return Err(invalid("short directory record"));
                    }
                    let child = le32(&buf, pos);
                    let len = usize::from(le16(&buf, pos + 4));
                    let n = usize::from(buf[pos + 6]);
                    if len < 8 + n || len % 4 != 0 || pos + len > limit {
                        return Err(invalid("directory record length"));
                    }
                    if child != 0 {
                        let name = std::str::from_utf8(&buf[pos + 8..pos + 8 + n])
                            .map_err(|_| invalid("non-UTF8 name"))?;
                        if name.is_empty() || name.contains(['/', '\0']) {
                            return Err(invalid("directory name"));
                        }
                        if !matches!(name, "." | "..") {
                            if pending.len() >= 16384 || path.len() + n >= 4096 {
                                return Err(invalid("directory traversal limit"));
                            }
                            let full = if path.is_empty() {
                                name.into()
                            } else {
                                format!("{path}/{name}")
                            };
                            pending.push((child, full))
                        }
                    }
                    pos += len;
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests;
