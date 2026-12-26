// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use block_io::inventory::PartitionInfo;

fn key() -> Disk {
    Disk {
        id: "7".into(),
        model: "Test key".into(),
        serial: Some("A1".into()),
        bus: "USB".into(),
        bytes: 8 << 30,
        sector: 512,
        physical_sector: 512,
        system: false,
        read_only: false,
        volumes: vec![PartitionInfo {
            id: "1".into(),
            bytes: 8 << 30,
            mounts: if cfg!(windows) {
                vec!["E:\\".into()]
            } else {
                Vec::new()
            },
        }],
    }
}

#[test]
fn only_a_removable_writable_identified_medium_passes() {
    let program = Path::new(if cfg!(windows) {
        r"C:\Program Files\Monthe Recovery\monthe-formatter.exe"
    } else {
        "/usr/lib/monthe-recovery/monthe-formatter"
    });
    let check = |change: &dyn Fn(&mut Disk)| {
        let mut disk = key();
        change(&mut disk);
        refusal(&disk, std::slice::from_ref(&disk), program)
    };
    assert_eq!(check(&|_| {}), None);
    assert_eq!(check(&|d| d.bus = "sd".into()), None);
    for bus in ["NVMe", "SATA", "SCSI", "Unknown", "virtio"] {
        assert_eq!(
            check(&|d| d.bus = bus.into()),
            Some("NOT_REMOVABLE"),
            "{bus}"
        );
    }
    assert_eq!(check(&|d| d.system = true), Some("SYSTEM_DISK"));
    assert_eq!(check(&|d| d.read_only = true), Some("WRITE_PROTECTED"));
    assert_eq!(
        check(&|d| d.volumes[0].mounts = vec!["[SWAP]".into()]),
        Some("SYSTEM_DISK")
    );
    // Two keys that cannot be told apart.
    let mut twin = key();
    twin.id = "8".into();
    assert_eq!(
        refusal(&key(), &[key(), twin], program),
        Some("IDENTITY_AMBIGUOUS")
    );
    // The medium that carries the running program.
    let mut carrier = key();
    let root = if cfg!(windows) { "E:\\" } else { "/media/key" };
    carrier.volumes[0].mounts = vec![root.into()];
    assert_eq!(
        refusal(
            &carrier,
            std::slice::from_ref(&carrier),
            &Path::new(root).join("portable")
        ),
        Some("DISK_IN_USE")
    );
}

#[cfg(windows)]
#[test]
fn windows_formats_exactly_one_lettered_volume() {
    let mut disk = key();
    assert_eq!(letter(&disk).unwrap().0, "E:");
    disk.volumes[0].mounts = vec![r"\\?\Volume{x}\".into()];
    assert_eq!(letter(&disk), Err("NO_DRIVE_LETTER"));
    disk.volumes[0].mounts = vec!["E:\\".into()];
    disk.volumes.push(PartitionInfo {
        id: "2".into(),
        bytes: 1,
        mounts: vec!["F:\\".into()],
    });
    assert_eq!(letter(&disk), Err("SEVERAL_VOLUMES"));
}

/// Formats a pretend medium and records what was asked.
struct Recording(Vec<String>);
impl Backend for Recording {
    fn open(&mut self, _: &str) -> Result<Opened, &'static str> {
        Ok(Opened {
            target: Box::new(Fixed),
            identity: Fixed.identity().map_err(|_| "DEVICE_GONE")?,
            hazards: Hazards::default(),
            writable: true,
        })
    }
    fn formats(&self) -> bool {
        true
    }
    fn format(&mut self, request: &Format) -> Result<(), &'static str> {
        self.0.push(request.label.clone());
        Ok(())
    }
}
struct Fixed;
impl Target for Fixed {
    fn identity(&mut self) -> std::io::Result<Identity> {
        Ok(Identity {
            model: "Test key".into(),
            serial: Some("A1".into()),
            size: 8 << 30,
            sector: 512,
            physical_sector: 512,
            metadata: "head".into(),
        })
    }
    fn lock(&mut self) -> std::io::Result<()> {
        unreachable!("formatting never locks through the target")
    }
    fn write_at(&mut self, _: u64, _: &[u8]) -> std::io::Result<()> {
        unreachable!("formatting never writes through the target")
    }
    fn flush(&mut self) -> std::io::Result<()> {
        unreachable!()
    }
    fn read_at(&mut self, _: u64, _: &mut [u8]) -> std::io::Result<()> {
        unreachable!()
    }
}

