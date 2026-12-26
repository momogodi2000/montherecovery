// SPDX-License-Identifier: GPL-3.0-or-later
use recovery_core::{block::*, carve::*, export::*, partition::*, probe::*};

use sanitize::*;
fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut body = kind.to_vec();
    body.extend(data);
    let mut v = (data.len() as u32).to_be_bytes().to_vec();
    v.extend(&body);
    v.extend(crc32(&body).to_be_bytes());
    v
}
fn png_file() -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
    v.extend(chunk(b"IDAT", &[7; 300]));
    v.extend(chunk(b"IEND", &[]));
    v
}
fn jpg_file() -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xDA, 0, 3, 9];
    v.extend([0x11; 200]);
    v.extend([0xFF, 0x00, 0x22, 0xFF, 0xD9]);
    v
}
fn mbr(parts: &[(u8, u32, u32)], sectors: usize) -> MemSource {
    let mut d = vec![0u8; sectors * 512];
    for (i, (k, s, n)) in parts.iter().enumerate() {
        let o = 446 + i * 16;
        d[o + 4] = *k;
        d[o + 8..o + 12].copy_from_slice(&s.to_le_bytes());
        d[o + 12..o + 16].copy_from_slice(&n.to_le_bytes());
    }
    d[510] = 0x55;
    d[511] = 0xAA;
    MemSource(d, 512)
}
fn gpt() -> Vec<u8> {
    let n = 128usize;
    let mut d = vec![0u8; n * 512];
    let table = vec![3u8; 128 * 128];
    for (lba, elba) in [(1usize, 2usize), (n - 1, n - 33)] {
        d[elba * 512..elba * 512 + table.len()].copy_from_slice(&table);
        let mut h = vec![0u8; 92];
        h[..8].copy_from_slice(b"EFI PART");
        h[12..16].copy_from_slice(&92u32.to_le_bytes());
        h[24..32].copy_from_slice(&(lba as u64).to_le_bytes());
        h[72..80].copy_from_slice(&(elba as u64).to_le_bytes());
        h[80..84].copy_from_slice(&128u32.to_le_bytes());
        h[84..88].copy_from_slice(&128u32.to_le_bytes());
        h[88..92].copy_from_slice(&crc32(&table).to_le_bytes());
        let c = crc32(&h);
        h[16..20].copy_from_slice(&c.to_le_bytes());
        d[lba * 512..lba * 512 + 92].copy_from_slice(&h);
    }
    d
}

