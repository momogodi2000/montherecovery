// SPDX-License-Identifier: GPL-3.0-or-later
//! Native process checks and priority changes for disposable worker threads.
#[cfg(windows)]
pub fn standard_account() -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut token = std::ptr::null_mut();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut len = 0;
    let size = std::mem::size_of_val(&elevation) as u32;
    // SAFETY: query the current process only. Both output objects are sized and live
    // through the call. Close the owned handle exactly once on every successful open.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut elevation).cast(),
            size,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && len == size && elevation.TokenIsElevated == 0
    }
}

#[cfg(target_os = "linux")]
pub fn standard_account() -> bool {
    // SAFETY: geteuid has no pointer or lifetime requirements.
    unsafe { libc::geteuid() != 0 }
}

/// Where the operating system keeps its own tools, asked to the system itself.
#[cfg(windows)]
pub fn system_directory() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buffer = [0u16; 260];
    // SAFETY: the buffer is writable for the length given.
    let n = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    (n > 0 && n < buffer.len()).then(|| std::ffi::OsString::from_wide(&buffer[..n]).into())
}

/// What the operating system reports: "healthy", "warning", "failing" or "unknown".
/// Linux gives no SMART verdict to an ordinary account, so it is always "unknown" there.
#[cfg(windows)]
pub fn health(id: &str) -> &'static str {
    windows_inventory::health(id)
}
#[cfg(not(windows))]
pub fn health(_id: &str) -> &'static str {
    "unknown"
}

/// Keeps the computer from sleeping while the value lives, on the thread that made it.
#[must_use]
pub struct Awake {
    /// Linux: an inhibitor lock held by a child process until it is killed.
    #[cfg(target_os = "linux")]
    lock: Option<std::process::Child>,
}
impl Awake {
    #[cfg(windows)]
    pub fn new() -> Self {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };
        // SAFETY: takes flags only and affects the calling thread's power request.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        Self {}
    }
    /// Without systemd the system's own sleep policy applies.
    #[cfg(target_os = "linux")]
    pub fn new() -> Self {
        use std::process::{Command, Stdio};
        // `cat` ends by itself when our end of its input closes, even after a crash.
        let lock = Command::new("/usr/bin/systemd-inhibit")
            .args(["--what=sleep:idle", "--who=Monthe Recovery"])
            .args(["--why=Long operation", "/bin/cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        Self { lock }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn new() -> Self {
        Self {}
    }
}
impl Default for Awake {
    fn default() -> Self {
        Self::new()
    }
}
impl Drop for Awake {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
            // SAFETY: as above; clears this thread's request.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
        #[cfg(target_os = "linux")]
        if let Some(mut child) = self.lock.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

/// Only call from a dedicated thread. The priority lasts until that thread exits.
#[cfg(windows)]
pub fn lower_worker_priority() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    // SAFETY: the thread pseudo-handle is used immediately by its own thread.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) != 0 }
}
#[cfg(target_os = "linux")]
pub fn lower_worker_priority() -> bool {
    // SAFETY: on Linux id zero selects this thread and no pointers are passed.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) == 0 }
}

#[test]
fn dedicated_worker_can_lower_priority() {
    assert!(std::thread::spawn(lower_worker_priority).join().unwrap());
}

use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disk {
    pub id: String,
    pub model: String,
    pub serial: Option<String>,
    pub bus: String,
    pub bytes: u64,
    pub sector: u32,
    pub physical_sector: u32,
    pub volumes: Vec<PartitionInfo>,
    /// Holds the running system or its boot files.
    #[serde(default)]
    pub system: bool,
    #[serde(default)]
    pub read_only: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub id: String,
    pub bytes: u64,
    pub mounts: Vec<String>,
}

mod timeout;
mod volumes;
pub use timeout::bounded;
pub use volumes::{disk_details, volume_details, DiskDetail, VolumeDetail};
mod hotplug;
mod smart;
pub use hotplug::watch_drives;
pub use smart::{smart, Smart, Status};

#[cfg(windows)]
mod windows_disk;
#[cfg(windows)]
pub use windows_disk::{physical_disk, volume_in_use};
#[cfg(windows)]
mod windows_inventory;
/// A failing medium can make the storage service answer very late or never.
#[cfg(windows)]
pub fn inventory() -> std::io::Result<Vec<Disk>> {
    bounded(INVENTORY_WAIT, windows_inventory::inventory)?
}
#[cfg(windows)]
const INVENTORY_WAIT: std::time::Duration = std::time::Duration::from_secs(40);

#[cfg(target_os = "linux")]
mod linux_inventory;
#[cfg(target_os = "linux")]
pub use linux_inventory::inventory;

#[cfg(all(feature = "channel", target_os = "linux"))]
#[path = "linux_channel.rs"]
pub mod channel;
#[cfg(all(feature = "channel", windows))]
#[path = "windows_channel.rs"]
pub mod channel;
#[cfg(feature = "sandbox")]
pub mod sandbox;
