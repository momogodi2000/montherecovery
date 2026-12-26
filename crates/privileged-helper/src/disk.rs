// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only facts about physical drives, shared by formatting and erasure.
use block_io::{
    inventory::{self, Disk},
    BlockSource,
};
use sanitize::Identity;
use sha2::{Digest, Sha256};
use std::io::{Error, Result};

pub(crate) fn find(id: &str) -> Result<(Disk, Vec<Disk>)> {
    let all = inventory::list().map_err(|_| Error::other("inventory"))?;
    let disk = all
        .iter()
        .find(|d| d.id == id)
        .cloned()
        .ok_or_else(|| Error::other("gone"))?;
    Ok((disk, all))
}

/// The medium as it is now, including a digest of its first bytes.
pub(crate) fn identify(disk: &Disk) -> Result<Identity> {
    let source = inventory::DeviceSource::open(disk).map_err(|_| Error::other("open"))?;
    let mut head = vec![0; disk.bytes.min(65536) as usize];
    source
        .read_at(0, &mut head)
        .map_err(|_| Error::other("read"))?;
    Ok(Identity {
        model: disk.model.clone(),
        serial: disk.serial.clone(),
        size: disk.bytes,
        sector: disk.sector,
        physical_sector: disk.physical_sector,
        metadata: format!("{:x}", Sha256::digest(&head)),
    })
}

/// SAFE-02: two media that cannot be told apart block the operation (D3 p. 15).
pub(crate) fn ambiguous(disk: &Disk, all: &[Disk]) -> bool {
    let twins = |same: &dyn Fn(&Disk) -> bool| {
        all.iter()
            .filter(|d| d.model == disk.model && d.bytes == disk.bytes && same(d))
            .count()
            > 1
    };
    match disk.serial.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(serial) => twins(&|d| d.serial.as_deref() == Some(serial)),
        None => twins(&|_| true),
    }
}