#[test]
fn lecture_hors_limites_refusee() {
    let s = MemSource(vec![0; 1024], 512);
    let mut b = [0u8; 16];
    assert!(s.read_at(1008, &mut b).is_ok());
    assert!(s.read_at(1009, &mut b).is_err());
    assert!(s.read_at(u64::MAX - 3, &mut b).is_err());
}
#[test]
fn crc32_valeur_de_reference() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}
#[test]
fn mbr_valide() {
    let (p, a) = read_mbr(&mbr(&[(0x83, 1, 50), (0x07, 51, 40)], 100)).unwrap();
    assert_eq!((p.len(), a.len()), (2, 0));
}
#[test]
fn mbr_sans_signature() {
    let (p, a) = read_mbr(&MemSource(vec![0; 1024], 512)).unwrap();
    assert!(p.is_empty() && a == vec![Anomaly::MissingSignature]);
}
#[test]
fn mbr_chevauchement_et_debordement() {
    let (_, a) = read_mbr(&mbr(&[(0x83, 1, 60), (0x07, 50, 900)], 100)).unwrap();
    assert!(a.contains(&Anomaly::Overlap { a: 0, b: 1 }));
    assert!(a.contains(&Anomaly::OutOfDisk { index: 1 }));
}
#[test]
fn gpt_valide() {
    assert_eq!(
        check_gpt(&MemSource(gpt(), 512)).unwrap(),
        (GptState::Valid, GptState::Valid)
    );
}
#[test]
fn gpt_principale_corrompue_secours_valide() {
    let mut d = gpt();
    d[512 + 40] ^= 0xFF;
    assert_eq!(
        check_gpt(&MemSource(d, 512)).unwrap(),
        (GptState::BadHeaderCrc, GptState::Valid)
    );
}
#[test]
fn gpt_entrees_corrompues() {
    let mut d = gpt();
    d[1024] ^= 1;
    assert_eq!(
        check_gpt(&MemSource(d, 512)).unwrap().0,
        GptState::BadEntriesCrc
    );
}
#[test]
fn carving_png_et_jpeg_identiques_a_l_original() {
    let (p, j) = (png_file(), jpg_file());
    let mut d = vec![0u8; 10_000];
    d[1000..1000 + p.len()].copy_from_slice(&p);
    d[5000..5000 + j.len()].copy_from_slice(&j);
    let s = MemSource(d, 512);
    let c = carve(&s, 4096).unwrap();
    assert_eq!(c.len(), 2);
    for (k, original) in c.iter().zip([&p, &j]) {
        assert_eq!(k.confidence, Confidence::Validated);
        let mut out = vec![0u8; k.len as usize];
        s.read_at(k.offset, &mut out).unwrap();
        assert_eq!(&out, original);
    }
}
#[test]
fn carving_signature_a_cheval_sans_doublon() {
    let p = png_file();
    for shift in 0..12 {
        let mut d = vec![0u8; 4096];
        let at = 505 + shift;
        d[at..at + p.len()].copy_from_slice(&p);
        let c = carve(&MemSource(d, 512), 512).unwrap();
        assert_eq!(c.len(), 1, "decalage {shift}");
        assert_eq!(c[0].offset, at as u64);
    }
}
#[test]
fn carving_png_altere_ou_tronque_reste_partiel() {
    let mut p = png_file();
    p[60] ^= 1;
    assert_eq!(
        carve(&MemSource(p, 512), 4096).unwrap()[0].confidence,
        Confidence::Partial
    );
    let mut t = png_file();
    t.truncate(120);
    assert_eq!(
        carve(&MemSource(t, 512), 4096).unwrap()[0].confidence,
        Confidence::Partial
    );
}
#[test]
fn donnees_aleatoires_sans_panique() {
    let mut x = 0x9E37_79B9u32;
    for _ in 0..200 {
        let d: Vec<u8> = (0..4096)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            })
            .collect();
        let s = MemSource(d, 512);
        let _ = (read_mbr(&s), check_gpt(&s), probe(&s, 0), carve(&s, 777));
    }
}
#[test]
fn export_destination_identique_ou_pleine_refusee() {
    assert_eq!(
        check_destination("disk1", "disk1", 1, 9),
        Err(ExportError::SameDisk)
    );
    assert_eq!(
        check_destination("disk1", "disk2", 10, 9),
        Err(ExportError::NotEnoughSpace)
    );
    assert_eq!(check_destination("disk1", "disk2", 9, 9), Ok(()));
}
#[test]
fn export_noms_hostiles_neutralises() {
    assert_eq!(safe_name("../../etc/passwd"), "_.._etc_passwd");
    assert_eq!(safe_name("CON.txt"), "_CON.txt");
    assert_eq!(safe_name("com1"), "_com1");
    assert_eq!(safe_name("photo été.jpg"), "photo été.jpg");
    assert_eq!(safe_name("..."), "_");
}
fn id(serial: &str) -> Identity {
    Identity {
        model: "USB LABO".into(),
        serial: Some(serial.into()),
        size: 1000,
        ..Default::default()
    }
}
fn running() -> ErasePlan {
    let mut p = ErasePlan::new(id("A1"));
    p.apply(Event::Confirm {
        typed: "EFFACER USB LABO",
    });
    p.apply(Event::Lock { ok: true });
    assert_eq!(
        p.apply(Event::Revalidate { seen: &id("A1") }),
        State::Running
    );
    p
}
#[test]
fn effacement_nominal() {
    let mut p = running();
    p.apply(Event::Finished { errors: 0 });
    assert_eq!(
        p.apply(Event::Verified {
            covered: 1000,
            mismatches: 0
        }),
        State::VerifiedSuccess
    );
}
#[test]
fn effacement_disque_substitue_refuse() {
    let mut p = ErasePlan::new(id("A1"));
    p.apply(Event::Confirm {
        typed: "EFFACER USB LABO",
    });
    p.apply(Event::Lock { ok: true });
    assert_eq!(
        p.apply(Event::Revalidate { seen: &id("B2") }),
        State::Failed
    );
}
#[test]
fn effacement_jamais_succes_en_cas_d_incident() {
    let mut p = ErasePlan::new(id("A1"));
    assert_eq!(p.apply(Event::Confirm { typed: "oui" }), State::Failed);
    let mut p = ErasePlan::new(id("A1"));
    p.apply(Event::Confirm {
        typed: "EFFACER USB LABO",
    });
    assert_eq!(p.apply(Event::Lock { ok: false }), State::Failed);
    assert_eq!(
        running().apply(Event::Finished { errors: 1 }),
        State::Failed
    );
    assert_eq!(running().apply(Event::Interrupted), State::Indeterminate);
    let mut p = running();
    p.apply(Event::Finished { errors: 0 });
    assert_eq!(
        p.apply(Event::Verified {
            covered: 999,
            mismatches: 0
        }),
        State::Indeterminate
    );
    // Un état final ne peut plus évoluer.
    assert_eq!(
        p.apply(Event::Verified {
            covered: 1000,
            mismatches: 0
        }),
        State::Indeterminate
    );
}
#[test]
fn sondage_volumes_chiffres_et_inconnus() {
    let mut d = vec![0u8; 4096];
    assert_eq!(
        probe(&MemSource(d.clone(), 512), 0).unwrap(),
        FsKind::Unknown
    );
    d[..6].copy_from_slice(b"LUKS\xBA\xBE");
    assert_eq!(probe(&MemSource(d, 512), 0).unwrap(), FsKind::Luks);
}
#[test]
fn sondage_exfat_ntfs_fat32() {
    let boot = |tag: &[u8; 8]| {
        let mut d = vec![0u8; 4096];
        d[3..11].copy_from_slice(tag);
        d[510..512].copy_from_slice(&[0x55, 0xAA]);
        d
    };
    let kind = |d: Vec<u8>| probe(&MemSource(d, 512), 0).unwrap();
    assert_eq!(kind(boot(b"EXFAT   ")), FsKind::ExFat);
    assert_eq!(kind(boot(b"NTFS    ")), FsKind::Ntfs);
    let mut f = boot(b"MSDOS5.0");
    f[11..13].copy_from_slice(&512u16.to_le_bytes());
    f[13] = 8;
    f[36..40].copy_from_slice(&1000u32.to_le_bytes());
    assert_eq!(kind(f), FsKind::Fat32);
}
