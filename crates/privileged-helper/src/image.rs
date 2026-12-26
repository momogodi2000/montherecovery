// SPDX-License-Identifier: GPL-3.0-or-later
//! Disposable disk image files: the only target available without the `device-write` feature.
use crate::{Backend, Opened};
use sanitize::{
    engine::{Hazards, Target},
    Identity,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Result, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

pub struct Images {
    /// Without this the backend only simulates.
    pub allow_writes: bool,
}

struct ImageTarget {
    path: PathBuf,
    file: File,
}

/// Identity of the file as it is on disk right now. Content is read through `file`, because
/// a locked file cannot be read through a second handle on Windows.
fn describe(path: &Path, mut file: &File) -> Result<Identity> {
    let meta = path.metadata()?;
    let size = meta.len();
    let mut head = vec![0; size.min(65536) as usize];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut head)?;
    let mut h = Sha256::new();
    h.update(&head);
    h.update(path.as_os_str().as_encoded_bytes());
    let created = meta
        .created()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos().to_string());
    Ok(Identity {
        model: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        serial: created,
        size,
        sector: 512,
        physical_sector: 512,
        metadata: format!("{:x}", h.finalize()),
    })
}

impl Target for ImageTarget {
    fn identity(&mut self) -> Result<Identity> {
        describe(&self.path, &self.file)
    }
    fn lock(&mut self) -> Result<()> {
        Ok(self.file.try_lock()?)
    }
    fn write_at(&mut self, offset: u64, data: &[u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(data)
    }
    fn flush(&mut self) -> Result<()> {
        self.file.sync_all()
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(buf)
    }
}

impl Backend for Images {
    fn open(&mut self, name: &str) -> std::result::Result<Opened, &'static str> {
        let path = Path::new(name).canonicalize().map_err(|_| "DEVICE_GONE")?;
        // Device nodes and pipes are never treated as images.
        if !path.is_file() {
            return Err("NOT_A_REGULAR_FILE");
        }
        let read_only = path
            .metadata()
            .map_err(|_| "ACCESS_DENIED")?
            .permissions()
            .readonly();
        let writable = self.allow_writes && !read_only;
        let file = OpenOptions::new()
            .read(true)
            .write(writable)
            .open(&path)
            .map_err(|_| "ACCESS_DENIED")?;
        let identity = describe(&path, &file).map_err(|_| "ACCESS_DENIED")?;
        Ok(Opened {
            target: Box::new(ImageTarget { path, file }),
            identity,
            hazards: Hazards {
                read_only,
                ..Hazards::default()
            },
            writable,
        })
    }
}
