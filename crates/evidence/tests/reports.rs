// SPDX-License-Identifier: GPL-3.0-or-later
//! FOR-01/02, REC-05, DAT-02 and the version 1 to 2 migration.
use evidence::{report::Format, Store};
use recovery_core::block::MemSource;
use std::sync::atomic::AtomicU8;

/// Two identical PNG files and nothing else.
fn source() -> MemSource {
    let chunk = |kind: &[u8], data: &[u8]| {
        let mut body = kind.to_vec();
        body.extend(data);
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend(&body);
        out.extend(recovery_core::block::crc32(&body).to_be_bytes());
        out
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
    png.extend(chunk(b"IDAT", &[1, 2, 3]));
    png.extend(chunk(b"IEND", &[]));
    let mut data = vec![0; 1 << 16];
    for at in [1000, 30000] {
        data[at..at + png.len()].copy_from_slice(&png);
    }
    MemSource(data, 512)
}

#[test]
fn scan_groups_duplicates_and_reports_in_three_formats() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Store::open(&dir.path().join("s.db")).unwrap();
    let src = source();
    let id = db.create(&src, "image", "deep").unwrap();
    db.run(id, &src, "image", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    let rows = db.page(id, 0, "", "", 10).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.copies == 2 && r.sha256.is_some()));
    assert!(db
        .preview_sample(
            id,
            rows[0].id,
            &src,
            recovery_core::settings::ResourceMode::Eco
        )
        .unwrap()
        .0
        .starts_with(b"\x89PNG"));

    db.record_export(id, "C:/secret/photo.png", 60, Ok(&"a".repeat(64)))
        .unwrap();
    db.record_export(id, "other.png", 60, Err("NO_SPACE"))
        .unwrap();
    assert_eq!(
        db.report(id, Format::Json, "  ", true),
        Err("OPERATOR_REQUIRED")
    );
    let json: serde_json::Value =
        serde_json::from_slice(&db.report(id, Format::Json, "Testeur", true).unwrap()).unwrap();
    assert_eq!(json["operator"], "Testeur");
    assert_eq!(json["complete"], true);
    assert_eq!(json["total_candidates"], 2);
    assert_eq!(json["exports"][0]["name"], "<path>.png");
    assert_eq!(json["exports"][1]["error"], "NO_SPACE");
    assert!(json["reminders"][0].as_str().unwrap().contains("bloqueur"));
    let csv = db.report(id, Format::Csv, "=cmd", false).unwrap();
    let csv = String::from_utf8(csv).unwrap();
    assert!(csv.contains("\"'=cmd\"") && csv.contains("photo.png"));
    let pdf = db.report(id, Format::Pdf, "Testeur", true).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));

    assert_eq!(db.delete_all().unwrap(), 1);
    assert!(db.jobs().unwrap().is_empty() && db.exports(id).unwrap().is_empty());
}

#[test]
fn version_one_database_is_migrated_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(include_str!("../src/schema.sql"))
        .unwrap();
    conn.execute_batch(
        "INSERT INTO sources(fingerprint,geometry) VALUES ('f','{\"bytes\":512}');
         INSERT INTO jobs(source_id,kind,state,mode) VALUES (1,'scan','done','quick');
         INSERT INTO checkpoints VALUES (1,512,1);",
    )
    .unwrap();
    drop(conn);
    let db = Store::open(&path).unwrap();
    assert_eq!(db.jobs().unwrap().len(), 1);
    db.record_export(1, "a", 1, Err("EXISTS")).unwrap();
    drop(db);
    assert!(Store::open(&path).is_ok());
}

#[test]
fn unique_size_has_no_duplicate_digest_and_reader_sees_commits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let mut writer = Store::open(&path).unwrap();
    let reader = Store::open(&path).unwrap();
    let mut disk = source();
    disk.0[30000] = 0;
    let id = writer.create(&disk, "test", "deep").unwrap();
    assert_eq!(reader.jobs().unwrap()[0].state, "created");
    writer
        .run(id, &disk, "test", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    assert_eq!(reader.jobs().unwrap()[0].state, "done");
    let rows = reader.page(id, 0, "", "", 10).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].sha256.is_none());
    assert_eq!(rows[0].copies, 1);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let journal: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(journal, "wal");
}
