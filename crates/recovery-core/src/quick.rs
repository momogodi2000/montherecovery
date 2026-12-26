// SPDX-License-Identifier: GPL-3.0-or-later
//! Metadata scan. All returned offsets are absolute within the selected source.
use block_io::{files::*, BlockSource, Volume};
use partition::{
    lost,
    probe::{probe, FsKind},
    volumes,
};

fn scan(
    src: &dyn BlockSource,
    base: u64,
    emit: &mut dyn FnMut(Entry) -> Result<()>,
) -> Result<bool> {
    let mut send = |mut entry: Entry| {
        for e in &mut entry.extents {
            e.offset = e
                .offset
                .checked_add(base)
                .ok_or(invalid("offset overflow"))?;
        }
        emit(entry)
    };
    match probe(src, 0)? {
        FsKind::Fat32 => fs_fat::list(src, &mut send)?,
        FsKind::ExFat => fs_exfat::list(src, &mut send)?,
        FsKind::Ntfs => fs_ntfs::list(src, &mut send)?,
        FsKind::Ext4 => fs_ext::list(src, &mut send)?,
        FsKind::Unknown => return Ok(false),
        _ => return Err(invalid("UNSUPPORTED_FEATURE")),
    }
    Ok(true)
}
pub fn list(src: &dyn BlockSource, emit: &mut dyn FnMut(Entry) -> Result<()>) -> Result<()> {
    if scan(src, 0, emit)? {
        return Ok(());
    }
    let mut found = false;
    let ss = u64::from(src.sector_size());
    for p in volumes(src)? {
        let base = p.first_lba * ss;
        let volume = Volume::new(src, base, p.sectors * ss)?;
        found |= scan(&volume, base, emit)?;
    }
    // No table leads anywhere: look for volumes where partitions usually begin.
    if !found {
        for l in lost::search(src, u64::MAX)? {
            let volume = Volume::new(src, l.start, l.bytes)?;
            found |= scan(&volume, l.start, emit)?;
        }
    }
    if !found {
        return Err(invalid("UNSUPPORTED_FEATURE"));
    }
    Ok(())
}
