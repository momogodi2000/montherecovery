// SPDX-License-Identifier: GPL-3.0-or-later
//! Formatting of removable media, and nothing else. Every refusal is applied here, in
//! the elevated process, whatever the application already checked. NOT validated on
//! real hardware.
use crate::{
    disk::{ambiguous, find, identify},
    format::{Expected, Filesystem, Format},
    Backend, Opened, Session, MAX_MESSAGE,
};
use block_io::inventory::Disk;
use monthe_ipc::{Envelope, Sequence, MAX_REPLY};
use sanitize::{
    engine::{Hazards, Target},
    Identity,
};
use serde_json::{json, Value};
use std::{
    io::{Error, ErrorKind, Read, Write},
    path::Path,
};

/// The buses of media that people unplug. A USB hard disk is one of them.
fn removable_bus(bus: &str) -> bool {
    ["usb", "sd", "mmc"]
        .iter()
        .any(|b| bus.eq_ignore_ascii_case(b))
        // Virtual disks only exist for the tests of this crate.
        || cfg!(test) && bus == "Virtual"
}

/// The volumes of a disk that a person knows by a letter or a folder.
fn mounts(disk: &Disk) -> impl Iterator<Item = &str> {
    disk.volumes
        .iter()
        .flat_map(|v| &v.mounts)
        .map(String::as_str)
        .filter(|m| !m.starts_with(r"\\?\"))
}

/// The single drive letter Windows formats, with the size of its volume.
fn letter(disk: &Disk) -> Result<(String, u64), &'static str> {
    let lettered: Vec<_> = disk
        .volumes
        .iter()
        .filter_map(|v| {
            v.mounts.iter().find_map(|m| {
                let m = m.strip_suffix('\\').unwrap_or(m);
                let mut chars = m.chars();
                (chars.next()?.is_ascii_uppercase()
                    && chars.next() == Some(':')
                    && chars.next().is_none())
                .then(|| (m.to_owned(), v.bytes))
            })
        })
        .collect();
    match lettered.as_slice() {
        [] => Err("NO_DRIVE_LETTER"),
        [one] => Ok(one.clone()),
        _ => Err("SEVERAL_VOLUMES"),
    }
}

/// Why this medium must not be formatted, or nothing. `program` is the running
/// executable: the medium that holds it is never formatted.
pub fn refusal(disk: &Disk, all: &[Disk], program: &Path) -> Option<&'static str> {
    if !removable_bus(&disk.bus) {
        return Some("NOT_REMOVABLE");
    }
    if disk.system || mounts(disk).any(|m| m == "[SWAP]") {
        return Some("SYSTEM_DISK");
    }
    if disk.read_only {
        return Some("WRITE_PROTECTED");
    }
    if mounts(disk).any(|m| m.len() > 1 && program.starts_with(m)) {
        return Some("DISK_IN_USE");
    }
    if ambiguous(disk, all) {
        return Some("IDENTITY_AMBIGUOUS");
    }
    if cfg!(windows) {
        letter(disk).err()
    } else {
        // mkfs refuses a mounted volume; say it before asking for a password.
        mounts(disk).next().is_some().then_some("VOLUME_MOUNTED")
    }
}

/// Reads and identifies only; this target can never be written through.
struct Watched {
    id: String,
}
impl Target for Watched {
    fn identity(&mut self) -> std::io::Result<Identity> {
        identify(&find(&self.id)?.0)
    }
    fn lock(&mut self) -> std::io::Result<()> {
        Err(Error::from(ErrorKind::Unsupported))
    }
    fn write_at(&mut self, _: u64, _: &[u8]) -> std::io::Result<()> {
        Err(Error::from(ErrorKind::Unsupported))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(Error::from(ErrorKind::Unsupported))
    }
    fn read_at(&mut self, _: u64, _: &mut [u8]) -> std::io::Result<()> {
        Err(Error::from(ErrorKind::Unsupported))
    }
}

/// The only backend that formats.
pub struct Removable;

impl Removable {
    fn checked(&self, name: &str) -> Result<Disk, &'static str> {
        let id = name.strip_prefix("disk:").ok_or("INVALID_TARGET")?;
        let (disk, all) = find(id).map_err(|_| "DEVICE_GONE")?;
        let program = std::env::current_exe().map_err(|_| "DISK_IN_USE")?;
        match refusal(&disk, &all, &program) {
            Some(code) => Err(code),
            None => Ok(disk),
        }
    }
}

impl Backend for Removable {
    fn open(&mut self, name: &str) -> Result<Opened, &'static str> {
        let disk = self.checked(name)?;
        let identity = identify(&disk).map_err(|_| "ACCESS_DENIED")?;
        Ok(Opened {
            target: Box::new(Watched { id: disk.id }),
            identity,
            // Each hazard was refused by `checked` above.
            hazards: Hazards {
                system: false,
                mounted: false,
                read_only: false,
                in_use: false,
                ambiguous: false,
            },
            writable: true,
        })
    }
    fn formats(&self) -> bool {
        cfg!(any(windows, target_os = "linux"))
    }
    fn format(&mut self, request: &Format) -> Result<(), &'static str> {
        let disk = self.checked(&request.target)?;
        write_filesystem(&disk, request.filesystem, &request.label)
    }
}

