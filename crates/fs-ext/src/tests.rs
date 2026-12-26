// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use block_io::MemSource;

fn filesystem(src: &MemSource) -> Fs<'_> {
    Fs {
        src,
        block: 1024,
        blocks: 8,
        table: 2048,
        inode_size: 256,
        descriptor: 64,
        per_group: 16,
        inodes: 16,
        seed: None,
    }
}
fn inode() -> [u8; 256] {
    let mut b = [0; 256];
    b[34] = 8;
    b[40..42].copy_from_slice(&0xf30au16.to_le_bytes());
    b[42] = 2;
    b[44] = 4;
    b[56] = 1;
    b[60] = 5;
    b[64] = 1;
    b[68] = 1;
    b[72] = 3;
    b
}
#[test]
fn extents_keep_logical_order_and_trim_final_block() {
    let src = MemSource(vec![0; 8192], 512);
    let fs = filesystem(&src);
    assert_eq!(
        fs.ranges(&inode(), 1029, None).unwrap(),
        vec![
            Extent {
                offset: 5120,
                bytes: 1024
            },
            Extent {
                offset: 3072,
                bytes: 5
            }
        ]
    )
}
#[test]
fn bad_depth_overlap_and_bounds_fail_closed() {
    let src = MemSource(vec![0; 8192], 512);
    let fs = filesystem(&src);
    for (at, val) in [(46, 6), (64, 0), (60, 8), (56, 0), (42, 5), (57, 129)] {
        let mut b = inode();
        b[at] = val;
        assert!(fs.ranges(&b, 1029, None).is_err());
    }
}
#[test]
fn extent_child_checksum_checked_before_use() {
    let mut src = MemSource(vec![0; 8192], 512);
    let mut b = inode();
    let child = &mut src.0[2048..3072];
    child[..60].copy_from_slice(&b[40..100]);
    child[4] = 84;
    let crc = crc(23, &child[..1020]);
    child[1020..].copy_from_slice(&crc.to_le_bytes());
    b[42] = 1;
    b[46] = 1;
    b[56] = 2;
    b[60] = 0;
    assert_eq!(
        filesystem(&src).ranges(&b, 1029, Some(23)).unwrap().len(),
        2
    );
    src.0[2169] ^= 1;
    assert!(filesystem(&src).ranges(&b, 1029, Some(23)).is_err())
}

#[test]
fn mutated_inodes_never_panic() {
    let src = MemSource(vec![0; 8192], 512);
    let fs = filesystem(&src);
    let mut seed = 0x853c_49e6_748f_ea9bu64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..20_000 {
        let mut b = inode();
        for _ in 0..1 + next() % 6 {
            let at = 32 + next() as usize % 100;
            b[at] = next() as u8;
        }
        let _ = fs.ranges(&b, next() % 8192, None);
    }
}
