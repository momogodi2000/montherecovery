// SPDX-License-Identifier: GPL-3.0-or-later
//! Query the same local Storage provider as Get-Disk and Get-Partition.
use super::{Disk, PartitionInfo};
use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Drive {
    number: u32,
    // Card readers without a card and dying drives report null here. One such
    // drive must not hide every other one.
    friendly_name: Option<String>,
    serial_number: Option<String>,
    bus_type: Option<u16>,
    size: Option<u64>,
    logical_sector_size: Option<u32>,
    physical_sector_size: Option<u32>,
    is_system: Option<bool>,
    is_boot: Option<bool>,
    is_read_only: Option<bool>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Part {
    disk_number: u32,
    partition_number: u32,
    size: Option<u64>,
    access_paths: Option<Vec<String>>,
}

pub fn inventory() -> std::io::Result<Vec<Disk>> {
    let err = |_| std::io::Error::other("storage provider");
    let conn =
        WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage").map_err(err)?;
    let drives:Vec<Drive>=conn.raw_query("SELECT Number,FriendlyName,SerialNumber,BusType,Size,LogicalSectorSize,PhysicalSectorSize,IsSystem,IsBoot,IsReadOnly FROM MSFT_Disk").map_err(err)?;
    let parts: Vec<Part> = conn
        .raw_query("SELECT DiskNumber,PartitionNumber,Size,AccessPaths FROM MSFT_Partition")
        .map_err(err)?;
    let mut disks = Vec::new();
    for d in drives {
        // No medium inside: there is nothing to read or format.
        let Some(bytes) = d.size.filter(|s| *s > 0) else {
            continue;
        };
        let mut volumes: Vec<_> = parts
            .iter()
            .filter(|p| p.disk_number == d.number)
            .map(|p| {
                let mut mounts = p.access_paths.clone().unwrap_or_default();
                mounts.retain(|s| !s.is_empty());
                mounts.sort();
                PartitionInfo {
                    id: p.partition_number.to_string(),
                    bytes: p.size.unwrap_or(0),
                    mounts,
                }
            })
            .collect();
        volumes.sort_by(|a, b| a.id.cmp(&b.id));
        let bus = match d.bus_type.unwrap_or(0) {
            1 => "SCSI",
            3 => "ATA",
            7 => "USB",
            10 => "SAS",
            11 => "SATA",
            12 => "SD",
            13 => "MMC",
            14 | 15 => "Virtual",
            17 => "NVMe",
            _ => "Unknown",
        };
        disks.push(Disk {
            id: d.number.to_string(),
            model: d.friendly_name.unwrap_or_default(),
            serial: d.serial_number,
            bus: bus.into(),
            bytes,
            sector: d.logical_sector_size.unwrap_or(512),
            physical_sector: d.physical_sector_size.unwrap_or(512),
            volumes,
            // Unknown counts as protected.
            system: d.is_system.unwrap_or(true) || d.is_boot.unwrap_or(true),
            read_only: d.is_read_only.unwrap_or(true),
        });
    }
    Ok(disks)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Physical {
    device_id: String,
    health_status: u16,
}

pub fn health(id: &str) -> &'static str {
    let read = || -> Option<u16> {
        let conn = WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage").ok()?;
        let disks: Vec<Physical> = conn
            .raw_query("SELECT DeviceId,HealthStatus FROM MSFT_PhysicalDisk")
            .ok()?;
        disks
            .into_iter()
            .find(|d| d.device_id == id)
            .map(|d| d.health_status)
    };
    match read() {
        Some(0) => "healthy",
        Some(1) => "warning",
        Some(2) => "failing",
        _ => "unknown",
    }
}