/// An in-memory wire: what the desktop writes is answered by the elevated loop.
struct Wire<'a> {
    session: &'a mut Session<Recording>,
    sent: Vec<u8>,
    answers: std::io::Cursor<Vec<u8>>,
}
impl Write for Wire<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.sent.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Read for Wire<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !self.sent.is_empty() {
            // One request in, its reply out.
            struct Pipe<'b> {
                input: &'b [u8],
                output: Vec<u8>,
            }
            impl Read for Pipe<'_> {
                fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                    self.input.read(buf)
                }
            }
            impl Write for Pipe<'_> {
                fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                    self.output.write(buf)
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }
            let request = std::mem::take(&mut self.sent);
            let mut pipe = Pipe {
                input: &request,
                output: Vec::new(),
            };
            serve(self.session, &mut pipe);
            self.answers = std::io::Cursor::new(pipe.output);
        }
        self.answers.read(buf)
    }
}

fn run(expect_bytes: u64, phrase: &str) -> (Result<(), String>, Vec<String>) {
    let mut session = Session::new(Recording(Vec::new()));
    let result = request(
        &mut Wire {
            session: &mut session,
            sent: Vec::new(),
            answers: Default::default(),
        },
        "7",
        Filesystem::Exfat,
        "PHOTOS",
        Expected {
            model: "Test key".into(),
            serial: Some("A1".into()),
            bytes: expect_bytes,
        },
        phrase,
    );
    (result, session.backend.0)
}

#[test]
fn formats_only_after_the_right_phrase_on_the_expected_medium() {
    assert_eq!(
        run(8 << 30, "FORMATER PHOTOS"),
        (Ok(()), vec!["PHOTOS".to_owned()])
    );
    assert_eq!(
        run(8 << 30, "formater photos"),
        (Err("PHRASE_MISMATCH".into()), vec![])
    );
    assert_eq!(
        run(4 << 30, "FORMATER PHOTOS"),
        (Err("IDENTITY_CHANGED".into()), vec![])
    );
}

#[test]
fn the_elevated_loop_has_no_erase_command() {
    let mut input = Vec::new();
    for (seq, cmd) in [(1, "request_erase_plan"), (2, "confirm_erase_plan")] {
        let message = Envelope {
            v: 1,
            seq,
            cmd: cmd.to_owned(),
            params: json!({"target":"disk:7"}),
        };
        monthe_ipc::send(&mut input, &message, MAX_MESSAGE).unwrap();
    }
    struct Pipe(std::io::Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Pipe {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(buf)
        }
    }
    impl Write for Pipe {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.1.write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut pipe = Pipe(std::io::Cursor::new(input), Vec::new());
    serve(&mut Session::new(Recording(Vec::new())), &mut pipe);
    let mut replies = std::io::Cursor::new(pipe.1);
    for _ in 0..2 {
        let reply: Value = monthe_ipc::receive(&mut replies, MAX_REPLY).unwrap();
        assert_eq!(reply["error"]["code"], "BAD_REQUEST");
    }
}

/// Run by fixtures/virtual_format.ps1 on a virtual disk the script has just created.
#[cfg(windows)]
#[test]
#[ignore = "needs a disposable VHD number in MONTHE_TEST_VHD"]
fn format_a_new_virtual_disk() {
    let id = std::env::var("MONTHE_TEST_VHD").unwrap();
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let (disk, _) = find(&id).unwrap();
    assert!(disk.bus == "Virtual" && !disk.system && disk.bytes <= 256 << 20);
    // The whole confirmed path, as the elevated process runs it.
    let mut session = Session::new(Removable);
    let mut ask = |cmd: &str, params: Value| {
        let line = json!({"v":1,"id":1,"cmd":cmd,"params":params});
        let reply = session.handle(&line.to_string(), &mut |_, _| true);
        assert_eq!(reply["ok"], true, "{cmd}: {reply}");
        reply["data"].clone()
    };
    for (fs, label) in [("fat32", "LABFAT"), ("exfat", "LABEX"), ("ntfs", "LABNT")] {
        let target = format!("disk:{id}");
        let plan = ask(
            "format",
            json!({"target":target,"filesystem":fs,"label":label}),
        );
        assert_eq!(plan["simulation"], false);
        let token = ask(
            "confirm_format",
            json!({"plan_id":plan["plan_id"],"phrase":plan["phrase"]}),
        );
        let done = ask("execute", json!({"token":token["token"]}));
        assert_eq!(done["event"], "FORMATTED");
        let volumes = monthe_platform::volume_details(&monthe_platform::inventory().unwrap());
        assert!(
            volumes.iter().any(|v| v.disk == id && v.label == label),
            "{volumes:?}"
        );
    }
}
