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
    /// What the person saw when confirming. A different medium is refused.
    #[serde(default)]
    pub expect: Option<Expected>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expected {
    pub model: String,
    pub serial: Option<String>,
    pub bytes: u64,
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
        if self.expect.as_ref().is_some_and(|e| {
            e.model != opened.identity.model
                || e.serial != opened.identity.serial
                || e.bytes != opened.identity.size
        }) {
            return Err("IDENTITY_CHANGED");
        }
        if let Some(code) = refusals(&opened.identity, &opened.hazards).first() {
            return Err(code);
        }
        Ok(opened)
    }
}

/// A quick format takes seconds; large or slow media a few minutes. Past this the
/// formatter is stopped, so that nothing waits forever.
#[cfg(feature = "device-format")]
pub(crate) const FORMAT_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);

/// Waits for the formatter, and kills it after `limit`.
#[cfg(feature = "device-format")]
pub(crate) fn finish(
    command: &mut std::process::Command,
    limit: std::time::Duration,
) -> Result<(), &'static str> {
    use std::process::Stdio;
    let mut child = command
        // A question from the formatter gets end of file, never a silent wait.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "FORMAT_FAILED")?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return status.success().then_some(()).ok_or("FORMAT_FAILED");
            }
            Ok(None) if start.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                // Not `wait`: a process blocked in the driver cannot be reaped.
                let _ = child.try_wait();
                return Err("FORMAT_TIMEOUT");
            }
        }
    }
}

#[cfg(all(test, feature = "device-format"))]
#[test]
fn a_formatter_that_hangs_is_stopped() {
    if std::env::var_os("MONTHE_TEST_HANG").is_some() {
        std::thread::sleep(std::time::Duration::from_secs(20));
        return;
    }
    // This test program, run again, stands in for a formatter.
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "format::a_formatter_that_hangs_is_stopped"])
        .env("MONTHE_TEST_HANG", "1");
    let start = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(200);
    assert_eq!(finish(&mut command, limit), Err("FORMAT_TIMEOUT"));
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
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
            expect: None,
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

/// The OS formatter by absolute path with a fixed argument list. No shell, and the
/// only caller-controlled argument is the validated label.
#[cfg(all(feature = "device-format", target_os = "linux"))]
fn formatter(fs: Filesystem, label: &str) -> std::io::Result<std::process::Command> {
    use std::process::Command;
    let mut cmd = match fs {
        Filesystem::Fat32 => {
            let mut c = Command::new("/usr/sbin/mkfs.fat");
            // -I allows a whole device without a partition table.
            c.args(["-I", "-F", "32", "-n", label]);
            c
        }
        Filesystem::Exfat => {
            let mut c = Command::new("/usr/sbin/mkfs.exfat");
            c.args(["-L", label]);
            c
        }
        Filesystem::Ext4 => {
            let mut c = Command::new("/usr/sbin/mkfs.ext4");
            c.args(["-F", "-q", "-L", label]);
            c
        }
        Filesystem::Ntfs => return Err(std::io::ErrorKind::Unsupported.into()),
    };
    cmd.env_clear();
    Ok(cmd)
}

/// Writes a new file system on a whole Linux block device named by the inventory.
/// The caller has already applied the refusals and re-read the identity. The
/// formatter itself refuses a mounted device. NOT validated on real hardware.
#[cfg(all(feature = "device-format", target_os = "linux"))]
pub(crate) fn format_block_device(
    id: &str,
    fs: Filesystem,
    label: &str,
) -> Result<(), &'static str> {
    use std::os::unix::fs::FileTypeExt;
    if id.is_empty() || id.len() > 32 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("INVALID_TARGET");
    }
    let path = format!("/dev/{id}");
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_block_device()) {
        return Err("INVALID_TARGET");
    }
    let mut command = formatter(fs, label).map_err(|_| "UNSUPPORTED_FEATURE")?;
    finish(command.arg(&path), FORMAT_LIMIT)?;
    std::fs::File::open(&path)
        .and_then(|f| f.sync_all())
        .map_err(|_| "FORMAT_FAILED")
}

/// Format only a newly allocated temporary laboratory image. A caller cannot
/// choose a device name or an existing file.
#[cfg(all(feature = "device-format", target_os = "linux"))]
pub fn laboratory_format(
    fs: Filesystem,
    label: &str,
    phrase: &str,
) -> std::io::Result<tempfile::NamedTempFile> {
    use std::{
        io::{Error, ErrorKind},
        process::Stdio,
    };
    let plan = Format {
        filesystem: fs,
        label: label.into(),
        target: "synthetic".into(),
        expect: None,
    };
    plan.validate()
        .map_err(|e| Error::new(ErrorKind::InvalidInput, e))?;
    if plan.phrase() != phrase {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let file = tempfile::NamedTempFile::new()?;
    file.as_file().set_len(128 << 20)?;
    file.as_file().try_lock().map_err(Error::other)?;
    // Pin the actual anonymous file description across exec via standard input.
    let outcome = formatter(fs, label)?
        .arg("/proc/self/fd/0")
        .stdin(Stdio::from(file.as_file().try_clone()?))
        .status()?;
    if !outcome.success() {
        return Err(Error::other("FORMAT_FAILED"));
    }
    file.as_file().sync_all()?;
    Ok(file)
}

/// Run by fixtures/virtual_write.sh on a loop device that the script has just created.
#[cfg(all(
    test,
    feature = "device-format",
    feature = "device-write",
    target_os = "linux"
))]
#[test]
#[ignore = "needs a disposable loop device in MONTHE_TEST_LOOP"]
fn format_a_new_loop_device() {
    use std::os::unix::fs::FileExt;
    let path = std::env::var("MONTHE_TEST_LOOP").unwrap();
    let id = path.strip_prefix("/dev/").unwrap();
    assert!(id.starts_with("loop") && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true"));
    for (fs, pos, magic) in [
        (Filesystem::Fat32, 82, b"FAT32".as_slice()),
        (Filesystem::Exfat, 3, b"EXFAT"),
        (Filesystem::Ext4, 1080, b"\x53\xef"),
    ] {
        format_block_device(id, fs, "LAB").unwrap();
        let mut block = vec![0; magic.len()];
        std::fs::File::open(&path)
            .unwrap()
            .read_exact_at(&mut block, pos)
            .unwrap();
        assert_eq!(block, magic);
    }
    assert_eq!(
        format_block_device("../etc", Filesystem::Ext4, "LAB"),
        Err("INVALID_TARGET")
    );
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
