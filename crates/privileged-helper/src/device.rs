// SPDX-License-Identifier: GPL-3.0-or-later
//! Physical drives. Compiled only with `device-write`; NOT validated on real hardware.
use crate::{Backend, Opened};
use block_io::{
    inventory::{self, Disk},
    BlockSource,
};
use sanitize::{
    engine::{Hazards, Target},
    Identity,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Error, Read, Result, Seek, SeekFrom, Write},
};

pub struct Devices;

fn find(id: &str) -> Result<(Disk, Vec<Disk>)> {
    let all = inventory::list().map_err(|_| Error::other("inventory"))?;
    let disk = all
        .iter()
        .find(|d| d.id == id)
        .cloned()
        .ok_or_else(|| Error::other("gone"))?;
    Ok((disk, all))
}

fn identify(disk: &Disk) -> Result<Identity> {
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
fn ambiguous(disk: &Disk, all: &[Disk]) -> bool {
    disk.serial.as_deref().is_none_or(|s| s.trim().is_empty())
        && all
            .iter()
            .filter(|d| d.model == disk.model && d.bytes == disk.bytes)
            .count()
            > 1
        || disk.serial.as_deref().is_some_and(|s| {
            all.iter()
                .filter(|d| {
                    d.serial.as_deref() == Some(s) && d.model == disk.model && d.bytes == disk.bytes
                })
                .count()
                > 1
        })
}

/// Direct I/O needs sector-aligned memory; over-allocate and slice.
struct Aligned {
    raw: Vec<u8>,
    start: usize,
    len: usize,
}
impl Aligned {
    fn new(len: usize) -> Self {
        let raw = vec![0; len + 4096];
        let start = raw.as_ptr().align_offset(4096);
        Self { raw, start, len }
    }
    fn get(&mut self) -> &mut [u8] {
        &mut self.raw[self.start..self.start + self.len]
    }
}

struct DeviceTarget {
    disk: Disk,
    original: Identity,
    file: Option<File>,
}

fn open_exclusive(disk: &Disk) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    let path = {
        use std::os::windows::fs::OpenOptionsExt;
        const NO_BUFFERING: u32 = 0x2000_0000;
        const WRITE_THROUGH: u32 = 0x8000_0000;
        options
            .share_mode(0)
            .custom_flags(NO_BUFFERING | WRITE_THROUGH);
        format!(r"\\.\PhysicalDrive{}", disk.id)
    };
    #[cfg(target_os = "linux")]
    let path = {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_EXCL | libc::O_DIRECT);
        format!("/dev/{}", disk.id)
    };
    options.open(path)
}

impl DeviceTarget {
    fn file(&mut self) -> Result<&mut File> {
        self.file.as_mut().ok_or_else(|| Error::other("not locked"))
    }
}

impl Target for DeviceTarget {
    fn identity(&mut self) -> Result<Identity> {
        let (disk, _) = find(&self.disk.id)?;
        if disk != self.disk {
            return Err(Error::other("changed"));
        }
        // While we hold the exclusive handle, content is re-read through it.
        match self.file.as_mut() {
            Some(file) => {
                let n = self.disk.bytes.min(65536) as usize;
                let mut head = Aligned::new(n);
                file.seek(SeekFrom::Start(0))?;
                file.read_exact(head.get())?;
                Ok(Identity {
                    metadata: format!("{:x}", Sha256::digest(head.get())),
                    ..self.original.clone()
                })
            }
            None => identify(&disk),
        }
    }
    fn lock(&mut self) -> Result<()> {
        self.file = Some(open_exclusive(&self.disk)?);
        Ok(())
    }
    fn write_at(&mut self, offset: u64, data: &[u8]) -> Result<()> {
        let mut block = Aligned::new(data.len());
        block.get().copy_from_slice(data);
        let file = self.file()?;
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(block.get())
    }
    fn flush(&mut self) -> Result<()> {
        self.file()?.sync_all()
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let mut block = Aligned::new(buf.len());
        let file = self.file()?;
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(block.get())?;
        buf.copy_from_slice(block.get());
        Ok(())
    }
}

impl Backend for Devices {
    fn open(&mut self, name: &str) -> std::result::Result<Opened, &'static str> {
        let id = name.strip_prefix("disk:").ok_or("BAD_REQUEST")?;
        let (disk, all) = find(id).map_err(|_| "DEVICE_GONE")?;
        let hazards = Hazards {
            system: disk.system,
            mounted: disk.volumes.iter().any(|v| !v.mounts.is_empty()),
            read_only: disk.read_only,
            in_use: false,
            ambiguous: ambiguous(&disk, &all),
        };
        // A refused disk is never opened, not even for reading.
        let identity = if hazards.system {
            Identity {
                model: disk.model.clone(),
                serial: disk.serial.clone(),
                size: disk.bytes,
                sector: disk.sector,
                physical_sector: disk.physical_sector,
                metadata: String::new(),
            }
        } else {
            identify(&disk).map_err(|_| "ACCESS_DENIED")?
        };
        Ok(Opened {
            target: Box::new(DeviceTarget {
                disk,
                original: identity.clone(),
                file: None,
            }),
            identity,
            hazards,
            writable: true,
        })
    }
}

#[test]
fn aligned_io_on_a_new_virtual_image_only() {
    // Exercise the real device I/O methods without resolving a physical drive.
    let file = tempfile::tempfile().unwrap();
    file.set_len(1 << 20).unwrap();
    let mut device = DeviceTarget {
        disk: Disk {
            id: "synthetic".into(),
            model: "test".into(),
            bytes: 1 << 20,
            serial: None,
            bus: "virtual".into(),
            sector: 512,
            physical_sector: 4096,
            system: false,
            read_only: false,
            volumes: vec![],
        },
        original: Identity::default(),
        file: Some(file),
    };
    let mut buf = vec![0xa5; 1 << 20];
    device.write_at(0, &buf).unwrap();
    device.flush().unwrap();
    buf.fill(0);
    device.read_at(0, &mut buf).unwrap();
    assert!(buf.iter().all(|b| *b == 0xa5));
    device.write_at(0, &vec![0; 1 << 20]).unwrap();
    device.flush().unwrap();
    device.read_at(0, &mut buf).unwrap();
    assert!(buf.iter().all(|b| *b == 0));
}

/// Run by fixtures/virtual_write.sh: the real locked, unbuffered path on a new loop device.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a disposable loop device in MONTHE_TEST_LOOP"]
fn erase_io_on_a_new_loop_device() {
    let path = std::env::var("MONTHE_TEST_LOOP").unwrap();
    let id = path.strip_prefix("/dev/").unwrap();
    assert!(id.starts_with("loop") && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true"));
    let mut device = DeviceTarget {
        disk: Disk {
            id: id.into(),
            model: "loop".into(),
            bytes: 128 << 20,
            serial: None,
            bus: "virtual".into(),
            sector: 512,
            physical_sector: 512,
            system: false,
            read_only: false,
            volumes: vec![],
        },
        original: Identity::default(),
        file: None,
    };
    device.lock().unwrap();
    let mut buf = vec![0xa5; 1 << 20];
    for value in [0xa5, 0] {
        buf.fill(value);
        for at in 0..128 {
            device.write_at(at << 20, &buf).unwrap();
        }
        device.flush().unwrap();
        for at in 0..128 {
            buf.fill(!value);
            device.read_at(at << 20, &mut buf).unwrap();
            assert!(buf.iter().all(|b| *b == value), "block {at}");
        }
    }
}
