// SPDX-License-Identifier: GPL-3.0-or-later
use recovery_core::{
    block::{files::Entry, sha256, BlockSource, MemSource},
    quick,
};
fn u16at(b: &mut [u8], o: usize, n: u16) {
    b[o..o + 2].copy_from_slice(&n.to_le_bytes())
}
fn u32at(b: &mut [u8], o: usize, n: u32) {
    b[o..o + 4].copy_from_slice(&n.to_le_bytes())
}
fn fat() -> MemSource {
    let mut b = vec![0; 67000 * 512];
    u16at(&mut b, 11, 512);
    b[13] = 1;
    u16at(&mut b, 14, 32);
    b[16] = 2;
    u32at(&mut b, 32, 67000);
    u32at(&mut b, 36, 520);
    u32at(&mut b, 44, 2);
    b[510..512].copy_from_slice(&[0x55, 0xaa]);
    for off in [32 * 512, 552 * 512] {
        for (i, v) in [(2, 0xfffffff), (3, 5), (5, 0xfffffff)] {
            u32at(&mut b, off + 4 * i, v)
        }
    }
    let heap = &mut b[1072 * 512..];
    for (pos, name, c) in [(0, b"FRAGMENTTXT", 3), (32, b"\xe5ELETED TXT", 6)] {
        heap[pos..pos + 11].copy_from_slice(name);
        u16at(heap, pos + 26, c);
        u32at(heap, pos + 28, 600);
        u16at(heap, pos + 24, 0x5821);
    }
    heap[512..1024].fill(1);
    heap[1536..1624].fill(2);
    heap[2048..2648].fill(3);
    MemSource(b, 512)
}
fn exfat() -> MemSource {
    let mut b = vec![0; 128 * 512];
    b[3..11].copy_from_slice(b"EXFAT   ");
    u32at(&mut b, 72, 128);
    for (o, n) in [(80, 24), (84, 1), (88, 25), (92, 103), (96, 2)] {
        u32at(&mut b, o, n)
    }
    u16at(&mut b, 104, 256);
    b[108] = 9;
    b[110] = 1;
    b[510..512].copy_from_slice(&[0x55, 0xaa]);
    let mut sum = 0u32;
    for (i, x) in b[..11 * 512].iter().enumerate() {
        if i != 106 && i != 107 && i != 112 {
            sum = sum.rotate_right(1).wrapping_add(*x as u32)
        }
    }
    for i in 0..128 {
        u32at(&mut b, 11 * 512 + 4 * i, sum)
    }
    b.copy_within(..12 * 512, 12 * 512);
    for i in [2, 3] {
        u32at(&mut b, 24 * 512 + i * 4, u32::MAX)
    }
    let root = &mut b[25 * 512..];
    root[0] = 0x81;
    u32at(root, 20, 3);
    u32at(root, 24, 13);
    root[512] = 3;
    for (i, name) in ["été.txt", "lost.bin"].iter().enumerate() {
        let pos = 32 + 96 * i;
        let e = &mut root[pos..pos + 96];
        e[0] = 0x85;
        e[1] = 2;
        e[32] = 0xc0;
        e[33] = 3;
        e[35] = name.encode_utf16().count() as u8;
        u32at(e, 40, 600);
        u32at(e, 52, 4 + 2 * i as u32);
        u32at(e, 56, 600);
        e[64] = 0xc1;
        for (j, w) in name.encode_utf16().enumerate() {
            u16at(e, 66 + 2 * j, w)
        }
        let sum = e
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != 2 && *j != 3)
            .fold(0u16, |a, (_, b)| a.rotate_right(1).wrapping_add(*b as u16));
        u16at(e, 2, sum);
        if i == 1 {
            for j in [0, 32, 64] {
                e[j] &= 0x7f
            }
        } else {
            root[512] |= 12
        }
        let start = 1024 + 1024 * i;
        root[start..start + 600].fill((4 + i) as u8);
    }
    MemSource(b, 512)
}
fn entries(s: &MemSource) -> Vec<Entry> {
    let mut files = vec![];
    quick::list(s, &mut |e| {
        files.push(e);
        Ok(())
    })
    .unwrap();
    files
}
fn verify(s: &MemSource, file: &Entry, bytes: Vec<u8>) {
    let view = file.view(s).unwrap();
    let mut out = vec![0; bytes.len()];
    view.read_at(0, &mut out).unwrap();
    assert_eq!(out, bytes);
    assert_eq!(
        sha256(&view).unwrap(),
        sha256(&MemSource(bytes, 512)).unwrap()
    );
}
#[test]
fn fat32_fragmented_and_deleted() {
    let s = fat();
    let f = entries(&s);
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].path, "FRAGMENT.TXT");
    assert_eq!(f[0].extents.len(), 2);
    assert_eq!(f[0].modified.as_deref(), Some("2024-01-01T00:00:00"));
    verify(&s, &f[0], [vec![1; 512], vec![2; 88]].concat());
    assert!(f[1].deleted);
    verify(&s, &f[1], vec![3; 600]);
}
#[test]
fn fat32_reuse_copy_mismatch_cycle() {
    let mut s = fat();
    u32at(&mut s.0, 32 * 512 + 12, 3);
    assert!(entries(&s)[0].view(&s).is_err());
    u32at(&mut s.0, 552 * 512 + 12, 3);
    assert!(entries(&s)[0].view(&s).is_err());
    for off in [32 * 512, 552 * 512] {
        u32at(&mut s.0, off + 24, 0xfffffff)
    }
    assert!(entries(&s)[1].view(&s).is_err());
}
#[test]
fn exfat_backup_deleted_utf16_and_bitmap() {
    let mut s = exfat();
    s.0[400] ^= 1;
    let f = entries(&s);
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].path, "été.txt");
    verify(&s, &f[0], vec![4; 600]);
    assert!(f[1].deleted);
    verify(&s, &f[1], vec![5; 600]);
    s.0[26 * 512] |= 16;
    assert!(entries(&s)[1].view(&s).is_err());
}
#[test]
fn exfat_damaged_set_or_both_boot_regions() {
    for changes in [vec![400, 12 * 512 + 400], vec![25 * 512 + 32 + 66]] {
        let mut s = exfat();
        for i in changes {
            s.0[i] ^= 1
        }
        assert!(quick::list(&s, &mut |_| Ok(())).is_err())
    }
}

