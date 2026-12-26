// SPDX-License-Identifier: GPL-3.0-or-later
//! Sondage des systèmes de fichiers : identifie sans jamais écrire.
use block_io::{le16, le32, BlockError, BlockSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsKind {
    Fat32,
    ExFat,
    Ntfs,
    /// Famille ext avec extents activés.
    Ext4,
    /// Famille ext sans extents : ext2 ou ext3.
    Ext2Or3,
    Luks,
    BitLocker,
    Unknown,
}

pub fn probe(src: &dyn BlockSource, base: u64) -> Result<FsKind, BlockError> {
    let mut b = [0u8; 512];
    src.read_at(base, &mut b)?;
    if &b[0..6] == b"LUKS\xBA\xBE" {
        return Ok(FsKind::Luks);
    }
    let signed = b[510..512] == [0x55, 0xAA];
    match &b[3..11] {
        b"-FVE-FS-" => return Ok(FsKind::BitLocker),
        b"EXFAT   " if signed => return Ok(FsKind::ExFat),
        b"NTFS    " if signed => return Ok(FsKind::Ntfs),
        _ => {}
    }
    let bps = le16(&b, 11);
    let spc = b[13];
    let fat32 = signed
        && matches!(bps, 512 | 1024 | 2048 | 4096)
        && spc.is_power_of_two()
        && le16(&b, 17) == 0 // pas de racine fixe
        && le16(&b, 22) == 0 // taille FAT16 nulle
        && le32(&b, 36) != 0; // taille FAT32
    if fat32 {
        return Ok(FsKind::Fat32);
    }
    // Superbloc ext : 1024 octets après le début du volume, magique 0xEF53.
    let mut sb = [0u8; 1024];
    let Some(off) = base.checked_add(1024) else {
        return Ok(FsKind::Unknown);
    };
    if src.check(off, sb.len()).is_ok() {
        src.read_at(off, &mut sb)?;
        if le16(&sb, 56) == 0xEF53 {
            let extents = le32(&sb, 96) & 0x40 != 0;
            return Ok(if extents {
                FsKind::Ext4
            } else {
                FsKind::Ext2Or3
            });
        }
    }
    Ok(FsKind::Unknown)
}

/// Message destiné à l'utilisateur novice (STO-11).
pub fn advice(kind: FsKind) -> &'static str {
    match kind {
        FsKind::Ext4 | FsKind::Ext2Or3 => {
            "Volume Linux détecté. Ne pas formater. Intégrité à vérifier avant export."
        }
        FsKind::Luks | FsKind::BitLocker => "Volume chiffré : une clé légitime est nécessaire.",
        FsKind::Unknown => {
            "Format non reconnu. Ne pas formater si vous souhaitez conserver les données."
        }
        _ => "Système de fichiers reconnu.",
    }
}
