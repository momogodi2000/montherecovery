// SPDX-License-Identifier: GPL-3.0-or-later
//! Local UTC journal (D5 p. 7). Events carry codes only; paths are masked by default (RG-19).
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[derive(Debug, Clone)]
pub struct Journal {
    dir: PathBuf,
    mask_paths: bool,
}

/// Keep only what cannot identify a person or a file.
pub fn mask(value: &str) -> String {
    if value.starts_with("disk:") {
        return value.to_owned();
    }
    let extension = Path::new(value)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.len() <= 8 && e.bytes().all(|b| b.is_ascii_alphanumeric()));
    match extension {
        Some(e) => format!("<path>.{e}"),
        None => "<path>".into(),
    }
}

pub fn now_utc() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

impl Journal {
    pub fn open(dir: &Path, mask_paths: bool, keep_days: u32) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let limit = Duration::from_secs(u64::from(keep_days) * 86_400);
        for entry in fs::read_dir(dir)?.flatten() {
            let ours = entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("monthe-") && n.ends_with(".log"));
            let expired = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| {
                SystemTime::now()
                    .duration_since(t)
                    .is_ok_and(|age| age > limit)
            });
            if ours && expired {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(Self {
            dir: dir.to_owned(),
            mask_paths,
        })
    }

    /// The latest event codes, without the subjects, for a support bundle.
    pub fn codes(&self, limit: usize) -> Vec<String> {
        let mut files: Vec<_> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "log"))
            .collect();
        files.sort();
        let mut out = Vec::new();
        for path in files.iter().rev() {
            let text = fs::read_to_string(path).unwrap_or_default();
            for line in text.lines().rev() {
                if out.len() == limit {
                    return out;
                }
                let mut words = line.split(' ');
                if let (Some(time), Some(code)) = (words.next(), words.next()) {
                    out.push(format!("{time} {code}"));
                }
            }
        }
        out
    }

    /// `code` is a fixed identifier; `subject` is an optional path or disk label.
    pub fn record(&self, code: &str, subject: Option<&str>) -> std::io::Result<()> {
        let time = now_utc();
        let day = time.get(..10).unwrap_or("unknown");
        let clean: String = code
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(64)
            .collect();
        let subject = subject.map(|s| {
            let s = if self.mask_paths {
                mask(s)
            } else {
                s.to_owned()
            };
            s.replace(|c: char| c.is_control(), "_")
        });
        let line = match subject {
            Some(s) => format!("{time} {clean} {s}\n"),
            None => format!("{time} {clean}\n"),
        };
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(format!("monthe-{day}.log")))?
            .write_all(line.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_is_utc_and_masks_paths() {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::open(dir.path(), true, 30).unwrap();
        journal
            .record("SCAN_START", Some(r"C:\Users\alice\secret\taxes.img"))
            .unwrap();
        journal.record("X\nFORGED", Some("disk:2")).unwrap();
        let file = dir.path().read_dir().unwrap().next().unwrap().unwrap();
        let text = std::fs::read_to_string(file.path()).unwrap();
        assert!(text.contains("SCAN_START <path>.img") && !text.contains("alice"));
        assert!(text.contains("XFORGED disk:2") && text.lines().count() == 2);
        let codes = journal.codes(5);
        assert!(
            codes.len() == 2
                && !codes.concat().contains("img")
                && !codes.concat().contains("disk:")
        );
        assert!(text
            .lines()
            .all(|l| l.split(' ').next().unwrap().ends_with('Z')));
    }
}
