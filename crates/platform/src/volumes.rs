// SPDX-License-Identifier: GPL-3.0-or-later
//! What the operating system says about each volume: name, file system, free space.
//! Kept apart from [`Disk`](super::Disk), which identifies a medium: free space
//! changes all the time and must never change an identity.
use super::Disk;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct VolumeDetail {
    pub disk: String,
    pub partition: String,
    pub label: String,
    pub fs: String,
    pub size: u64,
    /// Unknown when the volume is not mounted: nothing is mounted to find out.
    pub free: Option<u64>,
    pub mounts: Vec<String>,
}

#[cfg(windows)]
pub fn volume_details(disks: &[Disk]) -> Vec<VolumeDetail> {
    use serde::Deserialize;
    use wmi::WMIConnection;
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Volume {
        path: Option<String>,
        file_system: Option<String>,
        file_system_label: Option<String>,
        size: Option<u64>,
        size_remaining: Option<u64>,
    }
    let volumes: Vec<Volume> =
        WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage")
            .and_then(|c| {
                c.raw_query(
                    "SELECT Path,FileSystem,FileSystemLabel,Size,SizeRemaining FROM MSFT_Volume",
                )
            })
            .unwrap_or_default();
    let mut out = Vec::new();
    for disk in disks {
        for part in &disk.volumes {
            let found = volumes
                .iter()
                .find(|v| v.path.as_ref().is_some_and(|p| part.mounts.contains(p)));
            let size = found.and_then(|v| v.size).filter(|s| *s > 0);
            out.push(VolumeDetail {
                disk: disk.id.clone(),
                partition: part.id.clone(),
                label: found
                    .and_then(|v| v.file_system_label.clone())
                    .unwrap_or_default(),
                fs: found
                    .and_then(|v| v.file_system.clone())
                    .unwrap_or_default(),
                size: size.unwrap_or(part.bytes),
                free: size.and(found.and_then(|v| v.size_remaining)),
                // Drive letters and folders only; volume GUID paths mean nothing to people.
                mounts: part
                    .mounts
                    .iter()
                    .filter(|m| !m.starts_with(r"\\?\"))
                    .cloned()
                    .collect(),
            });
        }
    }
    out
}

/// `E:ID_FS_LABEL=name` lines of the udev database, readable without privileges.
#[cfg(any(target_os = "linux", test))]
fn udev_value(data: &str, key: &str) -> String {
    data.lines()
        .filter_map(|l| l.strip_prefix("E:")?.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_owned())
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn usage(path: &str) -> Option<(u64, u64)> {
    let name = std::ffi::CString::new(path).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path is NUL terminated and the structure is writable.
    if unsafe { libc::statvfs(name.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: a zero return means the whole structure was filled.
    let stat = unsafe { stat.assume_init() };
    #[allow(clippy::unnecessary_cast)]
    let unit = stat.f_frsize as u64;
    #[allow(clippy::unnecessary_cast)]
    Some((
        (stat.f_blocks as u64).saturating_mul(unit),
        (stat.f_bavail as u64).saturating_mul(unit),
    ))
}

#[cfg(target_os = "linux")]
pub fn volume_details(disks: &[Disk]) -> Vec<VolumeDetail> {
    let udev = |node: &str| {
        std::fs::read_to_string(format!("/sys/class/block/{node}/dev"))
            .and_then(|n| std::fs::read_to_string(format!("/run/udev/data/b{}", n.trim())))
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for disk in disks {
        let mut nodes: Vec<(String, u64, Vec<String>)> = disk
            .volumes
            .iter()
            .map(|p| (p.id.clone(), p.bytes, p.mounts.clone()))
            .collect();
        // A medium formatted without a partition table and not mounted.
        if nodes.is_empty() {
            nodes.push((disk.id.clone(), disk.bytes, Vec::new()));
        }
        for (node, bytes, mounts) in nodes {
            let data = udev(&node);
            let fs = udev_value(&data, "ID_FS_TYPE");
            if disk.volumes.is_empty() && fs.is_empty() {
                continue;
            }
            let used = mounts
                .iter()
                .find(|m| m.starts_with('/'))
                .and_then(|m| usage(m));
            out.push(VolumeDetail {
                disk: disk.id.clone(),
                partition: node,
                label: udev_value(&data, "ID_FS_LABEL"),
                fs,
                size: used.map_or(bytes, |u| u.0),
                free: used.map(|u| u.1),
                mounts,
            });
        }
    }
    out
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn volume_details(_: &[Disk]) -> Vec<VolumeDetail> {
    Vec::new()
}

#[test]
fn udev_lines() {
    let data = "S:disk/by-label/KEY\nE:ID_FS_TYPE=vfat\nE:ID_FS_LABEL=MY_KEY\n";
    assert_eq!(udev_value(data, "ID_FS_LABEL"), "MY_KEY");
    assert_eq!(udev_value(data, "ID_FS_TYPE"), "vfat");
    assert_eq!(udev_value(data, "ID_FS"), "");
}

#[cfg(windows)]
#[test]
#[ignore = "reads this computer's volume list"]
fn live_volumes() {
    let disks = super::inventory().unwrap();
    let details = volume_details(&disks);
    assert!(details.iter().any(|v| v.free.is_some() && !v.fs.is_empty()));
    for v in details {
        println!(
            "disk {} part {} fs {} free {:?}/{} mounts {:?}",
            v.disk, v.partition, v.fs, v.free, v.size, v.mounts
        );
    }
}
