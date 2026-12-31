// SPDX-License-Identifier: GPL-3.0-or-later
//! Time limit for system calls that a failing device can block forever.
use std::{
    io::{Error, ErrorKind, Result},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

/// Calls that never came back keep their thread. Past this many, fail at once.
const MAX_STUCK: usize = 4;
static RUNNING_LATE: AtomicUsize = AtomicUsize::new(0);

/// Runs `call` on its own thread and gives up after `wait` with `TimedOut`.
/// The abandoned thread is left behind: a blocked system call cannot be killed.
pub fn bounded<T: Send + 'static>(
    wait: Duration,
    call: impl FnOnce() -> T + Send + 'static,
) -> Result<T> {
    if RUNNING_LATE.load(Ordering::Relaxed) >= MAX_STUCK {
        return Err(ErrorKind::TimedOut.into());
    }
    let (send, receive) = mpsc::channel();
    let late = std::sync::Arc::new(AtomicUsize::new(0));
    let seen = late.clone();
    std::thread::Builder::new()
        .name("bounded".into())
        .spawn(move || {
            let value = call();
            let _ = send.send(value);
            // 1 means the caller gave up and counted us.
            if seen.swap(2, Ordering::SeqCst) == 1 {
                RUNNING_LATE.fetch_sub(1, Ordering::Relaxed);
            }
        })?;
    receive.recv_timeout(wait).map_err(|e| match e {
        mpsc::RecvTimeoutError::Timeout => {
            RUNNING_LATE.fetch_add(1, Ordering::Relaxed);
            if late.swap(1, Ordering::SeqCst) == 2 {
                RUNNING_LATE.fetch_sub(1, Ordering::Relaxed);
            }
            Error::from(ErrorKind::TimedOut)
        }
        mpsc::RecvTimeoutError::Disconnected => Error::other("worker stopped"),
    })
}

#[test]
fn a_stuck_call_is_abandoned() {
    let start = std::time::Instant::now();
    let slow = bounded(Duration::from_millis(50), || {
        std::thread::sleep(Duration::from_millis(400))
    });
    assert_eq!(slow.unwrap_err().kind(), ErrorKind::TimedOut);
    assert!(start.elapsed() < Duration::from_millis(350));
    assert_eq!(bounded(Duration::from_secs(5), || 7).unwrap(), 7);
}
