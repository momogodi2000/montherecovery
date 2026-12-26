// SPDX-License-Identifier: GPL-3.0-or-later
//! Volumes that no partition table lists any more. Only reads; no table is ever written.
use crate::probe::{probe, FsKind};
use block_io::{le16, le32, le64, BlockError, BlockSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub start: u64,
    pub bytes: u64,
    pub kind: FsKind,
}

const ALIGNMENT: u64 = 1 << 20;
/// A damaged or hostile medium cannot make the list grow without bound.
const LIMIT: usize = 64;

/// The volume size its own header declares, when it is plausible.
fn declared(src: &dyn BlockSource, start: u64, kind: FsKind) -> Result<Option<u64>, BlockError> {
    let mut b = [0u8; 512];
    Ok(match kind {
        FsKind::Fat32 | FsKind::Ntfs | FsKind::ExFat => {
            src.read_at(start, &mut b)?;
            match kind {
                FsKind::Fat32 => {
                    let short = u64::from(le16(&b, 19));
                    let sectors = if short != 0 {
                        short
                    } else {
                        u64::from(le32(&b, 32))
                    };
                    sectors.checked_mul(u64::from(le16(&b, 11)))
                }
                // The boot sector copy at the end is not counted in the total.
                FsKind::Ntfs => le64(&b, 40)
                    .checked_add(1)
                    .and_then(|n| n.checked_mul(u64::from(le16(&b, 11)))),
                _ => (9..=12)
                    .contains(&b[108])
                    .then(|| le64(&b, 72).checked_mul(1 << b[108]))
                    .flatten(),
            }
        }
        FsKind::Ext4 | FsKind::Ext2Or3 => {
            let mut s = [0u8; 512];
            src.read_at(start + 1024, &mut s)?;
            let high = if le32(&s, 96) & 0x80 != 0 {
                u64::from(le32(&s, 0x150))
            } else {
                0
            };
            let blocks = u64::from(le32(&s, 4)) | high << 32;
            let shift = le32(&s, 24);
            // A superblock that belongs to a later block group is only a copy.
            (le16(&s, 90) == 0 && shift <= 6)
                .then(|| blocks.checked_mul(1024 << shift))
                .flatten()
        }
        _ => None,
    })
}

fn at(src: &dyn BlockSource, start: u64) -> Result<Option<Found>, BlockError> {
    if src.check(start, 2048).is_err() {
        return Ok(None);
    }
    let kind = probe(src, start)?;
    if matches!(kind, FsKind::Unknown | FsKind::Luks | FsKind::BitLocker) {
        return Ok(None);
    }
    Ok(declared(src, start, kind)?
        .filter(|bytes| *bytes > 0 && start.checked_add(*bytes).is_some_and(|e| e <= src.len()))
        .map(|bytes| Found { start, bytes, kind }))
}

/// Looks where partitions usually begin: sector 63 (old tools) and every MiB, up to
/// `limit` bytes. A found volume is skipped over, so files inside it are not listed.
pub fn search(src: &dyn BlockSource, limit: u64) -> Result<Vec<Found>, BlockError> {
    let end = src.len().min(limit);
    let mut found: Vec<Found> = Vec::new();
    let mut start = 63 * u64::from(src.sector_size());
    while start < end && found.len() < LIMIT {
        let mut next = (start / ALIGNMENT + 1) * ALIGNMENT;
        match at(src, start) {
            Ok(Some(volume)) => {
                next = next.max((volume.start + volume.bytes).div_ceil(ALIGNMENT) * ALIGNMENT);
                found.push(volume);
            }
            Ok(None) => {}
            // A bad sector must not stop the search; anything else does.
            Err(BlockError::Io(_)) => {}
            Err(e) => return Err(e),
        }
        start = next;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use block_io::MemSource;

    fn put(data: &mut [u8], at: usize, value: u64, len: usize) {
        data[at..at + len].copy_from_slice(&value.to_le_bytes()[..len]);
    }
    fn ntfs(data: &mut [u8], at: usize, sectors: u64) {
        data[at + 3..at + 11].copy_from_slice(b"NTFS    ");
        put(data, at + 11, 512, 2);
        put(data, at + 40, sectors, 8);
        put(data, at + 510, 0xaa55, 2);
    }
    fn ext(data: &mut [u8], at: usize, blocks: u64, group: u64) {
        put(data, at + 1024 + 4, blocks, 4);
        put(data, at + 1024 + 56, 0xEF53, 2);
        put(data, at + 1024 + 96, 0x40, 4);
        put(data, at + 1024 + 90, group, 2);
    }

    #[test]
    fn finds_volumes_without_a_table_and_skips_their_insides() {
        let mib = 1usize << 20;
        let mut data = vec![0; 12 * mib];
        ntfs(&mut data, mib, 4095);
        // Inside the first volume: an image file, not a partition.
        ntfs(&mut data, 2 * mib, 100);
        ext(&mut data, 5 * mib, 2048, 0);
        // A backup superblock and a volume larger than the medium.
        ext(&mut data, 9 * mib, 2048, 3);
        ntfs(&mut data, 10 * mib, 1 << 40);
        let src = MemSource(data, 512);
        let found = search(&src, u64::MAX).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|f| (f.start, f.bytes, f.kind))
                .collect::<Vec<_>>(),
            vec![
                (mib as u64, 4096 * 512, FsKind::Ntfs),
                (5 * mib as u64, 2048 * 1024, FsKind::Ext4),
            ]
        );
        assert_eq!(search(&src, mib as u64).unwrap(), vec![]);
    }

    #[test]
    fn blank_media_has_nothing() {
        assert!(search(&MemSource(vec![0; 4 << 20], 512), u64::MAX)
            .unwrap()
            .is_empty());
    }
}
