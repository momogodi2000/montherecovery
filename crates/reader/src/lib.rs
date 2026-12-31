// SPDX-License-Identifier: GPL-3.0-or-later
//! Strict read-only command set. All paths and handles stay inside the process.
use block_io::{
    inventory::{self, DeviceSource, Disk},
    BlockSource,
};
use monthe_ipc::{Envelope, Error, Reply, Result, Sequence, MAX_DATA, MAX_REPLY, MAX_REQUEST};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Inventory,
    Open,
    Read,
    Health,
    Close,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    pub id: String,
    pub expected: Identity,
}
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub model: String,
    pub serial: Option<String>,
    pub bytes: u64,
    pub sector: u32,
    pub physical_sector: u32,
    pub bus: String,
}
impl From<&Disk> for Identity {
    fn from(d: &Disk) -> Self {
        Self {
            model: d.model.clone(),
            serial: d.serial.clone(),
            bytes: d.bytes,
            sector: d.sector,
            physical_sector: d.physical_sector,
            bus: d.bus.clone(),
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub offset: u64,
    pub len: u32,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Answer {
    Inventory(Vec<Disk>),
    Opened(Identity),
    Data(u32),
    Closed,
    Health(monthe_platform::Smart),
}
pub trait Devices {
    fn list(&self) -> Result<Vec<Disk>>;
    fn open(&self, d: &Disk) -> Result<Box<dyn BlockSource>>;
    /// Read-only counters; a device that says nothing is "unavailable".
    fn health(&self, _d: &Disk) -> monthe_platform::Smart {
        monthe_platform::Smart::default()
    }
}
pub struct Local;
impl Devices for Local {
    fn health(&self, d: &Disk) -> monthe_platform::Smart {
        monthe_platform::smart(&d.id)
    }
    fn list(&self) -> Result<Vec<Disk>> {
        inventory::list().map_err(|_| Error::AccessDenied)
    }
    fn open(&self, d: &Disk) -> Result<Box<dyn BlockSource>> {
        let source = DeviceSource::open(d).map_err(|e| match e {
            block_io::BlockError::Invalid("IDENTITY_CHANGED") => Error::IdentityChanged,
            _ => Error::AccessDenied,
        })?;
        Ok(Box::new(source))
    }
}

pub struct Session<D> {
    devices: D,
    seq: Sequence,
    selected: Option<Box<dyn BlockSource>>,
}
fn params<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T> {
    serde_json::from_value(value).map_err(|_| Error::Protocol)
}
impl<D: Devices> Session<D> {
    pub fn new(devices: D) -> Self {
        Self {
            devices,
            seq: Sequence::default(),
            selected: None,
        }
    }
    pub fn request(&mut self, msg: Envelope<Command>) -> Result<(Answer, Vec<u8>)> {
        self.seq.accept(msg.v, msg.seq)?;
        match msg.cmd {
            Command::Inventory => {
                let _: Empty = params(msg.params)?;
                Ok((Answer::Inventory(self.devices.list()?), vec![]))
            }
            Command::Open => {
                self.selected = None;
                let req: Open = params(msg.params)?;
                if req.id.is_empty()
                    || req.id.len() > 128
                    || !req
                        .id
                        .bytes()
                        .all(|v| v.is_ascii_alphanumeric() || v == b'-')
                {
                    return Err(Error::Protocol);
                }
                let all = self.devices.list()?;
                let mut matches = all.iter().filter(|d| d.id == req.id);
                let disk = matches.next().ok_or(Error::UnknownDevice)?;
                if matches.next().is_some() || Identity::from(disk) != req.expected {
                    return Err(Error::IdentityChanged);
                }
                let source = self.devices.open(disk)?;
                if source.len() != disk.bytes || source.sector_size() != disk.sector {
                    return Err(Error::IdentityChanged);
                }
                self.selected = Some(source);
                Ok((Answer::Opened(req.expected), vec![]))
            }
            Command::Read => {
                let Range { offset, len } = params(msg.params)?;
                let src = self.selected.as_ref().ok_or(Error::UnknownDevice)?;
                if len == 0 || len as usize > MAX_DATA {
                    return Err(Error::Oversized);
                }
                src.check(offset, len as usize)
                    .map_err(|_| Error::OutOfBounds)?;
                let mut data = vec![0; len as usize];
                // The drive stays open: a bad sector is reported, the others stay readable.
                if src.read_at(offset, &mut data).is_err() {
                    return Err(Error::ReadError);
                }
                Ok((Answer::Data(len), data))
            }
            Command::Health => {
                let req: Open = params(msg.params)?;
                let all = self.devices.list()?;
                let mut matches = all.iter().filter(|d| d.id == req.id);
                let disk = matches.next().ok_or(Error::UnknownDevice)?;
                if matches.next().is_some() || Identity::from(disk) != req.expected {
                    return Err(Error::IdentityChanged);
                }
                Ok((Answer::Health(self.devices.health(disk)), vec![]))
            }
            Command::Close => {
                let _: Empty = params(msg.params)?;
                self.selected = None;
                Ok((Answer::Closed, vec![]))
            }
        }
    }

    /// Use only on a verified peer connection with read and write timeouts.
    pub fn serve(&mut self, io: &mut (impl Read + Write)) -> Result<()> {
        loop {
            let msg: Envelope<Command> = monthe_ipc::receive(io, MAX_REQUEST)?;
            let seq = msg.seq;
            let (result, data) = match self.request(msg) {
                Ok((answer, buf)) => (Ok(answer), buf),
                Err(err) => (Err(err), vec![]),
            };
            monthe_ipc::send(io, &Reply { v: 1, seq, result }, MAX_REPLY)?;
            if !data.is_empty() {
                monthe_ipc::send_data(io, &data)?;
            }
        }
    }
}
pub mod client;

/// The elevated process: connect back to the desktop and serve it until it leaves.
pub fn run() -> std::process::ExitCode {
    let Ok(mut peer) = monthe_platform::channel::connect_reader() else {
        return std::process::ExitCode::FAILURE;
    };
    match Session::new(Local).serve(&mut peer) {
        Err(monthe_ipc::Error::Disconnected | monthe_ipc::Error::Timeout) | Ok(()) => {
            std::process::ExitCode::SUCCESS
        }
        _ => std::process::ExitCode::FAILURE,
    }
}
