// SPDX-License-Identifier: GPL-3.0-or-later
//! Where deleted content can be: free clusters, gaps between partitions, and
//! every volume whose allocation map cannot be read.
use block_io::{files::*, BlockSource, Volume};
use partition::{
    probe::{probe, FsKind},
    volumes,
};

fn volume(src: &dyn BlockSource) -> Option<Vec<Extent>> {
    match probe(src, 0).ok()? {
        FsKind::Fat32 => fs_fat::free(src).ok(),
        FsKind::ExFat => fs_exfat::free(src).ok(),
        FsKind::Ntfs => fs_ntfs::free(src).ok(),
        FsKind::Ext4 => fs_ext::free(src).ok(),
        _ => None,
    }
}

/// Sorted, non-overlapping (start, end) ranges. Never narrower than what is known free.
pub fn ranges(src: &dyn BlockSource) -> Vec<(u64, u64)> {
    let whole = vec![(0, src.len())];
    if let Some(free) = volume(src) {
        return free
            .iter()
            .map(|e| (e.offset, e.offset + e.bytes))
            .collect();
    }
    let Ok(mut parts) = volumes(src) else {
        return whole;
    };
    let ss = u64::from(src.sector_size());
    parts.sort_by_key(|p| p.first_lba);
    let mut out = vec![];
    let mut covered = 0;
    for p in parts {
        let (Some(base), Some(len)) = (p.first_lba.checked_mul(ss), p.sectors.checked_mul(ss))
        else {
            return whole;
        };
        let Ok(part) = Volume::new(src, base, len) else {
            return whole;
        };
        if base < covered {
            return whole;
        }
        if base > covered {
            out.push((covered, base));
        }
        match volume(&part) {
            Some(free) => out.extend(
                free.iter()
                    .map(|e| (base + e.offset, base + e.offset + e.bytes)),
            ),
            None => out.push((base, base + len)),
        }
        covered = base + len;
    }
    if covered < src.len() {
        out.push((covered, src.len()));
    }
    out
}
