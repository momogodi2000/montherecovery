// SPDX-License-Identifier: GPL-3.0-or-later
//! EFF-01. Never accept executable names or argument strings from the UI.
use crate::{Backend, Opened};
use sanitize::engine::refusals;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filesystem {
    Fat32,
    Exfat,
    Ntfs,
    Ext4,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Format {
    pub target: String,
    pub filesystem: Filesystem,
    pub label: String,
}
impl Format {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.target.is_empty()
            || self.target.len() > 1024
            || self.target.chars().any(char::is_control)
        {
            return Err("INVALID_TARGET");
        }
        if self.label.is_empty()
            || self.label.len() > 11
            || !self.label.bytes().enumerate().all(|(i, b)| {
                b.is_ascii_uppercase() || b.is_ascii_digit() || i > 0 && matches!(b, b'_' | b'-')
            })
        {
            return Err("INVALID_LABEL");
        }
        if !matches!(self.filesystem, Filesystem::Exfat | Filesystem::Fat32)
            && !(cfg!(windows) && self.filesystem == Filesystem::Ntfs)
            && !(cfg!(target_os = "linux") && self.filesystem == Filesystem::Ext4)
        {
            return Err("UNSUPPORTED_FEATURE");
        }
        Ok(())
    }
    pub fn phrase(&self) -> String {
        format!("FORMATER {}", self.label)
    }
    pub fn check(&self, backend: &mut impl Backend) -> Result<Opened, &'static str> {
        self.validate()?;
        let opened = backend.open(&self.target)?;
        if let Some(code) = refusals(&opened.identity, &opened.hazards).first() {
            return Err(code);
        }
        Ok(opened)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_shell_characters_and_wrong_platform() {
        let mut req = Format {
            target: "lab".into(),
            filesystem: Filesystem::Fat32,
            label: "SAFE_1".into(),
        };
        assert_eq!(req.phrase(), "FORMATER SAFE_1");
        req.validate().unwrap();
        for label in [
            "",
            "-FLAG",
            "A;B",
            "TRAIL ",
            "../",
            "VOLUME_LABEL_TOO_LONG",
            "A\nB",
            "A&B",
            "A/B",
            "%PATH%",
        ] {
            req.label = label.into();
            assert_eq!(req.validate(), Err("INVALID_LABEL"));
        }
        req.label = "DATA".into();
        req.filesystem = if cfg!(windows) {
            Filesystem::Ext4
        } else {
            Filesystem::Ntfs
        };
        assert_eq!(req.validate(), Err("UNSUPPORTED_FEATURE"));
    }
}

/// Format only a newly allocated temporary laboratory image. A caller cannot
/// choose a device name or an existing file. No physical formatter is exported.
#[cfg(all(feature = "device-format", target_os = "linux"))]
pub fn laboratory_format(
    fs: Filesystem,
    label: &str,
    phrase: &str,
) -> std::io::Result<tempfile::NamedTempFile> {
    use std::{
        io::{Error, ErrorKind},
        process::{Command, Stdio},
    };
    let plan = Format {
        filesystem: fs,
        label: label.into(),
        target: "synthetic".into(),
    };
    plan.validate()
        .map_err(|e| Error::new(ErrorKind::InvalidInput, e))?;
    if plan.phrase() != phrase {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let file = tempfile::NamedTempFile::new()?;
    file.as_file().set_len(128 << 20)?;
    file.as_file().try_lock().map_err(Error::other)?;
    let mut cmd = match fs {
        Filesystem::Fat32 => {
            let mut c = Command::new("/usr/sbin/mkfs.fat");
            c.args(["-F", "32", "-n", label]);
            c
        }
        Filesystem::Exfat => {
            let mut c = Command::new("/usr/sbin/mkfs.exfat");
            c.args(["-L", label]);
            c
        }
        Filesystem::Ext4 => {
            let mut c = Command::new("/usr/sbin/mkfs.ext4");
            c.args(["-q", "-L", label]);
            c
        }
        Filesystem::Ntfs => return Err(ErrorKind::Unsupported.into()),
    };
    // Pin the actual anonymous file description across exec via standard input.
    let outcome = cmd
        .arg("/proc/self/fd/0")
        .env_clear()
        .stdin(Stdio::from(file.as_file().try_clone()?))
        .status()?;
    if !outcome.success() {
        return Err(Error::other("FORMAT_FAILED"));
    }
    file.as_file().sync_all()?;
    Ok(file)
}

#[cfg(all(test, feature = "device-format", target_os = "linux"))]
#[test]
fn format_disposable_filesystems() {
    use std::os::unix::fs::FileExt;
    for (fs, pos, magic) in [
        (Filesystem::Fat32, 82, b"FAT32".as_slice()),
        (Filesystem::Exfat, 3, b"EXFAT"),
        (Filesystem::Ext4, 1080, b"\x53\xef"),
    ] {
        assert!(laboratory_format(fs, "LAB", "wrong").is_err());
        let file = laboratory_format(fs, "LAB", "FORMATER LAB").unwrap();
        let mut block = vec![0; magic.len()];
        file.as_file().read_exact_at(&mut block, pos).unwrap();
        assert_eq!(block, magic);
    }
}
