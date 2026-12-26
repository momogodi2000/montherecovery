// SPDX-License-Identifier: GPL-3.0-or-later
use recovery_core::block::{sha256, MemSource};
use std::{fs, process::Command};

#[test]
fn source_unchanged_after_inspect_and_scan() {
    let mut bytes = vec![0u8; 4096];
    bytes[1024 + 56..1024 + 58].copy_from_slice(&0xef53u16.to_le_bytes());
    bytes[1024 + 96] = 64;
    let digest = sha256(&MemSource(bytes.clone(), 512)).unwrap();
    let path = std::env::temp_dir().join(format!("monthe-{}-readonly.img", std::process::id()));
    {
        use std::io::Write;
        let mut file = fs::File::create_new(&path).unwrap();
        file.write_all(&bytes).unwrap();
    }
    for command in ["inspect", "scan-image", "verify"] {
        let output = Command::new(env!("CARGO_BIN_EXE_monthe"))
            .args(["--json", command])
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success());
        let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(v["read_only"], true);
        if command == "verify" {
            assert_eq!(v["sha256"], digest)
        }
        if command == "inspect" {
            assert_eq!(v["format"], "Ext4");
            assert!(!v["advice"].as_str().unwrap().contains("sain"))
        }
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    fs::remove_file(path).unwrap();
}