/// T06: damaged metadata must yield an error or a partial result, never a panic.
#[test]
fn mutated_fat_and_exfat_never_panic() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    // (image, start and length of the metadata worth damaging)
    for (mut s, regions) in [
        (fat(), vec![(0, 90), (32 * 512, 64), (1072 * 512, 96)]),
        (exfat(), vec![(0, 120), (24 * 512, 64), (25 * 512, 320)]),
    ] {
        let original = s.0.clone();
        for _ in 0..1500 {
            let mut touched = vec![];
            for _ in 0..1 + next() % 4 {
                let (start, len) = regions[next() as usize % regions.len()];
                let at = start + next() as usize % len;
                s.0[at] = match next() % 3 {
                    0 => 0,
                    1 => 0xff,
                    _ => next() as u8,
                };
                touched.push(at);
            }
            let mut files = vec![];
            let _ = quick::list(&s, &mut |e| {
                files.push(e);
                Ok(())
            });
            for file in files.iter().take(8) {
                if let Ok(view) = file.view(&s) {
                    let mut out = [0; 16];
                    let _ = view.read_at(0, &mut out);
                }
            }
            for at in touched {
                s.0[at] = original[at];
            }
        }
    }
}

#[test]
fn a_volume_whose_partition_table_is_gone_is_still_listed() {
    let volume = fat();
    let mut disk = vec![0; 1 << 20];
    disk.extend_from_slice(&volume.0);
    let disk = MemSource(disk, 512);
    let mut names = Vec::new();
    quick::list(&disk, &mut |e| {
        names.push((e.path.clone(), e.extents.first().map(|x| x.offset)));
        Ok(())
    })
    .unwrap();
    assert!(
        names.iter().any(|(n, _)| n.ends_with("FRAGMENT.TXT")),
        "{names:?}"
    );
    assert!(names.iter().all(|(_, at)| at.is_none_or(|a| a >= 1 << 20)));
    let report = recovery_core::diagnose::diagnose(&disk).unwrap();
    assert_eq!((report.table, report.volumes[0].start), ("lost", 1 << 20));
}
