use recovery_core::{
    block::{inventory, *},
    carve::scan,
    partition::*,
    probe::*,
};
use serde_json::{json, Value};
use std::{path::Path, process::ExitCode};

fn run(args: &[String]) -> Result<Value, BlockError> {
    let cmd = args[0].as_str();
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
            let kind = probe(source, 0)?;
            result["format"] = json!(format!("{kind:?}"));
            result["advice"] = json!(advice(kind));
            if kind == FsKind::Unknown {
                let (_, issues) = read_mbr(source)?;
                result["mbr_anomalies"] = json!(format!("{issues:?}"));
                if source.len() >= 2 * u64::from(source.sector_size()) {
                    let (primary, backup) = check_gpt(source)?;
                    result["gpt_crc"] =
                        json!({"primary":format!("{primary:?}"),"backup":format!("{backup:?}")});
                }
                let ss = u64::from(source.sector_size());
                let mut found = vec![];
                for p in volumes(source)? {
                    let part = Volume::new(source, p.first_lba * ss, p.sectors * ss)?;
                    let fs = probe(&part, 0)?;
                    found.push(json!({"first_lba":p.first_lba,"bytes":part.len(),"format":format!("{fs:?}"),"advice":advice(fs)}))
                }
                result["volumes"] = json!(found);
            }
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

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let machine = args.iter().any(|a| a == "--json");
    args.retain(|a| a != "--json");
    if !matches!(
        (args.first().map(String::as_str), args.len()),
        (Some("devices"), 1)
            | (Some("inspect"), 2)
            | (Some("recover"), 5)
            | (Some("image"), 3 | 4)
            | (Some("scan-image"), 2 | 3)
            | (Some("verify" | "list"), 2 | 3)
    ) || (args.len() == 4 && args[3] != "--resume")
    {
        eprintln!("usage: monthe [--json] devices | image <source> <folder> [--resume] | recover <source> <quick|deep> <id> <folder> | list <image|disk:id> [after] | inspect <image|disk:id> | scan-image <image|disk:id> | verify <image|disk:id> [sha256]");
        return ExitCode::from(2);
    }
    match run(&args) {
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
            let code = match e {
                BlockError::Invalid(code) => code,
                BlockError::OutOfBounds { .. } => "OUT_OF_BOUNDS",
                BlockError::Io(err) => match err.kind() {
                    std::io::ErrorKind::PermissionDenied => "ACCESS_DENIED",
                    std::io::ErrorKind::NotFound => "DEVICE_GONE",
                    _ => "IO_ERROR",
                },
            };
            let error = json!({"v":1,"ok":false,"error":{"code":code,"action":"Vérifiez le support, les droits et les paramètres. Ne pas formater."}});
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
