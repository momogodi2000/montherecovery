// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only virtual devices. Invoked only by the two CI fixtures.
use monthe_ipc::Envelope;
use monthe_reader::{Command, Devices, Identity, Session};
use serde_json::json;

#[cfg(windows)]
fn backend() -> (impl Devices, String) {
    (
        monthe_reader::Local,
        std::env::var("MONTHE_TEST_VHD").unwrap(),
    )
}

// Production inventory deliberately skips loops. This adapter verifies the
// kernel read-only bit, maps one CI loop and never accepts a path over IPC.
#[cfg(target_os = "linux")]
fn backend() -> (impl Devices, String) {
    use block_io::{inventory::Disk, BlockError, BlockSource};
    use monthe_ipc::Result;
    use std::{fs::File, os::unix::fs::FileExt};
    struct Loop(File);
    impl BlockSource for Loop {
        fn len(&self) -> u64 {
            64 << 20
        }
        fn sector_size(&self) -> u32 {
            512
        }
        fn read_at(&self, pos: u64, out: &mut [u8]) -> std::result::Result<(), BlockError> {
            self.check(pos, out.len())?;
            self.0.read_exact_at(out, pos)?;
            Ok(())
        }
    }
    struct Adapter(String);
    impl Devices for Adapter {
        fn list(&self) -> Result<Vec<Disk>> {
            Ok(vec![Disk {
                id: self.0.clone(),
                model: "loop".into(),
                serial: None,
                bus: "virtual".into(),
                bytes: 64 << 20,
                sector: 512,
                physical_sector: 512,
                volumes: vec![],
                system: false,
                read_only: true,
            }])
        }
        fn open(&self, _: &Disk) -> Result<Box<dyn BlockSource>> {
            assert_eq!(
                std::fs::read_to_string(format!("/sys/block/{}/ro", self.0))
                    .unwrap()
                    .trim(),
                "1"
            );
            Ok(Box::new(Loop(
                File::open(format!("/dev/{}", self.0)).unwrap(),
            )))
        }
    }
    let path = std::env::var("MONTHE_TEST_LOOP").unwrap();
    let n = path
        .strip_prefix("/dev/loop")
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let id = format!("loop{n}");
    (Adapter(id.clone()), id)
}
#[test]
#[ignore = "requires a new read-only CI virtual disk"]
fn read_virtual_media() {
    let (devices, id) = backend();
    let disk = devices
        .list()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap();
    assert!(disk.read_only && !disk.system && disk.bytes >= 1 << 20);
    let mut session = Session::new(devices);
    let msg = |seq, cmd, params| Envelope {
        v: 1,
        seq,
        cmd,
        params,
    };
    session
        .request(msg(
            1,
            Command::Open,
            json!({"id":id,"expected":Identity::from(&disk)}),
        ))
        .unwrap();
    let (_, bytes) = session
        .request(msg(2, Command::Read, json!({"offset":512,"len":1048576})))
        .unwrap();
    assert_eq!(bytes.len(), 1 << 20);
    assert!(bytes.iter().all(|v| *v == 0));
    session.request(msg(3, Command::Close, json!({}))).unwrap();
}
