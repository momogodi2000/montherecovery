// SPDX-License-Identifier: GPL-3.0-or-later
use block_io::{crc32, MemSource};
use carving::{carve, scan_selected, Confidence};

fn found(data: &[u8]) -> Vec<(u64, u64, &'static str, Confidence)> {
    let mut padded = vec![0; 3];
    padded.extend_from_slice(data);
    carve(&MemSource(padded, 512), 64)
        .unwrap()
        .into_iter()
        .map(|c| (c.offset, c.len, c.ext, c.confidence))
        .collect()
}

fn wave() -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&36u32.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

fn sqlite() -> Vec<u8> {
    let mut out = vec![0; 1024];
    out[..16].copy_from_slice(b"SQLite format 3\0");
    out[16..18].copy_from_slice(&512u16.to_be_bytes());
    out[21..24].copy_from_slice(&[64, 32, 32]);
    out[28..32].copy_from_slice(&2u32.to_be_bytes());
    out
}

fn seven_zip() -> Vec<u8> {
    let end = [1u8, 0];
    let mut start = Vec::new();
    start.extend_from_slice(&0u64.to_le_bytes());
    start.extend_from_slice(&(end.len() as u64).to_le_bytes());
    start.extend_from_slice(&crc32(&end).to_le_bytes());
    let mut out = b"7z\xbc\xaf\x27\x1c\x00\x04".to_vec();
    out.extend_from_slice(&crc32(&start).to_le_bytes());
    out.extend_from_slice(&start);
    out.extend_from_slice(&end);
    out
}

fn rar() -> Vec<u8> {
    let mut out = b"Rar!\x1a\x07\x01\x00".to_vec();
    // Main archive header, then end of archive: size, type, flags, one field.
    for header in [[3u8, 1, 0, 0], [3, 5, 0, 0]] {
        out.extend_from_slice(&crc32(&header).to_le_bytes());
        out.extend_from_slice(&header);
    }
    out
}

#[test]
fn structures_are_validated_and_truncation_is_reported() {
    for (file, ext) in [
        (wave(), "wav"),
        (sqlite(), "sqlite"),
        (seven_zip(), "7z"),
        (rar(), "rar"),
    ] {
        let len = file.len() as u64;
        assert_eq!(
            found(&file),
            [(3, len, ext, Confidence::Validated)],
            "{ext}"
        );
        let cut = found(&file[..file.len() - 1]);
        assert!(
            cut.iter().all(|c| c.3 == Confidence::Partial && c.1 < len),
            "{ext}"
        );
    }
}

#[test]
fn hostile_lengths_and_bad_checksums_are_bounded() {
    let mut huge = wave();
    huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(found(&huge)[0].3, Confidence::Partial);
    let mut bad = seven_zip();
    bad[12] ^= 1;
    assert!(found(&bad).is_empty());
    let mut bad = rar();
    bad[8] ^= 1;
    assert!(found(&bad).is_empty());
    let mut stale = sqlite();
    stale[24] = 9;
    assert!(found(&stale).is_empty());
    // Every prefix of every format must return without panicking.
    for file in [wave(), sqlite(), seven_zip(), rar()] {
        for n in 0..file.len() {
            found(&file[..n]);
        }
    }
}

#[test]
fn unselected_types_are_not_searched() {
    let mut data = wave();
    data.extend(seven_zip());
    let mut names = Vec::new();
    scan_selected(
        &MemSource(data, 512),
        64,
        0,
        &["7z".into()],
        |c| {
            names.push(c.ext);
            Ok(())
        },
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(names, ["7z"]);
}
