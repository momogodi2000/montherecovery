// SPDX-License-Identifier: GPL-3.0-or-later
//! RG-02/03. Physical origin is resolved from the OS and never supplied as a CLI disk label.
use block_io::{files::*, inventory, BlockSource, ImageSource};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
fn physical(path: &Path) -> Result<String> {
    let exe = PathBuf::from(std::env::var_os("SystemRoot").ok_or(invalid("SystemRoot"))?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let name = path.to_str().ok_or(invalid("path encoding"))?;
    let name = name.strip_prefix(r"\\?\").unwrap_or(name);
    if name.as_bytes().get(1) != Some(&b':') {
        return Err(invalid("UNKNOWN_DISK"));
    }
    let output=Command::new(exe).env("MONTHE_RESOLVE",name).args(["-NoProfile","-NonInteractive","-Command",r#"
 $ErrorActionPreference='Stop'
 $d=@(Get-Volume -FilePath $env:MONTHE_RESOLVE | Get-Partition | Get-Disk)
 if ($d.Count -ne 1 -or [string]$d[0].BusType -notin @('USB','NVMe','SATA','ATA','SD','MMC','SAS')) {exit 1}
 [Console]::Write($d[0].Number)
 "#]).output()?;
    let id = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || id.parse::<u32>().is_err() {
        return Err(invalid("UNKNOWN_DISK"));
    }
    Ok(id)
}
#[cfg(target_os = "linux")]
fn physical(path: &Path) -> Result<String> {
    // Reject virtual, layered, network and multi-device filesystems until topology can be proven.
    let out = Command::new("/usr/bin/findmnt")
        .args(["-n", "-o", "MAJ:MIN,FSTYPE", "--target"])
        .arg(path)
        .output()?;
    if !out.status.success() {
        return Err(invalid("UNKNOWN_DISK"));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut fields = text.split_whitespace();
    let id = fields.next().ok_or(invalid("UNKNOWN_DISK"))?;
    if !id.bytes().all(|b| b.is_ascii_digit() || b == b':')
        || !matches!(
            fields.next(),
            Some("ext4" | "xfs" | "exfat" | "vfat" | "ntfs3" | "ext3" | "ext2")
        )
        || fields.next().is_some()
    {
        return Err(invalid("UNKNOWN_DISK"));
    }
    let mut device = Path::new("/sys/dev/block").join(id).canonicalize()?;
    if device.join("partition").exists() {
        device.pop();
    }
    if device.starts_with("/sys/devices/virtual")
        || !device.starts_with("/sys/devices")
        || device.join("slaves").read_dir()?.next().is_some()
    {
        return Err(invalid("UNKNOWN_DISK"));
    }
    Ok(device
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or(invalid("UNKNOWN_DISK"))?
        .to_owned())
}

enum Origin {
    Image(PathBuf),
    Device(Box<inventory::Disk>),
}
pub struct RecoverySource {
    origin: Origin,
    disk: String,
    source: Box<dyn BlockSource>,
}
impl RecoverySource {
    pub fn open(input: &str) -> Result<Self> {
        if let Some(id) = input.strip_prefix("disk:") {
            let disk = inventory::list()?
                .into_iter()
                .find(|d| d.id == id)
                .ok_or(invalid("DEVICE_GONE"))?;
            if !matches!(
                disk.bus.to_ascii_lowercase().as_str(),
                "usb" | "nvme" | "sata" | "ata" | "sd" | "mmc" | "sas"
            ) {
                return Err(invalid("UNKNOWN_DISK"));
            }
            let source = Box::new(inventory::DeviceSource::open(&disk)?);
            Ok(Self {
                origin: Origin::Device(Box::new(disk)),
                disk: id.into(),
                source,
            })
        } else {
            let path = Path::new(input).canonicalize()?;
            let disk = physical(&path)?;
            let source = Box::new(ImageSource::open(&path, 512)?);
            let this = Self {
                origin: Origin::Image(path),
                disk,
                source,
            };
            this.confirm()?;
            Ok(this)
        }
    }
    /// Keep the same physical destination checks for an authenticated reader.
    pub fn from_verified_device(
        disk: inventory::Disk,
        source: Box<dyn BlockSource>,
    ) -> Result<Self> {
        if !matches!(
            disk.bus.to_ascii_lowercase().as_str(),
            "usb" | "nvme" | "sata" | "ata" | "sd" | "mmc" | "sas"
        ) {
            return Err(invalid("UNKNOWN_DISK"));
        }
        if disk.bytes != source.len() || disk.sector != source.sector_size() {
            return Err(invalid("IDENTITY_CHANGED"));
        }
        let this = Self {
            disk: disk.id.clone(),
            origin: Origin::Device(Box::new(disk)),
            source,
        };
        this.confirm()?;
        Ok(this)
    }
    pub fn identity_key(&self) -> String {
        match &self.origin {
            Origin::Image(p) => format!("{}|{}", self.disk, p.display()),
            Origin::Device(d) => format!(
                "{}|{:?}|{}|{}",
                d.model, d.serial, d.bytes, d.physical_sector
            ),
        }
    }
    pub fn reader(&self) -> &dyn BlockSource {
        self.source.as_ref()
    }
    fn confirm(&self) -> Result<()> {
        let same = match &self.origin {
            Origin::Image(path) => physical(path)? == self.disk,
            Origin::Device(d) => inventory::list()?.contains(d),
        };
        if same {
            Ok(())
        } else {
            Err(invalid("IDENTITY_CHANGED"))
        }
    }
    pub fn reserve(&self, folder: &Path, required: u64) -> Result<Destination<'_>> {
        let path = folder.canonicalize()?;
        if !path.is_dir() {
            return Err(invalid("destination directory"));
        }
        let disk = physical(&path)?;
        if disk == self.disk {
            return Err(invalid("DEST_SAME_DISK"));
        }
        if fs2::available_space(&path)? < required {
            return Err(invalid("NO_SPACE"));
        }
        self.confirm()?;
        Ok(Destination {
            owner: self,
            path,
            disk,
        })
    }
}
pub struct Destination<'a> {
    owner: &'a RecoverySource,
    path: PathBuf,
    disk: String,
}
impl Destination<'_> {
    pub fn folder(&self) -> &Path {
        &self.path
    }
    pub fn confirm(&self, path: &Path) -> Result<()> {
        self.owner.confirm()?;
        if physical(path)? != self.disk {
            return Err(invalid("IDENTITY_CHANGED"));
        }
        Ok(())
    }
}
