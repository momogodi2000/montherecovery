// SPDX-License-Identifier: GPL-3.0-or-later
use block_io::{crc32, BlockSource, ImageSource};
use carving::{scan_within, Candidate, Confidence};
use std::io::Write;

fn block(kind: u8, flags: u16, extra: &[u8]) -> Vec<u8> {
    let mut b = vec![0, 0, kind];
    b.extend(flags.to_le_bytes());
    b.extend((7 + extra.len() as u16).to_le_bytes());
    b.extend(extra);
    let crc = crc32(&b[2..]) as u16;
    b[..2].copy_from_slice(&crc.to_le_bytes());
    b
}

fn found(bytes: &[u8], ranges: Option<&[(u64, u64)]>) -> Vec<Candidate> {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(bytes).unwrap();
    let src = ImageSource::open(file.path(), 512).unwrap();
    let mut out = vec![];
    scan_within(
        &src as &dyn BlockSource,
        4096,
        0,
        &["rar".into()],
        ranges,
        |c| {
            out.push(c);
            Ok(())
        },
        |_| Ok(()),
    )
    .unwrap();
    out
}

#[test]
fn rar4_and_free_ranges() {
    let mut rar = b"Rar!\x1a\x07\x00".to_vec();
    rar.extend(block(0x73, 0, &[0; 6]));
    rar.extend(block(0x74, 0x8000, &5u32.to_le_bytes()));
    rar.extend(b"hello");
    rar.extend(block(0x7b, 0x4000, &[]));
    let mut image = vec![0; 32768];
    for at in [100, 20000] {
        image[at..at + rar.len()].copy_from_slice(&rar);
    }
    let all = found(&image, None);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].len, rar.len() as u64);
    assert_eq!(all[0].confidence, Confidence::Validated);
    let free = found(&image, Some(&[(16384, 32768)]));
    assert_eq!(free.iter().map(|c| c.offset).collect::<Vec<_>>(), [20000]);
    assert!(found(&image, Some(&[])).is_empty());
    let mut broken = image.clone();
    broken[100 + 22] ^= 1; // the file header
    assert_eq!(found(&broken, None)[0].confidence, Confidence::Partial);
}
