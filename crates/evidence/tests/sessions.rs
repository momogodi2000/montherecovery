// SPDX-License-Identifier: GPL-3.0-or-later
use evidence::Store;
use recovery_core::block::MemSource;
use std::sync::atomic::AtomicU8;
fn fixture() -> MemSource {
    let mut bytes = vec![0; 2 << 20];
    for i in [0, 12345, 1048575] {
        bytes[i..i + 10].copy_from_slice(b"%PDF-1.4\n\n");
        bytes[i + 10..i + 15].copy_from_slice(b"%%EOF");
    }
    bytes[200..221].copy_from_slice(b"PRIVATE_PAYLOAD_11234");
    MemSource(bytes, 512)
}
#[test]
fn restart_resume_filter_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sessions.db");
    let disk = fixture();
    let mut store = Store::open(&file).unwrap();
    let id = store.create(&disk, "secret-path", "deep").unwrap();
    store
        .run(id, &disk, "secret-path", &AtomicU8::new(1), |_, _| {})
        .unwrap();
    assert_eq!(store.jobs().unwrap()[0].state, "paused");
    drop(store);
    let mut store = Store::open(&file).unwrap();
    assert_eq!(
        store.run(id, &disk, "changed", &AtomicU8::new(0), |_, _| {}),
        Err("IDENTITY_CHANGED")
    );
    store
        .run(id, &disk, "secret-path", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    let job = store.jobs().unwrap().remove(0);
    assert_eq!(
        (job.state.as_str(), job.offset, job.count),
        ("done", disk.0.len() as u64, 3)
    );
    let first = store.page(id, 0, "partial", "PDF", 2).unwrap();
    assert_eq!(first.len(), 2);
    let second = store.page(id, first[1].id, "", "", 500).unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(
        store.selected(id, second[0].id).unwrap().extents[0].offset,
        1048575
    );
    assert!(store.page(id, 0, "", "", 501).is_err());
    let raw = std::fs::read(&file).unwrap();
    assert!(!raw.windows(21).any(|w| w == b"PRIVATE_PAYLOAD_11234"));
    assert!(!raw.windows(11).any(|w| w == b"secret-path"));
    store.delete(id).unwrap();
    assert!(store.jobs().unwrap().is_empty());
    assert!(store.page(id, 0, "", "", 100).unwrap().is_empty());
}
#[test]
fn interrupted_checkpoint_replay_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sessions.db");
    let mut store = Store::open(&file).unwrap();
    let disk = fixture();
    let id = store.create(&disk, "1", "deep").unwrap();
    store
        .run(id, &disk, "1", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch("UPDATE jobs SET state='running'; UPDATE checkpoints SET offset=5678;")
        .unwrap();
    store.interrupt().unwrap();
    store
        .run(id, &disk, "1", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    assert_eq!(store.jobs().unwrap()[0].count, 3);
    let next = store.create(&disk, "2", "deep").unwrap();
    store
        .run(next, &disk, "2", &AtomicU8::new(2), |_, _| {})
        .unwrap();
    assert_eq!(store.jobs().unwrap()[0].state, "cancelled");
    assert!(store
        .run(next, &disk, "2", &AtomicU8::new(0), |_, _| {})
        .is_err());
}

#[test]
fn free_space_only_reads_an_unknown_medium_entirely() {
    let dir = tempfile::tempdir().unwrap();
    let disk = fixture();
    let mut store = Store::open(&dir.path().join("sessions.db")).unwrap();
    let id = store.create(&disk, "k", "deep").unwrap();
    store.restrict(id, &["free".into(), "pdf".into()]).unwrap();
    store
        .run(id, &disk, "k", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    // No allocation map can be read, so nothing may be skipped.
    assert_eq!(store.jobs().unwrap()[0].count, 3);
    assert!(store.folders(id).unwrap().is_empty());
}

#[test]
fn summary_counts_results_by_type() {
    let dir = tempfile::tempdir().unwrap();
    let disk = fixture();
    let mut store = Store::open(&dir.path().join("sessions.db")).unwrap();
    let id = store.create(&disk, "k", "deep").unwrap();
    store
        .run(id, &disk, "k", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    let summary = store.summary(id).unwrap();
    assert_eq!(summary.len(), 1);
    assert_eq!((summary[0].0.as_str(), summary[0].1), ("pdf", 3));
}

/// Reads like the fixture until the medium is pulled out, a third of the way in.
struct Unplugged(MemSource, std::sync::atomic::AtomicBool);
impl recovery_core::block::BlockSource for Unplugged {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn sector_size(&self) -> u32 {
        512
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), recovery_core::block::BlockError> {
        use std::sync::atomic::Ordering::Relaxed;
        // The session fingerprint reads 64 KiB samples; the scan reads windows.
        if self.1.load(Relaxed) && offset > 1 << 19 && buf.len() != 65536 {
            return Err(recovery_core::block::BlockError::Io(
                std::io::ErrorKind::NotFound.into(),
            ));
        }
        self.0.read_at(offset, buf)
    }
}

#[test]
fn a_removed_medium_keeps_results_and_resumes() {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("sessions.db")).unwrap();
    let disk = Unplugged(fixture(), AtomicBool::new(false));
    let id = store.create(&disk, "k", "deep").unwrap();
    disk.1.store(true, Relaxed);
    assert_eq!(
        store.run(id, &disk, "k", &AtomicU8::new(0), |_, _| {}),
        Err("DEVICE_GONE")
    );
    let job = store.jobs().unwrap().remove(0);
    assert_eq!(job.state, "interrupted");
    assert!(job.count >= 1, "{job:?}");
    disk.1.store(false, Relaxed);
    store
        .run(id, &disk, "k", &AtomicU8::new(0), |_, _| {})
        .unwrap();
    assert_eq!(store.jobs().unwrap()[0].count, 3);
}

#[test]
fn a_session_travels_as_a_file_and_stays_bound_to_its_medium() {
    use recovery_core::block::MemSource;
    let dir = tempfile::tempdir().unwrap();
    let mut data = vec![0; 1 << 20];
    data[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    let src = MemSource(data, 512);
    let mut store = evidence::Store::open(&dir.path().join("a.db")).unwrap();
    let job = store.create(&src, "key", "deep").unwrap();
    store
        .run(job, &src, "key", &Default::default(), |_, _| {})
        .unwrap();
    let file = store.export_session(job).unwrap();

    let mut other = evidence::Store::open(&dir.path().join("b.db")).unwrap();
    let copy = other.import_session(&file).unwrap();
    assert_eq!(other.summary(copy).unwrap(), store.summary(job).unwrap());
    assert!(other.checked(copy, &src, "key").is_ok());
    assert!(other.checked(copy, &src, "another medium").is_err());
    let first = other.page(copy, 0, "", "", 10).unwrap()[0].id;
    assert_eq!(other.indicators(copy, first).unwrap().fragments, 1);

    let text = String::from_utf8(file).unwrap();
    for hostile in [
        text.replace("\"monthe_session\":1", "\"monthe_session\":2"),
        text.replace("\"offset\":0,\"bytes\":", "\"offset\":99999999,\"bytes\":"),
        text.replace("\"mode\":\"deep\"", "\"mode\":\"deep\",\"run\":1"),
        "[]".into(),
    ] {
        assert_ne!(hostile, text);
        assert_eq!(other.import_session(hostile.as_bytes()), Err("BAD_REQUEST"));
    }
    assert_eq!(other.jobs().unwrap().len(), 1);
}
