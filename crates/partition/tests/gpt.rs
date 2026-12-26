// SPDX-License-Identifier: GPL-3.0-or-later
use block_io::{crc32, MemSource};
use partition::{check_gpt, volumes, GptState};

fn backup(end: u64) -> MemSource {
    let mut data = vec![0; 128 * 512];
    let mut table = vec![0; 128 * 128];
    table[0] = 1;
    table[16] = 2;
    table[32..40].copy_from_slice(&34u64.to_le_bytes());
    table[40..48].copy_from_slice(&end.to_le_bytes());
    data[95 * 512..127 * 512].copy_from_slice(&table);
    let h = &mut data[127 * 512..];
    h[..8].copy_from_slice(b"EFI PART");
    h[12..16].copy_from_slice(&92u32.to_le_bytes());
    for (pos, val) in [(24, 127u64), (32, 1), (40, 34), (48, 94), (72, 95)] {
        h[pos..pos + 8].copy_from_slice(&val.to_le_bytes())
    }
    for pos in [80, 84] {
        h[pos..pos + 4].copy_from_slice(&128u32.to_le_bytes());
    }
    h[88..92].copy_from_slice(&crc32(&table).to_le_bytes());
    let crc = crc32(&h[..92]);
    h[16..20].copy_from_slice(&crc.to_le_bytes());
    MemSource(data, 512)
}
#[test]
fn backup_only_and_crc_valid_out_of_range() {
    let disk = backup(94);
    assert_eq!(
        check_gpt(&disk).unwrap(),
        (GptState::BadSignature, GptState::Valid)
    );
    let parts = volumes(&disk).unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].sectors, 61);
    for end in [33, 95, u64::MAX] {
        let disk = backup(end);
        assert_eq!(check_gpt(&disk).unwrap().1, GptState::Valid);
        assert!(volumes(&disk).unwrap().is_empty());
    }
}
