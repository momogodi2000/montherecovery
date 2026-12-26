// SPDX-License-Identifier: GPL-3.0-or-later
//! Query the same local Storage provider as Get-Disk and Get-Partition.
use super::{Disk, PartitionInfo};
use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Drive {
    number: u32,
    friendly_name: String,
    serial_number: Option<String>,
    bus_type: u16,
    size: u64,
    logical_sector_size: u32,
    physical_sector_size: u32,
    is_system: bool,
    is_boot: bool,
    is_read_only: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Part {
    disk_number: u32,
    partition_number: u32,
    size: u64,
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
        let mut volumes: Vec<_> = parts
            .iter()
            .filter(|p| p.disk_number == d.number)
            .map(|p| {
                let mut mounts = p.access_paths.clone().unwrap_or_default();
                mounts.retain(|s| !s.is_empty());
                mounts.sort();
                PartitionInfo {
                    id: p.partition_number.to_string(),
                    bytes: p.size,
                    mounts,
                }
            })
            .collect();
        volumes.sort_by(|a, b| a.id.cmp(&b.id));
        let bus = match d.bus_type {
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
            model: d.friendly_name,
            serial: d.serial_number,
            bus: bus.into(),
            bytes: d.size,
            sector: d.logical_sector_size,
            physical_sector: d.physical_sector_size,
            volumes,
            system: d.is_system || d.is_boot,
            read_only: d.is_read_only,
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
