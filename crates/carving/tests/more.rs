// SPDX-License-Identifier: GPL-3.0-or-later
//! The 0.4.0 formats on synthetic bytes, and every validator against noise.
use block_io::MemSource;
use carving::{carve, Confidence};
use std::io::Write;

fn found(data: &[u8]) -> Vec<(u64, u64, &'static str, Confidence)> {
    let mut padded = vec![0; 512];
    padded.extend_from_slice(data);
    padded.extend_from_slice(&[0; 2048]);
    carve(&MemSource(padded, 512), 4096)
        .unwrap()
        .into_iter()
        .map(|c| (c.offset, c.len, c.ext, c.confidence))
        .collect()
}

fn check(data: &[u8], ext: &str) {
    assert_eq!(
        found(data),
        vec![(512, data.len() as u64, ext, Confidence::Validated)],
        "{ext}"
    );
}

fn le(v: &mut [u8], at: usize, value: u64, len: usize) {
    v[at..at + len].copy_from_slice(&value.to_le_bytes()[..len]);
}

#[test]
fn each_new_format_is_measured_exactly() {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&[7; 5000]).unwrap();
    check(&gz.finish().unwrap(), "gz");

    // One directory: width, height, one strip.
    let mut tif = vec![0; 70];
    tif[..4].copy_from_slice(b"II*\0");
    le(&mut tif, 4, 8, 4);
    le(&mut tif, 8, 4, 2);
    for (i, (tag, value)) in [(256, 2), (257, 2), (273, 62), (279, 8)].iter().enumerate() {
        let at = 10 + i * 12;
        le(&mut tif, at, *tag, 2);
        le(&mut tif, at + 2, 4, 2);
        le(&mut tif, at + 4, 1, 4);
        le(&mut tif, at + 8, *value, 4);
    }
    check(&tif, "tif");

    let mut mp3 = b"ID3\x03\0\0\0\0\0\x04abcd".to_vec();
    for _ in 0..4 {
        let mut frame = vec![0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
        mp3.extend(frame);
    }
    check(&mp3, "mp3");

    let mut mkv = vec![0x1a, 0x45, 0xdf, 0xa3, 0x8b, 0x42, 0x82, 0x88];
    mkv.extend(b"matroska");
    mkv.extend([0x18, 0x53, 0x80, 0x67, 0x85, 1, 2, 3, 4, 5]);
    check(&mkv, "mkv");

    let mut elf = vec![0; 200];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    le(&mut elf, 32, 64, 8); // program header table
    le(&mut elf, 54, 56, 2);
    le(&mut elf, 56, 1, 2);
    le(&mut elf, 64 + 8, 120, 8);
    le(&mut elf, 64 + 32, 80, 8);
    check(&elf, "elf");

    let mut pe = vec![0; 1024];
    pe[..2].copy_from_slice(b"MZ");
    le(&mut pe, 60, 128, 4);
    pe[128..132].copy_from_slice(b"PE\0\0");
    le(&mut pe, 134, 1, 2);
    le(&mut pe, 152 + 16, 512, 4);
    le(&mut pe, 152 + 20, 512, 4);
    check(&pe, "exe");

    let mut webp = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
    webp.extend(4u32.to_le_bytes());
    webp.extend([1, 2, 3, 4]);
    let size = webp.len() as u64 - 8;
    le(&mut webp, 4, size, 4);
    check(&webp, "webp");
}

/// Signatures followed by noise: no validator may panic, loop or overrun the medium.
#[test]
fn hostile_bytes_stay_inside_the_medium() {
    let heads: [&[u8]; 9] = [
        b"\x1f\x8b\x08\x00",
        b"II*\x00\x08\x00\x00\x00",
        b"MM\x00*\x00\x00\x00\x08",
        b"ID3\x04\x00\x00",
        b"\x1a\x45\xdf\xa3",
        b"\x7fELF\x02\x01\x01",
        b"MZ",
        b"RIFF",
        b"%PDF-1.7",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for round in 0..400 {
        let mut data = vec![0u8; 4096];
        for byte in &mut data {
            // Small values reach deeper into the parsers than uniform noise.
            let r = random();
            *byte = if round % 2 == 0 {
                r as u8
            } else {
                (r % 9) as u8
            };
        }
        let head = heads[round % heads.len()];
        data[..head.len()].copy_from_slice(head);
        if head == b"MZ" {
            le(&mut data, 60, 128, 4);
            data[128..132].copy_from_slice(b"PE\0\0");
        }
        for c in carve(&MemSource(data, 512), 4096).unwrap() {
            assert!(c.offset + c.len <= 4096, "round {round}: {c:?}");
        }
    }
}
