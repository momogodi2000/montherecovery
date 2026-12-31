// SPDX-License-Identifier: GPL-3.0-or-later
use block_io::{inventory::Disk, BlockSource, MemSource};
use monthe_ipc::{Envelope, Error, Result};
use monthe_reader::{Command, Devices, Identity, Session};
use serde_json::json;

struct Fake;
fn disk() -> Disk {
    Disk {
        id: "test".into(),
        bytes: 1024,
        sector: 512,
        physical_sector: 512,
        serial: Some("fixture".into()),
        model: "synthetic".into(),
        volumes: vec![],
        read_only: true,
        system: false,
        bus: "virtual".into(),
    }
}
impl Devices for Fake {
    fn list(&self) -> Result<Vec<Disk>> {
        Ok(vec![disk()])
    }
    fn open(&self, _: &Disk) -> Result<Box<dyn BlockSource>> {
        Ok(Box::new(MemSource(vec![42; 1024], 512)))
    }
}
fn request(seq: u64, cmd: Command, params: serde_json::Value) -> Envelope<Command> {
    Envelope {
        seq,
        cmd,
        params,
        v: 1,
    }
}
#[test]
fn bounds_identity_and_close() {
    let mut s = Session::new(Fake);
    let mut identity = Identity::from(&disk());
    identity.bytes = 512;
    assert_eq!(
        s.request(request(
            1,
            Command::Open,
            json!({"id":"test","expected":identity})
        ))
        .unwrap_err(),
        Error::IdentityChanged
    );
    identity.bytes = 1024;
    s.request(request(
        2,
        Command::Open,
        json!({"id":"test","expected":identity}),
    ))
    .unwrap();
    assert_eq!(
        s.request(request(3, Command::Read, json!({"offset":1023,"len":1})))
            .unwrap()
            .1,
        [42]
    );
    for (seq, offset, len, err) in [
        (4, 1023, 2, Error::OutOfBounds),
        (5, u64::MAX, 1, Error::OutOfBounds),
        (6, 0, 1048577, Error::Oversized),
    ] {
        assert_eq!(
            s.request(request(
                seq,
                Command::Read,
                json!({"offset":offset,"len":len})
            ))
            .unwrap_err(),
            err
        );
    }
    s.request(request(7, Command::Close, json!({}))).unwrap();
    assert_eq!(
        s.request(request(8, Command::Read, json!({"offset":0,"len":1})))
            .unwrap_err(),
        Error::UnknownDevice
    );
}
#[test]
fn no_paths_commands_or_extra_fields() {
    for cmd in ["write", "shell", "format", "erase"] {
        assert!(serde_json::from_value::<Envelope<Command>>(
            json!({"v":1,"seq":1,"cmd":cmd,"params":{}})
        )
        .is_err());
    }
    let mut s = Session::new(Fake);
    assert_eq!(
        s.request(request(1, Command::Inventory, json!({"path":"anything"})))
            .unwrap_err(),
        Error::Protocol
    );
    assert_eq!(
        s.request(request(
            2,
            Command::Open,
            json!({"id":"../test","expected":Identity::from(&disk())})
        ))
        .unwrap_err(),
        Error::Protocol
    );
}

#[test]
fn synthetic_client_server_round_trip() {
    use monthe_reader::client::Client;
    use std::{
        io::{self, Read, Write},
        sync::mpsc::{channel, Receiver, Sender},
        time::Duration,
    };
    struct Stream(Sender<u8>, Receiver<u8>);
    impl Read for Stream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self
                .1
                .recv_timeout(Duration::from_secs(5))
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
            Ok(1)
        }
    }
    impl Write for Stream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            for b in buf {
                self.0.send(*b).map_err(|_| io::ErrorKind::BrokenPipe)?
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let (a, b) = channel();
    let (c, d) = channel();
    let (stream, mut peer) = (Stream(a, d), Stream(c, b));
    let server = std::thread::spawn(move || Session::new(Fake).serve(&mut peer));
    let mut client = Client::new(stream);
    let disk = client.inventory().unwrap().remove(0);
    let remote = client.open(&disk).unwrap();
    let cached = block_io::cache::CachedSource::new(&remote);
    let mut data = [0; 127];
    cached.read_at(5, &mut data).unwrap();
    assert_eq!(data, [42; 127]);
    assert!(cached.read_at(1000, &mut data).is_err());
    drop(cached);
    drop(remote.close().unwrap());
    assert_eq!(server.join().unwrap(), Err(Error::Disconnected));
}

/// First sector unreadable, second one fine.
struct Damaged;
impl BlockSource for Damaged {
    fn len(&self) -> u64 {
        1024
    }
    fn sector_size(&self) -> u32 {
        512
    }
    fn read_at(
        &self,
        offset: u64,
        out: &mut [u8],
    ) -> std::result::Result<(), block_io::BlockError> {
        if offset < 512 {
            return Err(std::io::Error::other("bad sector").into());
        }
        out.fill(7);
        Ok(())
    }
}
struct Worn;
impl Devices for Worn {
    fn list(&self) -> Result<Vec<Disk>> {
        Ok(vec![disk()])
    }
    fn open(&self, _: &Disk) -> Result<Box<dyn BlockSource>> {
        Ok(Box::new(Damaged))
    }
}
#[test]
fn a_bad_sector_does_not_close_the_drive() {
    let mut s = Session::new(Worn);
    let identity = Identity::from(&disk());
    s.request(request(
        1,
        Command::Open,
        json!({"id":"test","expected":identity}),
    ))
    .unwrap();
    assert_eq!(
        s.request(request(2, Command::Read, json!({"offset":0,"len":512})))
            .unwrap_err(),
        Error::ReadError
    );
    assert_eq!(
        s.request(request(3, Command::Read, json!({"offset":512,"len":4})))
            .unwrap()
            .1,
        [7; 4]
    );
}
