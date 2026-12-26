// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared read-only mapping from logical file offsets to validated source ranges.
use crate::{BlockError, BlockSource};
use serde::Serialize;
pub type Result<T> = std::result::Result<T, BlockError>;
pub fn invalid(s: &'static str) -> BlockError {
    BlockError::Invalid(s)
}
#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct Extent {
    pub offset: u64,
    pub bytes: u64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub modified: Option<String>,
    pub deleted: bool,
    pub extents: Vec<Extent>,
    pub status: &'static str,
    pub reason: &'static str,
}
pub struct FileView<'a> {
    source: &'a dyn BlockSource,
    entry: &'a Entry,
}
impl Entry {
    pub fn view<'a>(&'a self, source: &'a dyn BlockSource) -> Result<FileView<'a>> {
        let mut sum = 0u64;
        for e in &self.extents {
            if e.offset
                .checked_add(e.bytes)
                .is_none_or(|end| end > source.len())
            {
                return Err(invalid("extent outside source"));
            }
            sum = sum
                .checked_add(e.bytes)
                .ok_or(invalid("file size overflow"))?;
        }
        if sum != self.size {
            return Err(invalid("missing file data"));
        }
        Ok(FileView {
            source,
            entry: self,
        })
    }
}
impl BlockSource for FileView<'_> {
    fn sector_size(&self) -> u32 {
        self.source.sector_size()
    }
    fn len(&self) -> u64 {
        self.entry.size
    }
    fn read_at(&self, mut offset: u64, mut buf: &mut [u8]) -> Result<()> {
        self.check(offset, buf.len())?;
        for e in &self.entry.extents {
            if buf.is_empty() {
                break;
            }
            if offset >= e.bytes {
                offset -= e.bytes;
                continue;
            }
            let n = (e.bytes - offset).min(buf.len() as u64) as usize;
            self.source.read_at(e.offset + offset, &mut buf[..n])?;
            buf = &mut buf[n..];
            offset = 0;
        }
        if buf.is_empty() {
            Ok(())
        } else {
            Err(invalid("short extent list"))
        }
    }
}
pub fn dos_time(date: u16, time: u16) -> Option<String> {
    let (year, month, day, hour, min, sec) = (
        1980 + (date >> 9),
        (date >> 5) & 15,
        date & 31,
        time >> 11,
        (time >> 5) & 63,
        (time & 31) * 2,
    );
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour >= 24
        || min >= 60
        || sec >= 60
    {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}"
    ))
}

pub fn utc(seconds: i64) -> Option<String> {
    time::OffsetDateTime::from_unix_timestamp(seconds)
        .ok()?
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

/// Merges the clusters reported free into byte ranges. `first` is the offset of cluster zero.
pub fn free_runs(
    count: u64,
    cluster: u64,
    first: u64,
    mut free: impl FnMut(u64) -> Result<bool>,
) -> Result<Vec<Extent>> {
    let mut out: Vec<Extent> = vec![];
    for n in 0..count {
        if !free(n)? {
            continue;
        }
        let offset = first + n * cluster;
        match out.last_mut().filter(|e| e.offset + e.bytes == offset) {
            Some(last) => last.bytes += cluster,
            None => out.push(Extent {
                offset,
                bytes: cluster,
            }),
        }
        if out.len() > 4_000_000 {
            return Err(invalid("free space too fragmented"));
        }
    }
    Ok(out)
}
