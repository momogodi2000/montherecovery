// SPDX-License-Identifier: GPL-3.0-or-later
//! UX-04: JSON output, exit codes and refusals of the planning commands.
use std::process::{Command, Output};

fn monthe(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_monthe"))
        .args(args)
        .output()
        .unwrap()
}
fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn erase_plan_explains_and_never_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("LABO.img");
    std::fs::write(&path, vec![7; 1 << 16]).unwrap();
    let out = monthe(&["--json", "erase-plan", path.to_str().unwrap()]);
    assert!(out.status.success());
    let v = json(&out.stdout);
    assert_eq!(v["phrase"], "EFFACER LABO.img");
    assert_eq!(
        (v["simulation"].as_bool(), v["bytes_written"].as_u64()),
        (Some(true), Some(0))
    );
    assert_eq!(std::fs::read(path).unwrap(), vec![7; 1 << 16]);
}

#[test]
fn errors_are_json_with_a_safe_action_and_usage_is_code_two() {
    let out = monthe(&["inspect", "does-not-exist.img"]);
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out.stderr);
    assert_eq!(v["error"]["code"], "DEVICE_GONE");
    assert!(!v["error"]["action"].as_str().unwrap().is_empty());
    assert_eq!(monthe(&["format", "x"]).status.code(), Some(2));
    assert_eq!(monthe(&["sessions", "missing.db"]).status.code(), Some(1));
    assert!(!std::path::Path::new("missing.db").exists());
}

#[test]
fn migration_plan_refuses_a_backup_on_the_source_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("blank.img");
    std::fs::write(&path, vec![0; 1 << 16]).unwrap();
    let out = monthe(&[
        "migrate-plan",
        path.to_str().unwrap(),
        "exfat",
        dir.path().to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    let code = json(&out.stderr)["error"]["code"].clone();
    assert_eq!(code, "DEST_SAME_DISK");
    assert_eq!(std::fs::read(&path).unwrap(), vec![0; 1 << 16]);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
