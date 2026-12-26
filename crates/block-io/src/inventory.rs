// SPDX-License-Identifier: GPL-3.0-or-later
//! REC-01. Only OS inventory can supply a device path. No caller-provided shell text.
use crate::{geometry, BlockError, BlockSource};
#[cfg(test)]
use std::process::Command;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    sync::Mutex,
};

pub use monthe_platform::{Disk, PartitionInfo};

pub fn list() -> Result<Vec<Disk>, BlockError> {
    monthe_platform::inventory().map_err(BlockError::Io)
}
#[cfg(all(test, windows))]
fn oracle() -> Result<Vec<Disk>, BlockError> {
    // Fixed Storage module queries, no elevation and no user-controlled arguments.
    let exe = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").ok_or(BlockError::Invalid("SystemRoot"))?,
    )
    .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let output=Command::new(exe).args(["-NoProfile","-NonInteractive","-Command",r#"
 $ErrorActionPreference='Stop'
 [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
 $items=@(Get-Disk | ForEach-Object {
 $d=$_
 $parts=@(Get-Partition -DiskNumber $d.Number -ErrorAction SilentlyContinue | ForEach-Object {
 [pscustomobject]@{id=[string]$_.PartitionNumber;bytes=$_.Size;mounts=@($_.AccessPaths | Where-Object {$_})}
 })
 [pscustomobject]@{id=[string]$d.Number;model=[string]$d.FriendlyName;serial=$d.SerialNumber;bus=[string]$d.BusType;bytes=$d.Size;sector=$d.LogicalSectorSize;physical_sector=$d.PhysicalSectorSize;volumes=$parts;system=[bool]($d.IsSystem -or $d.IsBoot);read_only=[bool]$d.IsReadOnly}
 })
 ConvertTo-Json -Depth 6 -Compress -InputObject $items
 "#]).output()?;
    if !output.status.success() {
        return Err(BlockError::Invalid("inventory unavailable"));
    }
    serde_json::from_slice(&output.stdout).map_err(|_| BlockError::Invalid("inventory data"))
}

#[cfg(all(test, target_os = "linux"))]
fn oracle() -> Result<Vec<Disk>, BlockError> {
    let output = Command::new("/usr/bin/lsblk")
        .args([
            "--bytes",
            "--json",
            "--output",
            "NAME,TYPE,MODEL,SERIAL,TRAN,SIZE,LOG-SEC,PHY-SEC,MOUNTPOINTS,RO",
        ])
        .output()?;
    if !output.status.success() {
        return Err(BlockError::Invalid("inventory unavailable"));
    }
    let data: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| BlockError::Invalid("inventory data"))?;
    let mut disks = Vec::new();
    for d in data["blockdevices"]
        .as_array()
        .ok_or(BlockError::Invalid("devices"))?
    {
        if d["type"] != "disk" {
            continue;
        }
        let mut volumes = vec![];
        let mut nodes = vec![d];
        while let Some(p) = nodes.pop() {
            if let Some(children) = p["children"].as_array() {
                nodes.extend(children)
            }
            let mounts: Vec<_> = p["mountpoints"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            if p["type"] != "disk" || !mounts.is_empty() {
                volumes.push(PartitionInfo {
                    id: p["name"].as_str().unwrap_or_default().into(),
                    bytes: p["size"].as_u64().unwrap_or_default(),
                    mounts,
                })
            }
        }
        let system = volumes.iter().flat_map(|v| &v.mounts).any(|m| {
            m == "/" || m == "[SWAP]" || m.starts_with("/boot") || m == "/usr" || m == "/var"
        });
        disks.push(Disk {
            system,
            read_only: d["ro"].as_bool().unwrap_or(true),
            id: d["name"].as_str().unwrap_or_default().into(),
            model: d["model"].as_str().unwrap_or_default().into(),
            serial: d["serial"].as_str().map(String::from),
            bus: d["tran"].as_str().unwrap_or_default().into(),
            bytes: d["size"].as_u64().unwrap_or_default(),
            sector: d["log-sec"]
                .as_u64()
                .unwrap_or_default()
                .try_into()
                .unwrap_or_default(),
            physical_sector: d["phy-sec"]
                .as_u64()
                .unwrap_or_default()
                .try_into()
                .unwrap_or_default(),
            volumes,
        });
    }
    Ok(disks)
}

pub struct DeviceSource {
    file: Mutex<File>,
    disk: Disk,
}
impl DeviceSource {
    pub fn open(expected: &Disk) -> Result<Self, BlockError> {
        let ss = geometry(expected.sector)?;
        if expected.bytes == 0
            || !expected.bytes.is_multiple_of(ss)
            || expected.id.is_empty()
            || !expected
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(BlockError::Invalid("disk geometry or id"));
        }
        let verify = || {
            if list()?.iter().any(|d| d == expected) {
                Ok(())
            } else {
                Err(BlockError::Invalid("IDENTITY_CHANGED"))
            }
        };
        verify()?;
        #[cfg(windows)]
        let path = format!(r"\\.\PhysicalDrive{}", expected.id);
        #[cfg(target_os = "linux")]
        let path = format!("/dev/{}", expected.id);
        let file = File::open(path)?;
        verify()?;
        Ok(Self {
            file: Mutex::new(file),
            disk: expected.clone(),
        })
    }
}
impl BlockSource for DeviceSource {
    fn len(&self) -> u64 {
        self.disk.bytes
    }
    fn sector_size(&self) -> u32 {
        self.disk.sector
    }
    fn read_at(&self, offset: u64, mut buf: &mut [u8]) -> Result<(), BlockError> {
        self.check(offset, buf.len())?;
        let ss = self.sector_size() as usize;
        let mut file = self
            .file
            .lock()
            .map_err(|_| BlockError::Invalid("device lock"))?;
        let mut skip = (offset % ss as u64) as usize;
        file.seek(SeekFrom::Start(offset - skip as u64))?;
        let mut scratch = [0; 4096];
        while !buf.is_empty() {
            if skip == 0 && buf.len() >= ss {
                let n = buf.len() / ss * ss;
                file.read_exact(&mut buf[..n])?;
                buf = &mut buf[n..];
            } else {
                file.read_exact(&mut scratch[..ss])?;
                let n = buf.len().min(ss - skip);
                buf[..n].copy_from_slice(&scratch[skip..skip + n]);
                buf = &mut buf[n..];
                skip = 0;
            }
        }
        Ok(())
    }
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "compare live read-only disk metadata with the Storage cmdlets"]
fn compare_inventory() {
    let mut reference = oracle().unwrap();
    let mut actual = list().unwrap();
    for drives in [&mut reference, &mut actual] {
        drives.sort_by(|a, b| a.id.cmp(&b.id));
        for d in drives {
            d.volumes.sort_by(|a, b| a.id.cmp(&b.id));
            for p in &mut d.volumes {
                p.mounts.sort();
            }
        }
    }
    assert!(reference == actual, "inventory mismatch");
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires /sys, /proc and lsblk in the same namespace"]
fn compare_linux_inventory() {
    let baseline = oracle().unwrap();
    for d in list().unwrap() {
        let prior = baseline.iter().find(|p| p.id == d.id).unwrap();
        assert_eq!(
            (d.bytes, d.sector, d.physical_sector),
            (prior.bytes, prior.sector, prior.physical_sector)
        );
        assert!(!prior.system || d.system);
        assert!(!prior.read_only || d.read_only);
    }
}
