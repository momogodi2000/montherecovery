// SPDX-License-Identifier: GPL-3.0-or-later
//! exFAT boot regions, allocation bitmap and File entry sets.
use block_io::{files::*, le16, le32, le64, BlockError, BlockSource};
use fs_fat::Layout;
use std::collections::HashSet;

fn boot(src: &dyn BlockSource, ss: usize, copy: usize) -> Result<Vec<u8>> {
    let mut data = vec![0; 12 * ss];
    src.read_at((copy * 12 * ss) as u64, &mut data)?;
    if &data[3..11] != b"EXFAT   "
        || data[510..512] != [0x55, 0xaa]
        || data[108] != ss.trailing_zeros() as u8
    {
        return Err(invalid("exFAT signature or sector"));
    }
    let mut sum = 0u32;
    for (i, b) in data[..11 * ss].iter().enumerate() {
        if !matches!(i, 106 | 107 | 112) {
            sum = sum.rotate_right(1).wrapping_add(*b as u32)
        }
    }
    if !data[11 * ss..]
        .as_chunks::<4>()
        .0
        .iter()
        .all(|x| le32(x, 0) == sum)
    {
        return Err(invalid("boot checksum"));
    }
    data.truncate(512);
    Ok(data)
}
fn select_boot(src: &dyn BlockSource) -> Result<Vec<u8>> {
    for ss in [512, 1024, 2048, 4096] {
        let main = boot(src, ss, 0);
        let backup = boot(src, ss, 1);
        match (main, backup) {
            (Ok(a), Ok(b)) => {
                if a[64..106] != b[64..106] || a[108..112] != b[108..112] {
                    return Err(invalid("boot copies disagree"));
                }
                return Ok(a);
            }
            (Ok(a), _) | (_, Ok(a)) => return Ok(a),
            _ => continue,
        }
    }
    Err(invalid("no verified exFAT boot region"))
}

fn check_set(bytes: &[u8], deleted: bool) -> bool {
    let mut sum = 0u16;
    for (i, &b) in bytes.iter().enumerate() {
        if i == 2 || i == 3 {
            continue;
        }
        // Removing a file clears the InUse bit without recomputing the set checksum.
        let b = if deleted && i % 32 == 0 { b | 0x80 } else { b };
        sum = sum.rotate_right(1).wrapping_add(u16::from(b));
    }
    sum == le16(bytes, 2)
}

