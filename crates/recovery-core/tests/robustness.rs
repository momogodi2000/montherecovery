// SPDX-License-Identifier: GPL-3.0-or-later
//! T06: hostile or truncated input. Each parser must return, without panic or overflow.
//! Seeded, so a failure is reproducible. Built with overflow checks (test profile).
use recovery_core::{block::MemSource, carve, diagnose::diagnose, quick};

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn exercise(data: Vec<u8>) {
    let src = MemSource(data, 512);
    let _ = diagnose(&src);
    let _ = quick::list(&src, &mut |_| Ok(()));
    let _ = carve::carve(&src, 4096);
}

#[test]
fn random_headers_after_every_known_magic() {
    let magics: [(usize, &[u8]); 13] = [
        (3, b"NTFS    "),
        (3, b"EXFAT   "),
        (82, b"FAT32   "),
        (1080, &[0x53, 0xef]),
        (512, b"EFI PART"),
        (0, b"\x89PNG\r\n\x1a\n"),
        (0, b"\xff\xd8\xff\xe0"),
        (0, b"%PDF-1.7\n"),
        (600, b"PK\x05\x06"),
        (0, b"PK\x03\x04"),
        (0, b"GIF89a"),
        (4, b"ftyp"),
        (0, b""),
    ];
    let mut random = Random(0x1234_5678_9abc_def1);
    for round in 0..600 {
        let (at, magic) = magics[round % magics.len()];
        let mut data = vec![0u8; 512 * (1 + random.next() as usize % 16)];
        for byte in data.iter_mut() {
            let value = random.next();
            // Small values reach deeper than noise, large ones probe overflows.
            *byte = match value % 4 {
                0 => 0,
                1 => (value >> 8) as u8 % 8,
                2 => 0xff,
                _ => (value >> 8) as u8,
            };
        }
        if at + magic.len() <= data.len() {
            data[at..at + magic.len()].copy_from_slice(magic);
        }
        if data.len() > 512 {
            data[510..512].copy_from_slice(&[0x55, 0xaa]);
        }
        exercise(data);
    }
}

#[test]
fn truncated_images() {
    let mut data = vec![0u8; 4096];
    data[3..11].copy_from_slice(b"NTFS    ");
    data[510..512].copy_from_slice(&[0x55, 0xaa]);
    data[1080..1082].copy_from_slice(&[0x53, 0xef]);
    for len in (512..=4096).step_by(512) {
        exercise(data[..len].to_vec());
    }
}
