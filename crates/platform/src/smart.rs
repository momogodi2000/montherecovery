// SPDX-License-Identifier: GPL-3.0-or-later
//! Drive health counters, read only. Asking needs administrator rights, so only the
//! elevated reader calls [`smart`]. Answers come from the drive: they are bounded,
//! checked, and never turned into "healthy" when the drive says nothing.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Counters were read and none of them reports a problem.
    NoAnomaly,
    Warning,
    Critical,
    /// The drive or its adapter answered nothing usable.
    #[default]
    Unavailable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Smart {
    pub status: Status,
    pub temperature_c: Option<i32>,
    /// Share of the rated life already used; can exceed 100.
    pub used_percent: Option<u8>,
    pub power_on_hours: Option<u64>,
    pub media_errors: Option<u64>,
    pub reallocated_sectors: Option<u64>,
    pub pending_sectors: Option<u64>,
}

/// NVMe SMART / health information log (log page 2).
#[cfg(any(target_os = "linux", test))]
fn parse_nvme(page: &[u8]) -> Smart {
    let Some(page) = page.get(..512) else {
        return Smart::default();
    };
    let counter = |at: usize| {
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&page[at..at + 16]);
        u64::try_from(u128::from_le_bytes(bytes)).unwrap_or(u64::MAX)
    };
    let kelvin = u16::from_le_bytes([page[1], page[2]]);
    // An all-zero page is no answer at all.
    if page.iter().all(|b| *b == 0) || page.iter().all(|b| *b == 0xff) {
        return Smart::default();
    }
    let (warning, spare, threshold, used) = (page[0], page[3], page[4], page[5]);
    let media_errors = counter(160);
    let status = if warning & 0b0000_1100 != 0 {
        // Reliability degraded or read-only.
        Status::Critical
    } else if warning != 0 || spare < threshold || used >= 100 || media_errors > 0 {
        Status::Warning
    } else {
        Status::NoAnomaly
    };
    Smart {
        status,
        temperature_c: (kelvin > 0).then(|| i32::from(kelvin) - 273),
        used_percent: Some(used),
        power_on_hours: Some(counter(128)),
        media_errors: Some(media_errors),
        ..Smart::default()
    }
}

/// ATA SMART READ DATA: thirty 12-byte attributes and a checksum.
#[cfg(any(target_os = "linux", test))]
fn parse_ata(data: &[u8]) -> Smart {
    let Some(data) = data.get(..512) else {
        return Smart::default();
    };
    if data.iter().fold(0u8, |a, b| a.wrapping_add(*b)) != 0 || data.iter().all(|b| *b == 0) {
        return Smart::default();
    }
    let mut out = Smart::default();
    let mut seen = false;
    for entry in data[2..362].as_chunks::<12>().0 {
        let mut raw = [0u8; 8];
        raw[..6].copy_from_slice(&entry[5..11]);
        let raw = u64::from_le_bytes(raw);
        match entry[0] {
            5 => out.reallocated_sectors = Some(raw),
            9 => out.power_on_hours = Some(raw & 0xffff_ffff),
            194 => out.temperature_c = Some(i32::from(entry[5])),
            197 => out.pending_sectors = Some(raw),
            198 => out.media_errors = Some(raw),
            0 => continue,
            _ => {}
        }
        seen = true;
    }
    if seen {
        let trouble = [
            out.reallocated_sectors,
            out.pending_sectors,
            out.media_errors,
        ]
        .iter()
        .any(|v| v.is_some_and(|n| n > 0));
        out.status = if trouble {
            Status::Warning
        } else {
            Status::NoAnomaly
        };
    }
    out
}

#[cfg(windows)]
pub fn smart(id: &str) -> Smart {
    use wmi::WMIConnection;
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Counter {
        device_id: String,
        temperature: Option<u8>,
        wear: Option<u8>,
        power_on_hours: Option<u32>,
        read_errors_uncorrected: Option<u64>,
    }
    let counters: Vec<Counter> =
        WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage")
            .and_then(|c| {
                c.raw_query(
                    "SELECT DeviceId,Temperature,Wear,PowerOnHours,ReadErrorsUncorrected \
                     FROM MSFT_StorageReliabilityCounter",
                )
            })
            .unwrap_or_default();
    let Some(found) = counters.into_iter().find(|c| c.device_id == id) else {
        return Smart::default();
    };
    let mut out = Smart {
        temperature_c: found.temperature.filter(|t| *t > 0).map(i32::from),
        used_percent: found.wear,
        power_on_hours: found.power_on_hours.map(u64::from),
        media_errors: found.read_errors_uncorrected,
        ..Smart::default()
    };
    out.status = match super::health(id) {
        "failing" => Status::Critical,
        "warning" => Status::Warning,
        _ if out.media_errors.is_some_and(|n| n > 0) => Status::Warning,
        "healthy" => Status::NoAnomaly,
        _ => Status::Unavailable,
    };
    out
}

