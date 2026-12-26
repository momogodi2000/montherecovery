// SPDX-License-Identifier: GPL-3.0-or-later
//! UC1, REC-01, STO-11, GEN-03. Read-only diagnosis with one state per volume (D2 p. 6).
use crate::quick;
use block_io::{files::invalid, BlockError, BlockSource, Volume};
use partition::{
    check_gpt, lost,
    probe::{probe, FsKind},
    volumes, GptState,
};
use serde::Serialize;

/// A diagnosis stays quick: lost volumes are only looked for near the start. The
/// quick scan itself looks over the whole medium.
const LOST_WINDOW: u64 = 2 << 30;

/// Listing stops here: enough to prove the metadata is readable without a full inventory.
const SAMPLE: u64 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Readable,
    Incompatible,
    Corrupted,
    Encrypted,
    Failing,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct VolumeReport {
    pub start: u64,
    pub bytes: u64,
    pub format: String,
    pub state: State,
    /// Files seen while checking. `truncated` means there are more.
    pub files: u64,
    pub truncated: bool,
    pub detail: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Diagnosis {
    pub state: State,
    pub table: &'static str,
    pub gpt_primary: Option<String>,
    pub gpt_backup: Option<String>,
    pub volumes: Vec<VolumeReport>,
    pub do_not_format: bool,
    pub advice_fr: &'static str,
    pub advice_en: &'static str,
}

fn inspect(src: &dyn BlockSource, start: u64) -> VolumeReport {
    let mut report = VolumeReport {
        start,
        bytes: src.len(),
        format: "Unknown".into(),
        state: State::Unknown,
        files: 0,
        truncated: false,
        detail: None,
    };
    let kind = match probe(src, 0) {
        Ok(kind) => kind,
        Err(BlockError::Io(_)) => {
            report.state = State::Failing;
            return report;
        }
        Err(_) => return report,
    };
    report.format = format!("{kind:?}");
    report.state = match kind {
        FsKind::Luks | FsKind::BitLocker => State::Encrypted,
        FsKind::Ext2Or3 => State::Incompatible,
        FsKind::Unknown => State::Unknown,
        _ => {
            let (mut files, mut truncated) = (0u64, false);
            let result = quick::list(src, &mut |_| {
                if files == SAMPLE {
                    truncated = true;
                    return Err(invalid("SAMPLE_COMPLETE"));
                }
                files += 1;
                Ok(())
            });
            report.files = files;
            report.truncated = truncated;
            match result {
                Ok(()) => State::Readable,
                Err(_) if truncated => State::Readable,
                Err(BlockError::Io(_)) => State::Failing,
                Err(BlockError::Invalid(why)) => {
                    report.detail = Some(why);
                    if why.to_ascii_lowercase().contains("unsupported") {
                        State::Incompatible
                    } else {
                        State::Corrupted
                    }
                }
                Err(BlockError::OutOfBounds { .. }) => {
                    report.detail = Some("OUT_OF_BOUNDS");
                    State::Corrupted
                }
            }
        }
    };
    report
}

/// The most urgent finding wins, so that a healthy volume never hides a failing one.
fn overall(volumes: &[VolumeReport]) -> State {
    [
        State::Failing,
        State::Encrypted,
        State::Corrupted,
        State::Incompatible,
        State::Readable,
    ]
    .into_iter()
    .find(|s| volumes.iter().any(|v| v.state == *s))
    .unwrap_or(State::Unknown)
}

fn advice(state: State) -> (&'static str, &'static str) {
    match state {
        State::Readable => (
            "Ne formatez pas ce support. Les fichiers ont été lus ici et peuvent être exportés.",
            "Do not format this drive. Its files were read here and can be exported.",
        ),
        State::Incompatible => (
            "Ne formatez pas ce support. Le format est reconnu mais pas entièrement pris en charge.",
            "Do not format this drive. The format is recognised but not fully supported.",
        ),
        State::Corrupted => (
            "Ne formatez pas ce support. Des structures sont incohérentes : créez une image, puis lancez l’analyse profonde.",
            "Do not format this drive. Structures are inconsistent: create an image, then run a deep scan.",
        ),
        State::Encrypted => (
            "Volume chiffré : une clé légitime est nécessaire. Ne pas formater.",
            "Encrypted volume: a legitimate key is required. Do not format.",
        ),
        State::Failing => (
            "Erreurs de lecture. Limitez l’usage, créez une image ; en cas de bruit mécanique, arrêtez.",
            "Read errors. Limit use and create an image; if you hear mechanical noise, stop.",
        ),
        State::Unknown => (
            "Format non détecté. Cela ne prouve pas une panne. Ne formatez pas si vous voulez conserver les données.",
            "No format detected. This does not prove a fault. Do not format if you want to keep the data.",
        ),
    }
}

pub fn diagnose(src: &dyn BlockSource) -> Result<Diagnosis, BlockError> {
    let ss = u64::from(src.sector_size());
    let mut gpt = (None, None);
    let mut table = "none";
    let mut reports = Vec::new();
    let direct = inspect(src, 0);
    if direct.format != "Unknown" || direct.state == State::Failing {
        reports.push(direct);
    } else {
        if src.len() / ss >= 3 {
            let (primary, backup) = check_gpt(src)?;
            if primary == GptState::Valid {
                table = "gpt";
            } else if backup == GptState::Valid {
                table = "gpt_backup";
            }
            if primary != GptState::BadSignature || backup != GptState::BadSignature {
                gpt = (Some(format!("{primary:?}")), Some(format!("{backup:?}")));
            }
        }
        let parts = volumes(src)?;
        if table == "none" && !parts.is_empty() {
            table = "mbr";
        }
        for p in parts {
            let start = p.first_lba * ss;
            let volume = Volume::new(src, start, p.sectors * ss)?;
            reports.push(inspect(&volume, start));
        }
        if reports.is_empty() {
            for l in lost::search(src, LOST_WINDOW)? {
                table = "lost";
                let volume = Volume::new(src, l.start, l.bytes)?;
                reports.push(inspect(&volume, l.start));
            }
        }
    }
    let state = overall(&reports);
    let (advice_fr, advice_en) = advice(state);
    Ok(Diagnosis {
        state,
        table,
        gpt_primary: gpt.0,
        gpt_backup: gpt.1,
        volumes: reports,
        do_not_format: true,
        advice_fr,
        advice_en,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use block_io::MemSource;

    fn state_of(data: Vec<u8>) -> (State, &'static str) {
        let d = diagnose(&MemSource(data, 512)).unwrap();
        (d.state, d.table)
    }

    #[test]
    fn blank_media_is_unknown_not_corrupted() {
        assert_eq!(state_of(vec![0; 1 << 20]), (State::Unknown, "none"));
    }

    #[test]
    fn luks_is_reported_as_encrypted() {
        let mut data = vec![0; 1 << 20];
        data[..6].copy_from_slice(b"LUKS\xBA\xBE");
        assert_eq!(state_of(data).0, State::Encrypted);
    }

    #[test]
    fn recognised_but_unreadable_volume_is_not_called_healthy() {
        let mut data = vec![0; 1 << 20];
        data[3..11].copy_from_slice(b"NTFS    ");
        data[510..512].copy_from_slice(&[0x55, 0xAA]);
        let d = diagnose(&MemSource(data, 512)).unwrap();
        assert_eq!(d.state, State::Corrupted);
        assert!(d.do_not_format && d.volumes[0].detail.is_some());
    }

    #[test]
    fn ext2_is_incompatible() {
        let mut data = vec![0; 1 << 20];
        data[1024 + 56..1024 + 58].copy_from_slice(&0xEF53u16.to_le_bytes());
        assert_eq!(state_of(data).0, State::Incompatible);
    }
}
