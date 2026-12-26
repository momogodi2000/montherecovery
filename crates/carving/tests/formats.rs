// SPDX-License-Identifier: GPL-3.0-or-later
//! GIF, MP4, DOCX and XLSX (D1 p. 5) on synthetic bytes.
use block_io::MemSource;
use carving::{carve, Confidence};
use std::io::Write;

fn scan(data: &[u8]) -> Vec<(u64, u64, &'static str, Confidence)> {
    let mut padded = vec![0; 700];
    padded.extend_from_slice(data);
    padded.extend_from_slice(&[0; 300]);
    carve(&MemSource(padded, 512), 64)
        .unwrap()
        .into_iter()
        .map(|c| (c.offset, c.len, c.ext, c.confidence))
        .collect()
}

fn gif() -> Vec<u8> {
    let mut v = b"GIF89a\x01\x00\x01\x00\x80\x00\x00".to_vec();
    v.extend([0, 0, 0, 255, 255, 255]); // global color table
    v.extend(b"\x2C\0\0\0\0\x01\0\x01\0\x00\x02\x02\x44\x01\x00\x3B");
    v
}

fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = (body.len() as u32 + 8).to_be_bytes().to_vec();
    v.extend(kind);
    v.extend(body);
    v
}

fn le(v: &mut Vec<u8>, value: u32, bytes: usize) {
    v.extend(&value.to_le_bytes()[..bytes]);
}

/// Stored-method ZIP, optionally using data descriptors like streaming writers do.
fn zip(names: &[&str], streamed: bool) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    let body = b"<x/>";
    let crc = crc32fast::hash(body);
    let flags = if streamed { 8 } else { 0 };
    for name in names {
        let at = out.len() as u32;
        out.extend(b"PK\x03\x04");
        for (value, size) in [(20, 2), (flags, 2), (0, 2), (0, 4)] {
            le(&mut out, value, size);
        }
        for value in [crc, 4, 4] {
            le(&mut out, if streamed { 0 } else { value }, 4);
        }
        le(&mut out, name.len() as u32, 2);
        le(&mut out, 0, 2);
        out.write_all(name.as_bytes()).unwrap();
        out.extend(body);
        if streamed {
            out.extend(b"PK\x07\x08");
            for value in [crc, 4, 4] {
                le(&mut out, value, 4);
            }
        }
        dir.extend(b"PK\x01\x02");
        for (value, size) in [(20, 2), (20, 2), (flags, 2), (0, 2), (0, 4)] {
            le(&mut dir, value, size);
        }
        for value in [crc, 4, 4] {
            le(&mut dir, value, 4);
        }
        le(&mut dir, name.len() as u32, 2);
        for size in [2, 2, 2, 2, 4] {
            le(&mut dir, 0, size);
        }
        le(&mut dir, at, 4);
        dir.extend(name.as_bytes());
    }
    let (start, size) = (out.len() as u32, dir.len() as u32);
    out.extend(dir);
    out.extend(b"PK\x05\x06");
    for (value, bytes) in [
        (0, 4),
        (names.len() as u32, 2),
        (names.len() as u32, 2),
        (size, 4),
        (start, 4),
        (0, 2),
    ] {
        le(&mut out, value, bytes);
    }
    out
}

#[test]
fn gif_is_validated_to_its_trailer_and_truncation_is_partial() {
    let file = gif();
    assert_eq!(
        scan(&file),
        [(700, file.len() as u64, "gif", Confidence::Validated)]
    );
    let cut = scan(&file[..file.len() - 1]);
    assert_eq!(cut[0].3, Confidence::Partial);
}

#[test]
fn mp4_needs_movie_and_data_boxes() {
    let mut file = atom(b"ftyp", b"isom\0\0\0\x01mp42");
    file.extend(atom(b"moov", &[1; 40]));
    file.extend(atom(b"mdat", &[2; 100]));
    assert_eq!(
        scan(&file),
        [(700, file.len() as u64, "mp4", Confidence::Validated)]
    );
    let header_only = atom(b"ftyp", b"isom\0\0\0\x01mp42");
    assert_eq!(scan(&header_only)[0].3, Confidence::Partial);
}

#[test]
fn office_packages_are_named_by_content_with_or_without_descriptors() {
    for streamed in [false, true] {
        for (part, ext) in [
            ("word/document.xml", "docx"),
            ("xl/workbook.xml", "xlsx"),
            ("notes.txt", "zip"),
        ] {
            let file = zip(&["[Content_Types].xml", part], streamed);
            assert_eq!(
                scan(&file),
                [(700, file.len() as u64, ext, Confidence::Validated)],
                "{part} streamed={streamed}"
            );
        }
    }
}

/// PERF-05: thousands of headers without an end marker must not each rescan the support.
#[test]
fn stray_pdf_headers_are_read_once() {
    use block_io::{BlockError, BlockSource, MemSource};
    use std::cell::Cell;
    struct Counted(MemSource, Cell<u64>);
    impl BlockSource for Counted {
        fn len(&self) -> u64 {
            self.0.len()
        }
        fn sector_size(&self) -> u32 {
            512
        }
        fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), BlockError> {
            self.1.set(self.1.get() + buf.len() as u64);
            self.0.read_at(offset, buf)
        }
    }
    let mut data = vec![0; 4 << 20];
    for at in (0..data.len()).step_by(1024) {
        data[at..at + 9].copy_from_slice(b"%PDF-1.7\n");
    }
    let src = Counted(MemSource(data, 512), Cell::new(0));
    let found = carving::carve(&src, 1 << 20).unwrap();
    assert_eq!(found.len(), 4096);
    assert!(
        src.1.get() < 4 * src.len(),
        "read {} bytes for {}",
        src.1.get(),
        src.len()
    );
}
