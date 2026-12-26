// SPDX-License-Identifier: GPL-3.0-or-later
use recovery_core::{block::*, carve::carve, partition::*};

#[test]
fn invalid_geometry_and_windows_fail_closed() {
    for sector in [0, 1, 511, 513, 8192, u32::MAX] {
        let src = MemSource(vec![0; 4096], sector);
        assert!(check_gpt(&src).is_err());
        assert!(read_mbr(&src).is_err());
        assert!(volumes(&src).is_err());
    }
    for size in [0, 1, 7, usize::MAX] {
        assert!(carve(&MemSource(vec![0; 256], 512), size).is_err())
    }
}
#[test]
fn volume_is_confined() {
    let disk = MemSource((0..=255).collect(), 512);
    let volume = Volume::new(&disk, 5, 10).unwrap();
    let mut data = [0; 2];
    volume.read_at(8, &mut data).unwrap();
    assert_eq!(data, [13, 14]);
    assert!(volume.read_at(9, &mut data).is_err());
    assert!(Volume::new(&disk, u64::MAX, 3).is_err())
}
#[test]
fn standard_hash() {
    assert_eq!(
        sha256(&MemSource(b"abc".to_vec(), 512)).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
