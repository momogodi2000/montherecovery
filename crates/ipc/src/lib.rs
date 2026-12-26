// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded local control frames. A separate length-prefixed binary frame follows
//! a successful read header so a 1 MiB read never expands into a JSON byte array.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{self, Read, Write};

pub const MAX_REQUEST: usize = 4096;
pub const MAX_DATA: usize = 1 << 20;
pub const MAX_REPLY: usize = MAX_DATA + MAX_REQUEST;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Error {
    Protocol,
    Oversized,
    Replay,
    Version,
    Timeout,
    Disconnected,
    WrongPeer,
    UnknownDevice,
    IdentityChanged,
    OutOfBounds,
    AccessDenied,
    ReadError,
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Self::Timeout,
            _ => Self::Disconnected,
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope<C> {
    pub v: u8,
    pub seq: u64,
    pub cmd: C,
    pub params: serde_json::Value,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply<T> {
    pub v: u8,
    pub seq: u64,
    pub result: std::result::Result<T, Error>,
}

#[derive(Default)]
pub struct Sequence(u64);
impl Sequence {
    pub fn accept(&mut self, v: u8, seq: u64) -> Result<()> {
        if v != 1 {
            return Err(Error::Version);
        }
        if seq <= self.0 {
            return Err(Error::Replay);
        }
        self.0 = seq;
        Ok(())
    }
}

fn length(reader: &mut impl Read, max: usize) -> Result<usize> {
    let mut prefix = [0; 4];
    reader.read_exact(&mut prefix)?;
    match u32::from_le_bytes(prefix) as usize {
        0 => Err(Error::Protocol),
        n if n > max => Err(Error::Oversized),
        n => Ok(n),
    }
}

pub fn receive<T: DeserializeOwned>(reader: &mut impl Read, max: usize) -> Result<T> {
    let mut bytes = vec![0; length(reader, max.min(MAX_REPLY))?];
    reader.read_exact(&mut bytes)?;
    serde_json::from_slice(&bytes).map_err(|_| Error::Protocol)
}
pub fn send<T: Serialize>(writer: &mut impl Write, value: &T, max: usize) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|_| Error::Protocol)?;
    frame(writer, &bytes, max.min(MAX_REPLY))
}
fn frame(writer: &mut impl Write, bytes: &[u8], max: usize) -> Result<()> {
    if bytes.is_empty() || bytes.len() > max {
        return Err(Error::Oversized);
    }
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(bytes)?;
    writer.flush()?;
    Ok(())
}
pub fn send_data(writer: &mut impl Write, bytes: &[u8]) -> Result<()> {
    frame(writer, bytes, MAX_DATA)
}
pub fn receive_data(reader: &mut impl Read, out: &mut [u8]) -> Result<()> {
    if length(reader, MAX_DATA)? != out.len() {
        return Err(Error::Protocol);
    }
    reader.read_exact(out)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_replay_and_version() {
        let mut seq = Sequence::default();
        seq.accept(1, 3).unwrap();
        assert_eq!(seq.accept(1, 3), Err(Error::Replay));
        assert_eq!(seq.accept(1, 2), Err(Error::Replay));
        assert_eq!(seq.accept(2, 4), Err(Error::Version));
        seq.accept(1, 4).unwrap();
    }
    #[test]
    fn bounded_before_allocation() {
        for (size, err) in [
            (0u32, Error::Protocol),
            (4097, Error::Oversized),
            (u32::MAX, Error::Oversized),
            (1, Error::Disconnected),
        ] {
            assert_eq!(
                receive::<u32>(&mut size.to_le_bytes().as_slice(), MAX_REQUEST),
                Err(err)
            );
        }
        let mut buf = vec![];
        send_data(&mut buf, &[7; 5]).unwrap();
        assert_eq!(
            receive_data(&mut buf.as_slice(), &mut [0; 4]),
            Err(Error::Protocol)
        );
    }
    #[test]
    fn timeout_and_invalid_json() {
        struct Stall;
        impl Read for Stall {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::TimedOut.into())
            }
        }
        assert_eq!(receive::<u32>(&mut Stall, MAX_REQUEST), Err(Error::Timeout));
        let mut buf = vec![];
        frame(&mut buf, b"{", 4096).unwrap();
        assert_eq!(
            receive::<u32>(&mut buf.as_slice(), MAX_REQUEST),
            Err(Error::Protocol)
        );
    }
}
