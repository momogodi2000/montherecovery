// SPDX-License-Identifier: GPL-3.0-or-later
//! Local Linux metadata. Reject incomplete topology instead of guessing write safety.
use super::{Disk, PartitionInfo};
use std::{
    fs,
    io::{Error, Result},
    path::Path,
};

fn field(p: &Path) -> Result<String> {
    Ok(fs::read_to_string(p)?.trim().to_owned())
}
fn number<T: std::str::FromStr>(p: &Path) -> Result<T> {
    field(p)?.parse().map_err(|_| Error::other("sysfs number"))
}
fn bytes(p: &Path) -> Result<u64> {
    number::<u64>(&p.join("size"))?
        .checked_mul(512)
        .ok_or_else(|| Error::other("disk size"))
}
fn mounts(info: &str, id: &str) -> Vec<String> {
    info.lines()
        .filter_map(|line| {
            let mut columns = line.split_whitespace();
            if columns.nth(2)? != id {
                return None;
            }
            Some(
                columns
                    .nth(1)?
                    .replace("\\040", " ")
                    .replace("\\011", "\t")
                    .replace("\\012", "\n")
                    .replace("\\134", "\\"),
            )
        })
        .collect()
}

fn bus(path: &str) -> &'static str {
    for (pattern, name) in [
        ("/usb", "usb"),
        ("/nvme", "nvme"),
        ("/mmc_host", "mmc"),
        ("/ata", "sata"),
        ("/virtio", "virtio"),
    ] {
        if path.contains(pattern) {
            return name;
        }
    }
    "unknown"
}

pub fn inventory() -> Result<Vec<Disk>> {
    let info = fs::read_to_string("/proc/self/mountinfo")?;
    let swaps = fs::read_to_string("/proc/swaps")?;
    let mut disks = Vec::new();
    for entry in fs::read_dir("/sys/block")? {
        let path = entry?.path().canonicalize()?;
        if !path.join("device").exists()
            || path.join("device/type").exists() && field(&path.join("device/type"))? == "5"
        {
            continue;
        }
        let name = |p: &Path| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(String::from)
                .ok_or_else(|| Error::other("disk name"))
        };
        let id = name(&path)?;
        let mut system = false;
        let mut volumes = Vec::new();
        let mut nodes = vec![path.clone()];
        for child in fs::read_dir(&path)? {
            let p = child?.path();
            if p.join("partition").is_file() {
                nodes.push(p)
            }
        }
        for node in nodes {
            let part = name(&node)?;
            let mut mounted = mounts(&info, &field(&node.join("dev"))?);
            let dev = format!("/dev/{part}");
            if swaps
                .lines()
                .any(|line| line.split_whitespace().next() == Some(&dev))
            {
                mounted.push("[SWAP]".into());
            }
            if fs::read_dir(node.join("holders"))?.next().is_some() {
                // The backing medium of a stacked device is never a safe write target.
                system = true;
            }
            mounted.sort();
            system |= mounted.iter().any(|m| {
                matches!(m.as_str(), "/" | "/usr" | "/var" | "[SWAP]") || m.starts_with("/boot")
            });
            if part != id || !mounted.is_empty() {
                volumes.push(PartitionInfo {
                    id: part,
                    bytes: bytes(&node)?,
                    mounts: mounted,
                });
            }
        }
        volumes.sort_by(|a, b| a.id.cmp(&b.id));
        disks.push(Disk {
            id,
            system,
            volumes,
            bytes: bytes(&path)?,
            read_only: field(&path.join("ro"))? != "0",
            sector: number(&path.join("queue/logical_block_size"))?,
            physical_sector: number(&path.join("queue/physical_block_size"))?,
            bus: bus(&path.to_string_lossy()).into(),
            model: field(&path.join("device/model")).unwrap_or_default(),
            serial: field(&path.join("device/serial"))
                .ok()
                .filter(|s| !s.is_empty()),
        });
    }
    disks.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(disks)
}

#[test]
fn mount_identity_and_escaping() {
    let input =
        "23 1 8:1 / /run/usb\\040key rw - vfat /dev/sda1 rw\n24 1 8:10 / / rw - ext4 /dev/sda10 rw";
    assert_eq!(mounts(input, "8:1"), ["/run/usb key"]);
    assert_eq!(mounts(input, "8:10"), ["/"]);
    assert!(mounts(input, "8:2").is_empty());
    assert_eq!(bus("/devices/pci/usb1/1-3/block/sda"), "usb");
}
