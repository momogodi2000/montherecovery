// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use block_io::MemSource;

fn layout() -> Layout {
    Layout {
        cluster: 512,
        bytes: 16384,
        mft: 512,
        record: 1024,
    }
}

fn stream(tags: &[u8]) -> Vec<u8> {
    let mut a = vec![0; 64];
    a[24] = 1;
    a[32] = 64;
    for i in [40, 48, 56] {
        a[i..i + 8].copy_from_slice(&1024u64.to_le_bytes())
    }
    a.extend_from_slice(tags);
    a
}
#[test]
fn negative_delta_and_fragmented_stream() {
    let (_, runs) = layout()
        .runs(&stream(&[0x11, 1, 8, 0x11, 1, 0xfd, 0]))
        .unwrap();
    assert_eq!(
        runs,
        vec![
            Extent {
                offset: 4096,
                bytes: 512
            },
            Extent {
                offset: 2560,
                bytes: 512
            }
        ]
    )
}
#[test]
fn malformed_runs_are_rejected() {
    for tags in [
        &[0x11, 2, 0xff, 0][..],
        &[0x99, 0],
        &[0x11, 2, 31, 0],
        &[1, 2, 0],
        &[0x11, 2, 3],
        &[0x11, 1, 5, 0],
    ] {
        assert!(layout().runs(&stream(tags)).is_err())
    }
}
#[test]
fn resident_stream_restores_update_sequence_bytes() {
    let mut disk = vec![0; 2048];
    let r = &mut disk[512..1536];
    r[..4].copy_from_slice(b"FILE");
    r[4] = 48;
    r[6] = 3;
    r[20] = 56;
    r[24..28].copy_from_slice(&600u32.to_le_bytes());
    r[48..54].copy_from_slice(&[1, 2, 31, 32, 33, 34]);
    r[510..512].copy_from_slice(&[1, 2]);
    r[1022..1024].copy_from_slice(&[1, 2]);
    r[496..500].copy_from_slice(&6u32.to_le_bytes());
    r[500] = 28;
    r[508..510].copy_from_slice(&[29, 30]);
    r[512..514].copy_from_slice(&[33, 34]);
    let rec = Record::parse(r.to_vec()).unwrap();
    let src = MemSource(disk, 512);
    let table = Table {
        layout: layout(),
        src: &src,
        map: entry(
            1024,
            vec![Extent {
                offset: 512,
                bytes: 1024,
            }],
        ),
    };
    let file = table.inline(0, &rec, &rec.bytes[480..520]).unwrap();
    let mut out = [0; 6];
    file.view(&src).unwrap().read_at(0, &mut out).unwrap();
    assert_eq!(out, [29, 30, 31, 32, 33, 34]);
}
#[test]
fn fixup_mismatch_cannot_reach_attributes() {
    let mut r = vec![0; 1024];
    r[..4].copy_from_slice(b"FILE");
    r[4] = 48;
    r[6] = 3;
    r[20] = 56;
    r[24] = 88;
    r[48] = 7;
    assert!(matches!(
        Record::parse(r),
        Err(block_io::BlockError::Invalid("MFT fixup mismatch"))
    ))
}

#[test]
fn mutated_runs_and_records_never_panic() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..20_000 {
        let tags: Vec<u8> = (0..1 + next() % 24).map(|_| next() as u8).collect();
        let mut attribute = stream(&tags);
        let at = next() as usize % attribute.len();
        attribute[at] = next() as u8;
        let _ = layout().runs(&attribute);

        let mut record = vec![0; 1024];
        record[..4].copy_from_slice(b"FILE");
        record[4] = 48;
        record[6] = 3;
        record[20] = 56;
        record[24] = 88;
        for _ in 0..1 + next() % 6 {
            let at = 4 + next() as usize % 120;
            record[at] = next() as u8;
        }
        let _ = Record::parse(record);
    }
}
