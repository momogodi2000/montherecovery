// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use block_io::{sha256, MemSource};

#[test]
fn interruption_then_verified_resume() {
    let dir = tempfile::tempdir().unwrap();
    let data = MemSource(vec![8; CHUNK + 1024], 512);
    let stop = capture(&data, "disk", dir.path(), |_| Err(invalid("cancel")));
    assert!(stop.is_err());
    assert!(!dir.path().join("image.raw").exists());
    assert!(matches!(
        capture(&data, "other", dir.path(), |_| Ok(())),
        Err(BlockError::Invalid("IDENTITY_CHANGED"))
    ));
    let report = capture(&data, "disk", dir.path(), |_| Ok(())).unwrap();
    assert!(report.complete);
    assert_eq!(report.resumed, CHUNK as u64);
    assert_eq!(report.sha256, sha256(&data).unwrap());
    assert_eq!(std::fs::read(dir.path().join("image.raw")).unwrap(), data.0);
}

#[test]
fn altered_checkpoint_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let data = MemSource(vec![42; 8192], 512);
    let _ = capture(&data, "disk", dir.path(), |_| Err(invalid("cancel")));
    std::fs::write(dir.path().join("0000000000000000.part"), [0; 8192]).unwrap();
    assert!(matches!(
        capture(&data, "disk", dir.path(), |_| Ok(())),
        Err(BlockError::Invalid("HASH_MISMATCH"))
    ));
    assert!(!dir.path().join("image.raw").exists());
}

struct BadSector(std::cell::Cell<usize>);
impl BlockSource for BadSector {
    fn len(&self) -> u64 {
        32768
    }
    fn sector_size(&self) -> u32 {
        512
    }
    fn read_at(&self, pos: u64, b: &mut [u8]) -> Result<()> {
        self.check(pos, b.len())?;
        b.fill(77);
        if pos < 8704 && pos + b.len() as u64 > 8192 {
            self.0.set(self.0.get() + 1);
            return Err(std::io::Error::other("read error").into());
        }
        Ok(())
    }
}
#[test]
fn bad_sector_gets_two_retries_and_incomplete_report() {
    let dir = tempfile::tempdir().unwrap();
    let src = BadSector(std::cell::Cell::new(0));
    let report = capture(&src, "disk", dir.path(), |_| Ok(())).unwrap();
    // The whole chunk, then its 64 KiB block, then the sector twice.
    assert_eq!(src.0.get(), 4);
    assert_eq!(
        report
            .map
            .iter()
            .map(|z| (z.offset, z.bytes, z.state))
            .collect::<Vec<_>>(),
        vec![
            (0, 8192, ZoneState::Good),
            (8192, 512, ZoneState::Unreadable),
            (8704, 32768 - 8704, ZoneState::Good),
        ]
    );
    assert!(!report.complete);
    assert_eq!(
        report.unreadable,
        vec![Extent {
            offset: 8192,
            bytes: 512
        }]
    );
    assert!(!dir.path().join("image.raw").exists());
    let mut expected = vec![77; 32768];
    expected[8192..8704].fill(0);
    assert_eq!(
        std::fs::read(dir.path().join("incomplete.raw")).unwrap(),
        expected
    );
    assert_eq!(report.sha256, sha256(&MemSource(expected, 512)).unwrap());
}

#[test]
fn a_resumed_image_does_not_read_bad_sectors_again() {
    let dir = tempfile::tempdir().unwrap();
    let src = BadSector(std::cell::Cell::new(0));
    // Stop after the second pass, before the image is published.
    let mut calls = 0;
    let stopped = capture(&src, "disk", dir.path(), |_| {
        calls += 1;
        if calls == 2 {
            Err(invalid("cancel"))
        } else {
            Ok(())
        }
    });
    assert!(stopped.is_err());
    let before = src.0.get();
    let report = capture(&src, "disk", dir.path(), |_| Ok(())).unwrap();
    assert_eq!(src.0.get(), before);
    assert_eq!(report.unreadable.len(), 1);
}
