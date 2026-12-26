// SPDX-License-Identifier: GPL-3.0-or-later
mod workflows;

use recovery_core::{
    block::{inventory, *},
    carve::scan,
    diagnose::diagnose,
    errors,
};
use serde_json::{json, Value};
use std::{path::Path, process::ExitCode};

fn run(args: &[String], renames: bool) -> Result<Value, BlockError> {
    let cmd = args[0].as_str();
    match cmd {
        "sessions" => return workflows::history(&args[1]),
        "report" => return workflows::report(args),
        "migrate-plan" => return workflows::migrate_plan(args, renames),
        "migrate" => return workflows::migrate(args, renames),
        "migration" => return workflows::migration(args),
        "erase-plan" => return workflows::erase_plan(&args[1]),
        _ => (),
    }
    if cmd == "devices" {
        return Ok(json!({"disks":inventory::list()?}));
    }
    if cmd == "image" {
        let input = recovery_core::destination::RecoverySource::open(&args[1])?;
        let report = recovery_core::image::create(&input, Path::new(&args[2]), args.len() == 4)?;
        return Ok(json!(report));
    }
    if cmd == "recover" {
        let source = recovery_core::destination::RecoverySource::open(&args[1])?;
        let number = args[3]
            .parse::<u64>()
            .map_err(|_| BlockError::Invalid("selection"))?;
        let mut selection = None;
        let mut index = 0u64;
        match args[2].as_str() {
            "quick" => recovery_core::quick::list(source.reader(), &mut |entry| {
                index += 1;
                if index == number {
                    selection = Some(entry)
                }
                Ok(())
            })?,
            "deep" => scan(source.reader(), 1 << 20, |c| {
                index += 1;
                if index == number {
                    selection = Some(files::Entry {
                        path: format!("file_{}.{}", c.offset, c.ext),
                        size: c.len,
                        modified: None,
                        deleted: false,
                        extents: vec![files::Extent {
                            offset: c.offset,
                            bytes: c.len,
                        }],
                        status: if c.confidence == recovery_core::carve::Confidence::Validated {
                            "valid"
                        } else {
                            "partial"
                        },
                        reason: "signature",
                    });
                }
                Ok(())
            })?,
            _ => return Err(BlockError::Invalid("scan mode")),
        }
        let entry = selection.ok_or(BlockError::Invalid("selection"))?;
        let receipt = recovery_core::export::recover(&source, &entry, Path::new(&args[4]))?;
        return Ok(
            json!({"name":receipt.name,"bytes":receipt.bytes,"sha256":receipt.sha256,"status":entry.status,"verified_copy":true}),
        );
    }
    let source: &dyn BlockSource = &*open(&args[1])?;
    let mut result = json!({"bytes":source.len(),"sector":source.sector_size(),"read_only":true});
    match cmd {
        "verify" => {
            let digest = sha256(source)?;
            if args
                .get(2)
                .is_some_and(|expected| !expected.eq_ignore_ascii_case(&digest))
            {
                return Err(BlockError::Invalid("HASH_MISMATCH"));
            }
            result["sha256"] = json!(digest);
        }
        "list" => {
            let after = args
                .get(2)
                .map(|s| s.parse::<u64>())
                .transpose()
                .map_err(|_| BlockError::Invalid("invalid cursor"))?
                .unwrap_or_default();
            let mut id = 0u64;
            let mut entries = Vec::new();
            recovery_core::quick::list(source, &mut |file| {
                id = id
                    .checked_add(1)
                    .ok_or(BlockError::Invalid("cursor overflow"))?;
                if id <= after || entries.len() >= 500 {
                    return Ok(());
                }
                let mut item = json!({"id":id,"path":file.path,"size":file.size,"modified":file.modified,"deleted":file.deleted,"offset":file.extents.first().map(|e|e.offset),"extent_count":file.extents.len(),"status":file.status,"reason":file.reason});
                if let Ok(view) = file.view(source) {
                    item["sha256"] = json!(sha256(&view)?)
                }
                entries.push(item);
                Ok(())
            })?;
            result["total"] = json!(id);
            result["files"] = json!(entries);
        }
        "scan-image" => {
            let after = args
                .get(2)
                .map(|s| s.parse::<u64>())
                .transpose()
                .map_err(|_| BlockError::Invalid("invalid cursor"))?
                .unwrap_or_default();
            let mut id = 0u64;
            let mut candidates = Vec::new();
            scan(source, 1 << 20, |c| {
                id += 1;
                if id > after && candidates.len() < 500 {
                    candidates.push(json!({"id":id,"ext":c.ext,"offset":c.offset,"bytes":c.len,"status":format!("{:?}",c.confidence)}));
                }
                Ok(())
            })?;
            result["total"] = json!(id);
            result["candidates"] = json!(candidates);
        }
        _ => {
            let diagnosis = diagnose(source)?;
            let format = diagnosis
                .volumes
                .iter()
                .find(|v| v.start == 0)
                .map_or("Unknown", |v| v.format.as_str());
            result["format"] = json!(format);
            result["advice"] = json!(diagnosis.advice_fr);
            result["diagnosis"] =
                serde_json::to_value(&diagnosis).map_err(|_| BlockError::Invalid("report"))?;
        }
    }
    Ok(result)
}

fn open(input: &str) -> Result<Box<dyn BlockSource>, BlockError> {
    if let Some(id) = input.strip_prefix("disk:") {
        let disk = inventory::list()?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or(BlockError::Invalid("DEVICE_GONE"))?;
        return Ok(Box::new(inventory::DeviceSource::open(&disk)?));
    }
    Ok(Box::new(ImageSource::open(Path::new(input), 512)?))
}

const USAGE: &str = "usage: monthe [--json] devices | image <source> <folder> [--resume] | recover <source> <quick|deep> <id> <folder> | list <image|disk:id> [after] | inspect <image|disk:id> | scan-image <image|disk:id> | verify <image|disk:id> [sha256] | sessions <db> | report <db> <job> <json|csv|pdf> <file> <operator> | erase-plan <image|disk:id> | migrate-plan <source> <fat32|exfat|ntfs|ext4> <folder> | migrate <source> <fs> <folder> [--accept-renames] | migration <folder> <status|authorize|reformatted|restore|rollback> [value]";

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    // Asking for help or the version is not an error.
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some("--version" | "-V") => {
            println!("monthe {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => (),
    }
    let machine = args.iter().any(|a| a == "--json");
    args.retain(|a| a != "--json");
    let renames = args.iter().any(|a| a == "--accept-renames");
    args.retain(|a| a != "--accept-renames");
    if !matches!(
        (args.first().map(String::as_str), args.len()),
        (Some("devices"), 1)
            | (Some("inspect"), 2)
            | (Some("recover"), 5)
            | (Some("image"), 3 | 4)
            | (Some("scan-image"), 2 | 3)
            | (Some("verify" | "list"), 2 | 3)
            | (Some("sessions" | "erase-plan"), 2)
            | (Some("report"), 6)
            | (Some("migrate-plan" | "migrate"), 4)
            | (Some("migration"), 3 | 4)
    ) || (args[0] == "image" && args.len() == 4 && args[3] != "--resume")
    {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match run(&args, renames) {
        Ok(v) => {
            if machine {
                println!("{v}")
            } else if let Some(fields) = v.as_object() {
                for (key, value) in fields {
                    println!("{key}  {value:#}")
                }
            }
            if v["complete"] == false {
                ExitCode::from(3)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            let code = errors::code(&e);
            let help = errors::guidance(code);
            let error = json!({"v":1,"ok":false,"error":{"code":code,"message":help.message_fr,"action":help.action_fr}});
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
