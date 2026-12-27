// SPDX-License-Identifier: GPL-3.0-or-later
//! Signatures the user adds in a small TOML file. Data only: nothing in it is run.
//!
//! ```toml
//! [[signature]]
//! ext = "abc"
//! header = "41 42 43 44"
//! footer = "5a 5a"      # optional
//! max_size = 1048576
//! ```
use super::{Confidence, MAX_FILE};
use block_io::{BlockError, BlockSource};
use serde::Deserialize;
use std::sync::OnceLock;

pub const MAX_HEADER: usize = 16;
const MAX_SIGNATURES: usize = 32;
const MAX_TEXT: usize = 16 << 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub ext: &'static str,
    pub header: Vec<u8>,
    pub footer: Vec<u8>,
    pub max_size: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    signature: Vec<Entry>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    ext: String,
    header: String,
    #[serde(default)]
    footer: String,
    max_size: u64,
}

fn hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if digits.len() % 2 != 0 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
        .collect()
}

/// Checks the whole file; one bad entry refuses all of it.
pub fn parse(text: &str) -> Result<Vec<Signature>, &'static str> {
    if text.len() > MAX_TEXT {
        return Err("signature file too large");
    }
    let file: File = toml::from_str(text).map_err(|_| "signature file is not valid")?;
    if file.signature.len() > MAX_SIGNATURES {
        return Err("too many signatures");
    }
    file.signature
        .into_iter()
        .map(|e| {
            let header = hex(&e.header).ok_or("header is not hexadecimal")?;
            let footer = hex(&e.footer).ok_or("footer is not hexadecimal")?;
            // Short headers would match everywhere.
            if !(4..=MAX_HEADER).contains(&header.len()) || footer.len() > MAX_HEADER {
                return Err("header needs 4 to 16 bytes, footer at most 16");
            }
            if !(1..=8).contains(&e.ext.len())
                || !e
                    .ext
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            {
                return Err("extension needs 1 to 8 lowercase letters or digits");
            }
            if e.max_size == 0 || e.max_size > MAX_FILE {
                return Err("max_size is out of range");
            }
            Ok(Signature {
                // Loaded once per process and bounded, so keeping it is cheap.
                ext: Box::leak(e.ext.into_boxed_str()),
                header,
                footer,
                max_size: e.max_size,
            })
        })
        .collect()
}

static INSTALLED: OnceLock<Vec<Signature>> = OnceLock::new();

/// Sets the signatures for this process. Only the first call counts.
pub fn install(signatures: Vec<Signature>) {
    let _ = INSTALLED.set(signatures);
}

pub(crate) fn installed() -> &'static [Signature] {
    INSTALLED.get().map_or(&[], Vec::as_slice)
}

impl Signature {
    /// Up to the footer when there is one; otherwise the maximum size, marked partial.
    pub(crate) fn measure(
        &self,
        src: &dyn BlockSource,
        start: u64,
    ) -> Result<(u64, Confidence), BlockError> {
        let limit = (src.len() - start).min(self.max_size);
        if !self.footer.is_empty() {
            let finder = memchr::memmem::Finder::new(&self.footer);
            let mut buf = vec![0; 65536];
            let mut at = self.header.len() as u64;
            while at + (self.footer.len() as u64) <= limit {
                let n = (limit - at).min(buf.len() as u64) as usize;
                src.read_at(start + at, &mut buf[..n])?;
                if let Some(found) = finder.find(&buf[..n]) {
                    let end = at + (found + self.footer.len()) as u64;
                    return Ok((end, Confidence::Validated));
                }
                at += (n - (self.footer.len() - 1)) as u64;
            }
        }
        Ok((limit, Confidence::Partial))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_is_checked_entry_by_entry() {
        let good = "[[signature]]\next='abc'\nheader='41 42 43 44'\nfooter='5a5a'\nmax_size=100\n";
        let list = parse(good).unwrap();
        assert_eq!(list[0].header, b"ABCD");
        let src = block_io::MemSource(b"ABCD....ZZ......".to_vec(), 512);
        assert_eq!(
            list[0].measure(&src, 0).unwrap(),
            (10, Confidence::Validated)
        );
        for bad in [
            good.replace("41 42 43 44", "41"),
            good.replace("'abc'", "'../x'"),
            good.replace("100", "0"),
            good.replace("5a5a", "zz"),
            format!("{good}run='x'\n"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }
}
