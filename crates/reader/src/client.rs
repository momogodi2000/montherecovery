// SPDX-License-Identifier: GPL-3.0-or-later
//! A remote source owns its connection. Never switch devices on a shared stream.
use super::{Answer, Command, Empty, Identity, Open, Range};
use block_io::{inventory::Disk, BlockError, BlockSource};
use monthe_ipc::{Envelope, Error, Reply, Result, MAX_DATA, MAX_REPLY, MAX_REQUEST};
use serde::Serialize;
use std::{
    io::{Read, Write},
    sync::Mutex,
};

pub struct Client<T> {
    stream: T,
    seq: u64,
    failed: bool,
}
impl<T: Read + Write> Client<T> {
    /// The caller supplies an authenticated, time-limited stream.
    pub fn new(stream: T) -> Self {
        Self {
            stream,
            seq: 0,
            failed: false,
        }
    }
    fn call(&mut self, cmd: Command, args: impl Serialize) -> Result<Answer> {
        if self.failed {
            return Err(Error::Disconnected);
        }
        self.failed = true;
        self.seq = self.seq.checked_add(1).ok_or(Error::Replay)?;
        let msg = Envelope {
            v: 1,
            seq: self.seq,
            cmd,
            params: serde_json::to_value(args).map_err(|_| Error::Protocol)?,
        };
        monthe_ipc::send(&mut self.stream, &msg, MAX_REQUEST)?;
        let reply: Reply<Answer> = monthe_ipc::receive(&mut self.stream, MAX_REPLY)?;
        if reply.v != 1 || reply.seq != self.seq {
            return Err(Error::Protocol);
        }
        self.failed = false;
        reply.result
    }
    pub fn inventory(&mut self) -> Result<Vec<Disk>> {
        match self.call(Command::Inventory, Empty {})? {
            Answer::Inventory(list) => Ok(list),
            _ => Err(Error::Protocol),
        }
    }
    pub fn health(&mut self, disk: &Disk) -> Result<monthe_platform::Smart> {
        let args = Open {
            id: disk.id.clone(),
            expected: Identity::from(disk),
        };
        match self.call(Command::Health, args)? {
            Answer::Health(report) => Ok(report),
            _ => Err(Error::Protocol),
        }
    }
    pub fn open(mut self, disk: &Disk) -> Result<Remote<T>> {
        let expected = Identity::from(disk);
        let args = Open {
            id: disk.id.clone(),
            expected: expected.clone(),
        };
        match self.call(Command::Open, args)? {
            Answer::Opened(actual) if actual == expected => Ok(Remote {
                client: Mutex::new(self),
                identity: actual,
            }),
            _ => Err(Error::IdentityChanged),
        }
    }
    fn read(&mut self, offset: u64, out: &mut [u8]) -> Result<()> {
        let len = u32::try_from(out.len()).map_err(|_| Error::Oversized)?;
        let answer = self.call(Command::Read, Range { offset, len })?;
        self.failed = true;
        if !matches!(answer,Answer::Data(n) if n==len) {
            return Err(Error::Protocol);
        }
        monthe_ipc::receive_data(&mut self.stream, out)?;
        self.failed = false;
        Ok(())
    }
}
pub struct Remote<T> {
    client: Mutex<Client<T>>,
    identity: Identity,
}
impl<T: Read + Write> Remote<T> {
    /// False once the assistant stopped answering: it must be started again.
    pub fn alive(&self) -> bool {
        self.client.lock().is_ok_and(|c| !c.failed)
    }
    pub fn close(self) -> Result<Client<T>> {
        let mut client = self.client.into_inner().map_err(|_| Error::Disconnected)?;
        if !matches!(client.call(Command::Close, Empty {})?, Answer::Closed) {
            return Err(Error::Protocol);
        }
        Ok(client)
    }
}
impl<T: Read + Write> BlockSource for Remote<T> {
    fn len(&self) -> u64 {
        self.identity.bytes
    }
    fn sector_size(&self) -> u32 {
        self.identity.sector
    }
    fn read_at(&self, mut offset: u64, buf: &mut [u8]) -> std::result::Result<(), BlockError> {
        self.check(offset, buf.len())?;
        let mut client = self
            .client
            .lock()
            .map_err(|_| BlockError::Invalid("DEVICE_GONE"))?;
        for chunk in buf.chunks_mut(MAX_DATA) {
            client.read(offset, chunk).map_err(|e| {
                match e {
                    Error::IdentityChanged => BlockError::Invalid("IDENTITY_CHANGED"),
                    Error::AccessDenied => BlockError::Invalid("ACCESS_DENIED"),
                    // A read error stays an I/O error: scans and imaging skip it.
                    Error::ReadError => BlockError::Io(std::io::Error::other("read error")),
                    _ => BlockError::Invalid("DEVICE_GONE"),
                }
            })?;
            offset += chunk.len() as u64;
        }
        Ok(())
    }
}