#[cfg(windows)]
fn write_filesystem(disk: &Disk, fs: Filesystem, label: &str) -> Result<(), &'static str> {
    use std::{os::windows::process::CommandExt, process::Command};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let (drive, bytes) = letter(disk)?;
    let name = match fs {
        Filesystem::Fat32 if bytes > 32 << 30 => return Err("FAT32_TOO_LARGE"),
        Filesystem::Fat32 => "FAT32",
        Filesystem::Exfat => "exFAT",
        Filesystem::Ntfs => "NTFS",
        Filesystem::Ext4 => return Err("UNSUPPORTED_FEATURE"),
    };
    let system = monthe_platform::system_directory().ok_or("FORMAT_FAILED")?;
    // Say "another program is using it" instead of a formatter that fails without a word.
    // Nothing is forced: the person closes the program and tries again.
    if monthe_platform::volume_in_use(&drive).map_err(|_| "ACCESS_DENIED")? {
        return Err("DEVICE_BUSY");
    }
    let mut command = Command::new(system.join("format.com"));
    command
        .arg(drive)
        .arg(format!("/FS:{name}"))
        .arg(format!("/V:{label}"))
        .args(["/Q", "/Y"])
        .creation_flags(CREATE_NO_WINDOW);
    crate::format::finish(&mut command, crate::format::FORMAT_LIMIT)
}

#[cfg(target_os = "linux")]
fn write_filesystem(disk: &Disk, fs: Filesystem, label: &str) -> Result<(), &'static str> {
    crate::format::format_block_device(&disk.id, fs, label)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn write_filesystem(_: &Disk, _: Filesystem, _: &str) -> Result<(), &'static str> {
    Err("UNSUPPORTED_FEATURE")
}

/// The elevated side: format requests only. There is no erase command here.
fn serve<B: Backend>(session: &mut Session<B>, io: &mut (impl Read + Write)) {
    let mut sequence = Sequence::default();
    while let Ok(message) = monthe_ipc::receive::<Envelope<String>>(io, MAX_MESSAGE) {
        let seq = message.seq;
        let allowed = matches!(
            message.cmd.as_str(),
            "format" | "confirm_format" | "execute"
        );
        let response = match sequence.accept(message.v, seq) {
            Ok(()) if allowed => {
                let line = json!({"v":1,"id":seq,"cmd":message.cmd,"params":message.params});
                session.handle(&line.to_string(), &mut |_, _| true)
            }
            _ => json!({"ok":false,"error":{"code":"BAD_REQUEST"}}),
        };
        let mut reply = response;
        reply["seq"] = seq.into();
        if monthe_ipc::send(io, &reply, MAX_REPLY).is_err() {
            break;
        }
    }
}

/// The elevated process: connect back to the desktop and serve it until it leaves.
pub fn run() -> std::process::ExitCode {
    let Ok(mut peer) = monthe_platform::channel::connect_formatter() else {
        return std::process::ExitCode::FAILURE;
    };
    serve(&mut Session::new(Removable), &mut peer);
    std::process::ExitCode::SUCCESS
}

/// The desktop side: one confirmed format, from the plan to the result.
pub fn request(
    io: &mut (impl Read + Write),
    disk: &str,
    filesystem: Filesystem,
    label: &str,
    expect: Expected,
    phrase: &str,
) -> Result<(), String> {
    let mut seq = 0u64;
    let mut call = |cmd: &str, params: Value| -> Result<Value, String> {
        seq += 1;
        let message = Envelope {
            v: 1,
            seq,
            cmd: cmd.to_owned(),
            params,
        };
        monthe_ipc::send(io, &message, MAX_MESSAGE).map_err(|_| "DEVICE_GONE")?;
        let mut reply: Value = monthe_ipc::receive(io, MAX_REPLY).map_err(|_| "DEVICE_GONE")?;
        if reply["ok"] != true || reply["seq"] != seq {
            return Err(reply["error"]["code"]
                .as_str()
                .unwrap_or("FORMAT_FAILED")
                .to_owned());
        }
        Ok(reply["data"].take())
    };
    let request = Format {
        target: format!("disk:{disk}"),
        filesystem,
        label: label.to_owned(),
        expect: Some(expect),
    };
    let params = serde_json::to_value(&request).map_err(|_| "BAD_REQUEST")?;
    let plan = call("format", params)?;
    let token = call(
        "confirm_format",
        json!({"plan_id":plan["plan_id"],"phrase":phrase}),
    )?;
    let done = call("execute", json!({"token":token["token"]}))?;
    // A simulation must never be reported as a formatted medium.
    if done["event"] != "FORMATTED" {
        return Err("FORMAT_FAILED".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
