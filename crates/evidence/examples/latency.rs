// SPDX-License-Identifier: GPL-3.0-or-later
//! Synthetic deep scan. Measure a control signal through persisted terminal state.
use evidence::Store;
use recovery_core::block::{BlockError, BlockSource};
use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant},
};

struct Synthetic;
impl BlockSource for Synthetic {
    fn len(&self) -> u64 {
        4 << 30
    }
    fn sector_size(&self) -> u32 {
        512
    }
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), BlockError> {
        self.check(offset, buf.len())?;
        buf.fill(0);
        Ok(())
    }
}

fn main() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Store::open(&dir.path().join("temporary.db")).unwrap();
    for (signal, state) in [(1, "paused"), (2, "cancelled")] {
        let id = db.create(&Synthetic, "synthetic", "deep").unwrap();
        let flag = AtomicU8::new(0);
        let delay = std::thread::scope(|scope| {
            let sender = scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                let start = Instant::now();
                flag.store(signal, Ordering::Release);
                start
            });
            db.run(id, &Synthetic, "synthetic", &flag, |_, _| {})
                .unwrap();
            let job = db.jobs().unwrap().into_iter().find(|j| j.id == id).unwrap();
            assert_eq!(job.state, state);
            sender.join().unwrap().elapsed()
        });
        println!("{state} {delay:?}");
        assert!(delay < Duration::from_secs(3));
    }
}