/// Boot record, geometry, root directory and allocation bitmap of an exFAT volume.
fn open(src: &dyn BlockSource) -> Result<(Vec<u8>, Layout<'_>, Entry)> {
    let b = select_boot(src)?;
    let ss = 1u64 << b[108];
    if b[109] > 25 - b[108] || b[110] != 1 || le32(&b, 80) < 24 || le16(&b, 104) != 0x100 {
        return Err(invalid("unsupported exFAT geometry or revision"));
    }
    let fs = Layout {
        src,
        fat: ss * u64::from(le32(&b, 80)),
        fat_bytes: ss * u64::from(le32(&b, 84)),
        copies: 1,
        heap: ss * u64::from(le32(&b, 88)),
        cluster: ss << b[109],
        count: le32(&b, 92),
        exfat: true,
    };
    fs.validate(
        le64(&b, 72)
            .checked_mul(ss)
            .ok_or(invalid("volume overflow"))?,
    )?;
    let root = le32(&b, 96);
    let dir = fs.directory(root, None)?;
    let bitmap = dir
        .as_chunks::<32>()
        .0
        .iter()
        .take_while(|e| e[0] != 0)
        .find(|e| e[0] == 0x81 && e[1] & 1 == 0)
        .ok_or(invalid("missing bitmap"))?;
    let size = le64(bitmap, 24);
    if size != u64::from(fs.count).div_ceil(8) {
        return Err(invalid("bitmap size"));
    }
    let map = Entry {
        path: String::new(),
        size,
        modified: None,
        deleted: false,
        status: "unverifiable",
        reason: "bitmap",
        extents: fs.chain(le32(bitmap, 20), size, false, false, |_| Ok(true))?,
    };
    Ok((b, fs, map))
}
/// Byte ranges of the unallocated clusters.
pub fn free(src: &dyn BlockSource) -> Result<Vec<Extent>> {
    let (_, fs, map) = open(src)?;
    let mut bits = vec![0; usize::try_from(map.size).map_err(|_| invalid("bitmap size"))?];
    if bits.len() > 64 << 20 {
        return Err(invalid("bitmap size"));
    }
    map.view(src)?.read_at(0, &mut bits)?;
    free_runs(fs.count.into(), fs.cluster, fs.heap, |n| {
        Ok(bits[(n / 8) as usize] & (1 << (n % 8)) == 0)
    })
}
pub fn list(src: &dyn BlockSource, emit: &mut dyn FnMut(Entry) -> Result<()>) -> Result<()> {
    let (b, fs, map) = open(src)?;
    let root = le32(&b, 96);
    let view = map.view(src)?;
    let allocated = |c: u32| -> Result<bool> {
        let mut byte = [0];
        view.read_at(u64::from(c - 2) / 8, &mut byte)?;
        Ok(byte[0] & (1 << ((c - 2) % 8)) != 0)
    };
    let mut pending = vec![(root, String::new(), None)];
    let mut seen = HashSet::new();
    while let Some((c, path, span)) = pending.pop() {
        if !seen.insert(c) || seen.len() > 100_000 {
            return Err(invalid("directory cycle or limit"));
        }
        fs.offset(c)?;
        if !allocated(c)? {
            return Err(invalid("unallocated directory"));
        }
        let data = fs.directory(c, span)?;
        let mut pos = 0;
        while pos + 32 <= data.len() {
            let e = &data[pos..pos + 32];
            if e[0] == 0 {
                break;
            }
            if !matches!(e[0], 0x85 | 0x05) {
                pos += 32;
                continue;
            }
            let deleted = e[0] == 5;
            let count = usize::from(e[1]);
            if !(2..=18).contains(&count) {
                return Err(invalid("secondary count"));
            }
            let end = pos + 32 * (count + 1);
            let set = data.get(pos..end).ok_or(invalid("short entry set"))?;
            pos = end;
            let stream = &set[32..64];
            if !check_set(set, deleted) || stream[0] != if deleted { 0x40 } else { 0xc0 } {
                return Err(invalid("entry checksum or stream"));
            }
            let n = usize::from(stream[3]);
            if n == 0 || count != 1 + n.div_ceil(15) {
                return Err(invalid("name length"));
            }
            let mut words = vec![];
            for item in set[64..].as_chunks::<32>().0 {
                if item[0] != if deleted { 0x41 } else { 0xc1 } {
                    return Err(invalid("filename entry"));
                }
                words.extend((2..32).step_by(2).map(|i| le16(item, i)));
            }
            let name = String::from_utf16(&words[..n]).map_err(|_| invalid("UTF-16"))?;
            if name.contains(['/', '\\', '\0']) || matches!(name.as_str(), "." | "..") {
                return Err(invalid("name"));
            }
            let full = format!("{path}{name}");
            let first = le32(stream, 20);
            let size = le64(stream, 24);
            let contiguous = stream[1] & 2 != 0;
            if le64(stream, 8) != size {
                return Err(invalid("uninitialized stream unsupported"));
            }
            if le16(e, 4) & 16 != 0 {
                if !deleted {
                    if full.len() > 4096 || pending.len() >= 4096 || size == 0 {
                        return Err(invalid("directory limits"));
                    }
                    pending.push((first, full + "/", contiguous.then_some(size)))
                }
                continue;
            }
            let (extents, status, reason) =
                match fs.chain(first, size, deleted, contiguous, allocated) {
                    Ok(x) if deleted => (x, "suspect", "inactive entry, clusters free"),
                    Ok(x) => (
                        x,
                        "unverifiable",
                        "entry checksum and allocation consistent",
                    ),
                    Err(BlockError::Invalid(s)) => (vec![], "suspect", s),
                    Err(err) => return Err(err),
                };
            emit(Entry {
                path: full,
                size,
                deleted,
                modified: dos_time(le16(e, 14), le16(e, 12)),
                extents,
                status,
                reason,
            })?
        }
    }
    Ok(())
}
