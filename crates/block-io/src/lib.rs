// SPDX-License-Identifier: GPL-3.0-or-later
//! Accès en lecture seule et borné à une source (image disque).
pub mod cache;
pub mod inventory;
use sha2::{Digest, Sha256};
use std::fs::File;

pub fn geometry(sector: u32) -> Result<u64, BlockError> {
    match sector {
        512 | 1024 | 2048 | 4096 => Ok(sector.into()),
        _ => Err(BlockError::Invalid("sector size")),
    }
}

pub fn sha256(src: &dyn BlockSource) -> Result<String, BlockError> {
    let mut h = Sha256::new();
    let mut buf = vec![0; 1024 * 1024];
    let mut pos = 0;
    while pos < src.len() {
        let n = (src.len() - pos).min(buf.len() as u64) as usize;
        src.read_at(pos, &mut buf[..n])?;
        h.update(&buf[..n]);
        pos += n as u64;
    }
    Ok(format!("{:x}", h.finalize()))
}

pub struct Volume<'a> {
    parent: &'a dyn BlockSource,
    start: u64,
    len: u64,
}
impl<'a> Volume<'a> {
    pub fn new(parent: &'a dyn BlockSource, start: u64, len: u64) -> Result<Self, BlockError> {
        if start.checked_add(len).is_none_or(|end| end > parent.len()) {
            return Err(BlockError::Invalid("volume bounds"));
        }
        Ok(Self { parent, start, len })
    }
}
impl BlockSource for Volume<'_> {
    fn len(&self) -> u64 {
        self.len
    }
    fn sector_size(&self) -> u32 {
        self.parent.sector_size()
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), BlockError> {
        self.check(offset, buf.len())?;
        self.parent.read_at(self.start + offset, buf)
    }
}

use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug)]
pub enum BlockError {
    OutOfBounds { offset: u64, len: usize, size: u64 },
    Io(io::Error),
    Invalid(&'static str),
}

impl From<io::Error> for BlockError {
    fn from(e: io::Error) -> Self {
        BlockError::Io(e)
    }
}

/// Contrat minimal : aucune méthode d'écriture n'existe (SAFE-01).
pub trait BlockSource {
    fn len(&self) -> u64;
    fn sector_size(&self) -> u32;
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), BlockError>;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn check(&self, offset: u64, len: usize) -> Result<(), BlockError> {
        match offset.checked_add(len as u64) {
            Some(end) if end <= self.len() => Ok(()),
            _ => Err(BlockError::OutOfBounds {
                offset,
                len,
                size: self.len(),
            }),
        }
    }
}

pub struct ImageSource {
    file: Mutex<File>,
    size: u64,
    sector: u32,
}

impl ImageSource {
    pub fn open(path: &Path, sector: u32) -> Result<Self, BlockError> {
        geometry(sector)?;
        if !path.metadata()?.is_file() {
            return Err(BlockError::Invalid("regular file required"));
        }
        let mut file = File::open(path)?; // File::open = lecture seule
        let size = file.seek(SeekFrom::End(0))?;
        Ok(Self {
            file: Mutex::new(file),
            size,
            sector,
        })
    }
}

impl BlockSource for ImageSource {
    fn len(&self) -> u64 {
        self.size
    }
    fn sector_size(&self) -> u32 {
        self.sector
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), BlockError> {
        self.check(offset, buf.len())?;
        let mut f = self.file.lock().unwrap_or_else(|p| p.into_inner());
        f.seek(SeekFrom::Start(offset))?;
        f.read_exact(buf)?;
        Ok(())
    }
}

/// Source en mémoire, utilisée par les tests de contrat.
pub struct MemSource(pub Vec<u8>, pub u32);

impl BlockSource for MemSource {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn sector_size(&self) -> u32 {
        self.1
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), BlockError> {
        self.check(offset, buf.len())?;
        let o = offset as usize;
        buf.copy_from_slice(&self.0[o..o + buf.len()]);
        Ok(())
    }
}

pub fn le16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
pub fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
pub fn le64(b: &[u8], o: usize) -> u64 {
    le32(b, o) as u64 | (le32(b, o + 4) as u64) << 32
}

/// CRC-32 (polynôme réfléchi 0xEDB88320), commun à GPT et PNG.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}
pub mod files;
