// SPDX-License-Identifier: GPL-3.0-or-later
//! The system tells us when a drive or a volume comes or goes. No timer, no polling.

type Listener = Box<dyn Fn() + Send + Sync>;

/// Calls `changed` for every arrival or removal, for the life of the process.
/// One change usually arrives as a burst of calls. False when the system refused.
#[cfg(windows)]
pub fn watch_drives(changed: impl Fn() + Send + Sync + 'static) -> bool {
    use windows_sys::Win32::{
        Devices::DeviceAndDriverInstallation::{
            CM_Register_Notification, CM_NOTIFY_ACTION, CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL,
            CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER,
            CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CR_SUCCESS, HCMNOTIFICATION,
        },
        System::Ioctl::{GUID_DEVINTERFACE_DISK, GUID_DEVINTERFACE_VOLUME},
    };
    unsafe extern "system" fn notice(
        _: HCMNOTIFICATION,
        context: *const core::ffi::c_void,
        action: CM_NOTIFY_ACTION,
        _: *const CM_NOTIFY_EVENT_DATA,
        _: u32,
    ) -> u32 {
        if action == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL
            || action == CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL
        {
            // SAFETY: the context is the listener leaked below; it is never freed.
            let changed = unsafe { &*context.cast::<Listener>() };
            // A panic must not unwind into the system.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(changed));
        }
        0
    }
    let listener: *const Listener = Box::leak(Box::new(Box::new(changed) as Listener));
    let mut all = true;
    for class in [GUID_DEVINTERFACE_DISK, GUID_DEVINTERFACE_VOLUME] {
        let mut filter = CM_NOTIFY_FILTER {
            cbSize: std::mem::size_of::<CM_NOTIFY_FILTER>() as u32,
            FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
            ..Default::default()
        };
        filter.u.DeviceInterface.ClassGuid = class;
        let mut handle = std::ptr::null_mut();
        // SAFETY: the filter lives through the call, the callback matches the expected
        // signature, the context outlives the registration and the handle is writable.
        // Registrations are released by the system when the process ends.
        let result = unsafe {
            CM_Register_Notification(&filter, listener.cast(), Some(notice), &mut handle)
        };
        all &= result == CR_SUCCESS;
    }
    all
}

/// Kernel uevents are multicast to any local listener; no privilege is needed.
#[cfg(target_os = "linux")]
pub fn watch_drives(changed: impl Fn() + Send + Sync + 'static) -> bool {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    // SAFETY: plain socket creation; the descriptor is owned immediately below.
    let raw = unsafe {
        libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
            libc::NETLINK_KOBJECT_UEVENT,
        )
    };
    if raw < 0 {
        return false;
    }
    // SAFETY: a fresh descriptor that nothing else owns.
    let socket = unsafe { OwnedFd::from_raw_fd(raw) };
    // SAFETY: an all-zero netlink address is valid before the fields are set.
    let mut address: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    address.nl_family = libc::AF_NETLINK as libc::sa_family_t;
    address.nl_groups = 1;
    // SAFETY: the address is initialised and its exact size is passed.
    let bound = unsafe {
        libc::bind(
            socket.as_raw_fd(),
            (&raw const address).cast(),
            std::mem::size_of_val(&address) as libc::socklen_t,
        )
    };
    if bound != 0 {
        return false;
    }
    let changed: Listener = Box::new(changed);
    std::thread::Builder::new()
        .name("hotplug".into())
        .spawn(move || {
            let mut message = [0u8; 8192];
            loop {
                // SAFETY: the buffer is writable for the length given.
                let read = unsafe {
                    libc::recv(
                        socket.as_raw_fd(),
                        message.as_mut_ptr().cast(),
                        message.len(),
                        0,
                    )
                };
                match usize::try_from(read) {
                    Ok(n) if n > 0 && block_event(&message[..n]) => changed(),
                    Ok(0) => break,
                    Ok(_) => {}
                    // An overflow lost messages: something changed.
                    Err(_) => match std::io::Error::last_os_error().raw_os_error() {
                        Some(libc::ENOBUFS) => changed(),
                        Some(libc::EINTR) => {}
                        _ => break,
                    },
                }
            }
        })
        .is_ok()
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn watch_drives(_: impl Fn() + Send + Sync + 'static) -> bool {
    false
}

/// A uevent is a list of NUL-terminated `KEY=value` fields.
#[cfg(any(target_os = "linux", test))]
fn block_event(message: &[u8]) -> bool {
    message.split(|b| *b == 0).any(|f| f == b"SUBSYSTEM=block")
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_block_uevents_count() {
        assert!(super::block_event(b"add@/x\0ACTION=add\0SUBSYSTEM=block\0"));
        assert!(!super::block_event(b"add@/x\0SUBSYSTEM=usb\0"));
        assert!(!super::block_event(b""));
    }

    #[cfg(windows)]
    #[test]
    fn the_system_accepts_the_registration() {
        assert!(super::watch_drives(|| {}));
    }
}