#[cfg(target_os = "linux")]
pub fn smart(id: &str) -> Smart {
    use std::os::fd::AsRawFd;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Smart::default();
    }
    let Ok(file) = std::fs::File::open(format!("/dev/{id}")) else {
        return Smart::default();
    };
    let mut data = [0u8; 512];
    if id.starts_with("nvme") {
        /// `struct nvme_admin_cmd` from linux/nvme_ioctl.h.
        #[repr(C)]
        #[derive(Default)]
        struct Admin {
            opcode: u8,
            flags: u8,
            reserved: u16,
            nsid: u32,
            cdw2: u32,
            cdw3: u32,
            metadata: u64,
            addr: u64,
            metadata_len: u32,
            data_len: u32,
            cdw10: u32,
            cdw11: u32,
            cdw12: u32,
            cdw13: u32,
            cdw14: u32,
            cdw15: u32,
            timeout_ms: u32,
            result: u32,
        }
        const NVME_IOCTL_ADMIN_CMD: u64 = 0xC048_4E41;
        let mut command = Admin {
            opcode: 0x02, // Get Log Page
            nsid: u32::MAX,
            addr: data.as_mut_ptr() as u64,
            data_len: 512,
            cdw10: 0x02 | ((512 / 4 - 1) << 16),
            timeout_ms: 5000,
            ..Admin::default()
        };
        // SAFETY: the command and the 512-byte buffer it points to live through the
        // call, and data_len is the buffer's exact size.
        let result = unsafe {
            libc::ioctl(
                file.as_raw_fd(),
                NVME_IOCTL_ADMIN_CMD as _,
                &raw mut command,
            )
        };
        return if result == 0 {
            parse_nvme(&data)
        } else {
            Smart::default()
        };
    }
    /// `sg_io_hdr_t` from scsi/sg.h.
    #[repr(C)]
    struct SgIo {
        interface_id: i32,
        dxfer_direction: i32,
        cmd_len: u8,
        mx_sb_len: u8,
        iovec_count: u16,
        dxfer_len: u32,
        dxferp: *mut u8,
        cmdp: *const u8,
        sbp: *mut u8,
        timeout: u32,
        flags: u32,
        pack_id: i32,
        usr_ptr: *mut core::ffi::c_void,
        status: u8,
        masked_status: u8,
        msg_status: u8,
        sb_len_wr: u8,
        host_status: u16,
        driver_status: u16,
        resid: i32,
        duration: u32,
        info: u32,
    }
    const SG_IO: u64 = 0x2285;
    // ATA PASS-THROUGH(16), PIO data-in: SMART READ DATA.
    let cdb: [u8; 16] = [
        0x85, 0x08, 0x0e, 0, 0xd0, 0, 1, 0, 0, 0, 0x4f, 0, 0xc2, 0, 0xb0, 0,
    ];
    let mut sense = [0u8; 32];
    let mut header = SgIo {
        interface_id: i32::from(b'S'),
        dxfer_direction: -3, // from the device
        cmd_len: 16,
        mx_sb_len: 32,
        iovec_count: 0,
        dxfer_len: 512,
        dxferp: data.as_mut_ptr(),
        cmdp: cdb.as_ptr(),
        sbp: sense.as_mut_ptr(),
        timeout: 5000,
        flags: 0,
        pack_id: 0,
        usr_ptr: std::ptr::null_mut(),
        status: 0,
        masked_status: 0,
        msg_status: 0,
        sb_len_wr: 0,
        host_status: 0,
        driver_status: 0,
        resid: 0,
        duration: 0,
        info: 0,
    };
    // SAFETY: every pointer in the header refers to a live buffer of the stated size.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), SG_IO as _, &raw mut header) };
    if result == 0 && header.host_status == 0 {
        parse_ata(&data)
    } else {
        Smart::default()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn smart(_: &str) -> Smart {
    Smart::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvme_log_page() {
        let mut page = [0u8; 512];
        assert_eq!(parse_nvme(&page).status, Status::Unavailable);
        assert_eq!(parse_nvme(&page[..100]).status, Status::Unavailable);
        page[1..3].copy_from_slice(&310u16.to_le_bytes());
        page[3] = 100;
        page[4] = 10;
        page[5] = 3;
        page[128..136].copy_from_slice(&5000u64.to_le_bytes());
        let ok = parse_nvme(&page);
        assert_eq!(ok.status, Status::NoAnomaly);
        assert_eq!(
            (ok.temperature_c, ok.used_percent, ok.power_on_hours),
            (Some(37), Some(3), Some(5000))
        );
        page[160] = 2;
        assert_eq!(parse_nvme(&page).status, Status::Warning);
        page[0] = 0b100;
        assert_eq!(parse_nvme(&page).status, Status::Critical);
        assert_eq!(parse_nvme(&[0xff; 512]).status, Status::Unavailable);
    }

    #[test]
    fn ata_attribute_table() {
        let build = |attributes: &[(u8, u64)]| {
            let mut data = [0u8; 512];
            for (i, (id, raw)) in attributes.iter().enumerate() {
                let at = 2 + i * 12;
                data[at] = *id;
                data[at + 5..at + 11].copy_from_slice(&raw.to_le_bytes()[..6]);
            }
            let sum = data.iter().fold(0u8, |a, b| a.wrapping_add(*b));
            data[511] = 0u8.wrapping_sub(sum);
            data
        };
        let ok = parse_ata(&build(&[(5, 0), (9, 1234), (194, 31), (197, 0)]));
        assert_eq!(ok.status, Status::NoAnomaly);
        assert_eq!(
            (ok.power_on_hours, ok.temperature_c),
            (Some(1234), Some(31))
        );
        assert_eq!(parse_ata(&build(&[(197, 8)])).status, Status::Warning);
        let mut corrupt = build(&[(5, 0)]);
        corrupt[100] ^= 1;
        assert_eq!(parse_ata(&corrupt).status, Status::Unavailable);
        assert_eq!(parse_ata(&build(&[])).status, Status::Unavailable);
    }
}
