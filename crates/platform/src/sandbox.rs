// SPDX-License-Identifier: GPL-3.0-or-later
//! Fail closed before reading any user-controlled bytes.
use std::io::{Error, Result};

#[cfg(windows)]
pub fn restrict() -> Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree},
        Security::{Authorization::ConvertStringSidToSidW, *},
        System::{
            JobObjects::*,
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_PROCESS_TIME;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.BasicLimitInformation.PerProcessUserTimeLimit = 30_000_000;
    limits.ProcessMemoryLimit = 128 << 20;
    let low: Vec<u16> = "S-1-16-4096".encode_utf16().chain([0]).collect();
    // SAFETY: all API buffers are initialized and remain live for the calls.
    // The job applies only to this worker and stays in effect until process exit.
    // All native handles and the allocated SID are released after use.
    unsafe {
        let process = GetCurrentProcess();
        let job = CreateJobObjectW(null(), null());
        if job.is_null() {
            return Err(Error::last_os_error());
        }
        let assigned = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) != 0
            && AssignProcessToJobObject(job, process) != 0;
        let err = Error::last_os_error();
        CloseHandle(job);
        if !assigned {
            return Err(err);
        }
        let mut token = null_mut();
        if OpenProcessToken(process, TOKEN_ADJUST_DEFAULT | TOKEN_QUERY, &mut token) == 0 {
            return Err(Error::last_os_error());
        }
        let mut sid = null_mut();
        if ConvertStringSidToSidW(low.as_ptr(), &mut sid) == 0 {
            let err = Error::last_os_error();
            CloseHandle(token);
            return Err(err);
        }
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: sid,
                Attributes: 0x20,
            },
        };
        let ok = SetTokenInformation(
            token,
            TokenIntegrityLevel,
            (&raw const label).cast(),
            std::mem::size_of_val(&label) as u32 + GetLengthSid(sid),
        );
        let err = Error::last_os_error();
        LocalFree(sid);
        CloseHandle(token);
        if ok == 0 {
            return Err(err);
        }
    }
    Ok(())
}
#[cfg(target_os = "linux")]
pub fn restrict() -> Result<()> {
    // Landlock v1 filesystem access rights, including read, write, creation and removal.
    #[repr(C)]
    struct Rules {
        handled_access_fs: u64,
    }
    let mut rules = Rules {
        handled_access_fs: (1 << 13) - 1,
    };
    // SAFETY: applies only to the current child. Kernel receives a valid repr(C)
    // ruleset and exact length. The returned descriptor is closed after restriction.
    unsafe {
        for (which, value) in [
            (libc::RLIMIT_AS, 192 << 20),
            (libc::RLIMIT_CPU, 3),
            (libc::RLIMIT_NPROC, 0),
            (libc::RLIMIT_CORE, 0),
        ] {
            let limit = libc::rlimit {
                rlim_cur: value,
                rlim_max: value,
            };
            if libc::setrlimit(which, &limit) != 0 {
                return Err(Error::last_os_error());
            }
        }
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(Error::last_os_error());
        }
        let abi = libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<Rules>(),
            0usize,
            1u32,
        );
        if abi < 1 {
            return Err(Error::last_os_error());
        }
        if abi >= 2 {
            rules.handled_access_fs |= 1 << 13
        }
        if abi >= 3 {
            rules.handled_access_fs |= 1 << 14
        }
        let fd = libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &rules,
            std::mem::size_of_val(&rules),
            0u32,
        );
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        let rc = libc::syscall(libc::SYS_landlock_restrict_self, fd, 0u32);
        let err = Error::last_os_error();
        libc::close(fd as i32);
        if rc != 0 {
            return Err(err);
        }
    }
    Ok(())
}
