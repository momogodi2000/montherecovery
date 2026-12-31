// SPDX-License-Identifier: GPL-3.0-or-later
//! Two questions about a volume, asked directly to the system: which physical disk
//! holds a path, and can a volume be locked. No child process, no elevation for the first.
use std::{
    fs::{File, OpenOptions},
    io::{Error, ErrorKind, Result},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    time::Duration,
};
use windows_sys::Win32::{
    Storage::FileSystem::{GetVolumeNameForVolumeMountPointW, GetVolumePathNameW},
    System::{
        Ioctl::{
            PropertyStandardQuery, StorageDeviceProperty, FSCTL_LOCK_VOLUME, FSCTL_UNLOCK_VOLUME,
            IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY,
        },
        IO::DeviceIoControl,
    },
};

/// Not exported by windows-sys under this feature set (winioctl.h).
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

/// One control code with a fixed input and output buffer. Returns the bytes written.
fn control(file: &File, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    let mut written = 0;
    // SAFETY: both buffers are live for the call and their exact lengths are passed.
    // The handle is owned by `file` and the call is synchronous.
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            code,
            input.as_ptr().cast(),
            input.len() as u32,
            output.as_mut_ptr().cast(),
            output.len() as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(Error::last_os_error());
    }
    Ok(written as usize)
}

/// The volume GUID path of the volume holding `path`, without the final backslash.
fn volume_of(path: &Path) -> Result<String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut mount = vec![0u16; 32768];
    // SAFETY: the input is NUL terminated and the output length is the buffer's.
    if unsafe { GetVolumePathNameW(wide.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) } == 0 {
        return Err(Error::last_os_error());
    }
    let mut name = [0u16; 64];
    // SAFETY: the mount point was just written NUL terminated by the system.
    if unsafe {
        GetVolumeNameForVolumeMountPointW(mount.as_ptr(), name.as_mut_ptr(), name.len() as u32)
    } == 0
    {
        return Err(Error::last_os_error());
    }
    let n = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    Ok(String::from_utf16_lossy(&name[..n])
        .trim_end_matches('\\')
        .to_owned())
}

/// The number and bus of the one physical disk that holds `path`. Network shares,
/// volumes spread over several disks and anything unclear are errors.
pub fn physical_disk(path: &Path) -> Result<(u32, &'static str)> {
    // No access rights asked: enough for these queries, and it touches nothing.
    let volume = OpenOptions::new().access_mode(0).open(volume_of(path)?)?;
    let mut extents = [0u8; 256];
    let n = control(
        &volume,
        IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
        &[],
        &mut extents,
    )?;
    // VOLUME_DISK_EXTENTS: a count, padding, then 24-byte extents starting with the number.
    if n < 32 || u32::from_le_bytes(extents[..4].try_into().unwrap_or_default()) != 1 {
        return Err(Error::from(ErrorKind::Unsupported));
    }
    let number = u32::from_le_bytes(extents[8..12].try_into().unwrap_or_default());
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut input = [0u8; std::mem::size_of::<STORAGE_PROPERTY_QUERY>()];
    input[..4].copy_from_slice(&query.PropertyId.to_le_bytes());
    input[4..8].copy_from_slice(&query.QueryType.to_le_bytes());
    let mut output = [0u8; 1024];
    let n = control(&volume, IOCTL_STORAGE_QUERY_PROPERTY, &input, &mut output)?;
    if n < 32 {
        return Err(Error::from(ErrorKind::Unsupported));
    }
    // STORAGE_DEVICE_DESCRIPTOR.BusType is at offset 28.
    let bus = match u32::from_le_bytes(output[28..32].try_into().unwrap_or_default()) {
        3 => "ATA",
        7 => "USB",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        17 => "NVMe",
        _ => "Other",
    };
    Ok((number, bus))
}

fn letter_path(drive: &str) -> Result<String> {
    let b = drive.as_bytes();
    if b.len() != 2 || !b[0].is_ascii_uppercase() || b[1] != b':' {
        return Err(Error::from(ErrorKind::InvalidInput));
    }
    Ok(format!(r"\\.\{drive}"))
}

/// Whether another program holds the volume `X:` open. Locks it for an instant and
/// releases it at once; nothing is written or dismounted. Needs elevation: only the
/// formatting assistant calls this, right before the formatter, on the medium the
/// person has just confirmed.
pub fn volume_in_use(drive: &str) -> Result<bool> {
    let volume = OpenOptions::new()
        .read(true)
        .write(true)
        .open(letter_path(drive)?)?;
    // Programs such as antivirus scanners let go after a moment.
    for attempt in 0..20 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(250));
        }
        if control(&volume, FSCTL_LOCK_VOLUME, &[], &mut []).is_ok() {
            let _ = control(&volume, FSCTL_UNLOCK_VOLUME, &[], &mut []);
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_drive_letter_is_accepted() {
        for bad in ["", "c:", "C:\\", r"\\.\PhysicalDrive0", "CC:", "1:"] {
            assert!(letter_path(bad).is_err(), "{bad}");
        }
        assert_eq!(letter_path("E:").unwrap(), r"\\.\E:");
    }

    /// Read-only queries about the volume holding the temporary folder.
    #[test]
    fn the_temporary_folder_is_on_a_disk() {
        let (_, bus) = physical_disk(&std::env::temp_dir()).unwrap();
        assert!(!bus.is_empty());
        assert!(physical_disk(Path::new(r"\\localhost\nowhere\x")).is_err());
    }
}
