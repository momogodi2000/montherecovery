// SPDX-License-Identifier: GPL-3.0-or-later
//! Lecture bornée des tables MBR et GPT (principale et de secours).
use block_io::{crc32, le32, le64, BlockError, BlockSource};

#[derive(Debug, Clone, PartialEq)]
pub struct Partition {
    pub first_lba: u64,
    pub sectors: u64,
    pub kind: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Anomaly {
    MissingSignature,
    OutOfDisk { index: usize },
    Overlap { a: usize, b: usize },
}

pub fn read_mbr(src: &dyn BlockSource) -> Result<(Vec<Partition>, Vec<Anomaly>), BlockError> {
    let total = src.len() / block_io::geometry(src.sector_size())?;
    let mut s = [0u8; 512];
    src.read_at(0, &mut s)?;
    let mut anomalies = Vec::new();
    if s[510..512] != [0x55, 0xAA] {
        return Ok((vec![], vec![Anomaly::MissingSignature]));
    }

    let mut parts = Vec::new();
    for i in 0..4 {
        let e = &s[446 + i * 16..462 + i * 16];
        if e[4] == 0 {
            continue;
        }
        let p = Partition {
            first_lba: le32(e, 8) as u64,
            sectors: le32(e, 12) as u64,
            kind: e[4],
        };
        if p.first_lba == 0 || p.sectors == 0 || p.first_lba + p.sectors > total {
            anomalies.push(Anomaly::OutOfDisk { index: parts.len() });
        }
        parts.push(p);
    }
    for a in 0..parts.len() {
        for b in a + 1..parts.len() {
            let (x, y) = (&parts[a], &parts[b]);
            if x.first_lba < y.first_lba + y.sectors && y.first_lba < x.first_lba + x.sectors {
                anomalies.push(Anomaly::Overlap { a, b });
            }
        }
    }
    Ok((parts, anomalies))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GptState {
    Valid,
    BadSignature,
    BadHeaderCrc,
    BadBounds,
    BadEntriesCrc,
}

fn gpt_header(
    src: &dyn BlockSource,
    lba: u64,
    entries: Option<&mut Vec<Partition>>,
) -> Result<GptState, BlockError> {
    let ss = block_io::geometry(src.sector_size())?;
    let mut h = vec![0u8; ss as usize];
    let off = lba.saturating_mul(ss);
    src.read_at(off, &mut h)?;
    if &h[0..8] != b"EFI PART" {
        return Ok(GptState::BadSignature);
    }
    let size = le32(&h, 12) as usize;
    if !(92..=h.len()).contains(&size) {
        return Ok(GptState::BadBounds);
    }
    let expected = le32(&h, 16);
    let mut copy = h[..size].to_vec();
    copy[16..20].fill(0);
    if crc32(&copy) != expected {
        return Ok(GptState::BadHeaderCrc);
    }
    let (elba, count, esize) = (le64(&h, 72), le32(&h, 80) as u64, le32(&h, 84) as u64);
    // Limites dures : un en-tête hostile ne doit pas provoquer d'allocation géante.
    if le64(&h, 24) != lba
        || count == 0
        || count > 1024
        || !esize.is_multiple_of(128)
        || !(128..=4096).contains(&esize)
    {
        return Ok(GptState::BadBounds);
    }
    let mut table = vec![0u8; (count * esize) as usize];
    let Some(eoff) = elba.checked_mul(ss) else {
        return Ok(GptState::BadBounds);
    };
    if src.check(eoff, table.len()).is_err() {
        return Ok(GptState::BadBounds);
    }
    src.read_at(eoff, &mut table)?;
    if crc32(&table) != le32(&h, 88) {
        return Ok(GptState::BadEntriesCrc);
    }
    if let Some(out) = entries {
        let last = src.len() / ss - 1;
        let (first_usable, last_usable) = (le64(&h, 40), le64(&h, 48));
        let table_end = elba + (table.len() as u64).div_ceil(ss);
        if first_usable < 2
            || first_usable > last_usable
            || last_usable >= last
            || le64(&h, 32) != if lba == 1 { last } else { 1 }
            || (lba == 1 && (elba < 2 || table_end > first_usable))
            || (lba != 1 && (elba <= last_usable || table_end > last))
        {
            return Ok(GptState::BadBounds);
        }
        for e in table.chunks_exact(esize as usize) {
            if e[..16] == [0; 16] {
                continue;
            }
            let (start, end) = (le64(e, 32), le64(e, 40));
            if start < first_usable || end < start || end > last_usable {
                return Ok(GptState::BadBounds);
            }
            out.push(Partition {
                first_lba: start,
                sectors: end - start + 1,
                kind: 0xee,
            });
        }
        out.sort_by_key(|p| p.first_lba);
        if out
            .windows(2)
            .any(|w| w[0].first_lba + w[0].sectors > w[1].first_lba)
        {
            return Ok(GptState::BadBounds);
        }
    }
    Ok(GptState::Valid)
}

/// Retourne l'état de la table principale et celui de la table de secours.
pub fn check_gpt(src: &dyn BlockSource) -> Result<(GptState, GptState), BlockError> {
    let last = (src.len() / block_io::geometry(src.sector_size())?).saturating_sub(1);
    Ok((gpt_header(src, 1, None)?, gpt_header(src, last, None)?))
}

pub mod lost;
pub mod probe;

/// Validate entry geometry independently of the two header CRC diagnostics.
pub fn volumes(src: &dyn BlockSource) -> Result<Vec<Partition>, BlockError> {
    let ss = block_io::geometry(src.sector_size())?;
    if src.len() / ss >= 3 {
        for lba in [1, src.len() / ss - 1] {
            let mut entries = Vec::new();
            if gpt_header(src, lba, Some(&mut entries))? == GptState::Valid {
                return Ok(entries);
            }
        }
    }
    let (mut parts, issues) = read_mbr(src)?;
    if !issues.is_empty() {
        return Ok(Vec::new());
    }
    parts.retain(|p| !matches!(p.kind, 0xee | 0x05 | 0x0f | 0x85));
    Ok(parts)
}
