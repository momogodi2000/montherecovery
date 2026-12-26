// SPDX-License-Identifier: GPL-3.0-or-later
//! Local one-instance byte pipe. The desktop is the server and never impersonates.
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, Error, ErrorKind, Read, Result, Write},
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, LocalFree, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING,
        INVALID_HANDLE_VALUE,
    },
    Security::{
        Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
        Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG},
        SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT,
    },
    System::{
        Pipes::*,
        Threading::{
            GetProcessId, OpenProcess, QueryFullProcessImageNameW,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
    UI::Shell::{
        SHGetFolderPathW, ShellExecuteExW, CSIDL_PROGRAM_FILES, SEE_MASK_NOCLOSEPROCESS,
        SHELLEXECUTEINFOW,
    },
};
fn denied() -> Error {
    Error::new(ErrorKind::PermissionDenied, "peer")
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn installed(name: &str) -> Result<PathBuf> {
    let mut buffer = [0u16; 260];
    // SAFETY: SHGetFolderPathW requires a writable MAX_PATH buffer.
    if unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_PROGRAM_FILES as i32,
            null_mut(),
            0,
            buffer.as_mut_ptr(),
        )
    } != 0
    {
        return Err(denied());
    }
    let n = buffer.iter().position(|v| *v == 0).ok_or_else(denied)?;
    Ok(PathBuf::from(OsString::from_wide(&buffer[..n]))
        .join("Monthe Recovery")
        .join(name))
}
fn require_path(path: &Path, expected: &Path) -> Result<()> {
    if path != expected || path.canonicalize()? != expected.canonicalize()? {
        return Err(denied());
    }
    Ok(())
}
fn require_peer(pipe: &File, server: bool, pid: u32, expected: &Path) -> Result<()> {
    let mut peer = 0;
    // SAFETY: the pipe handle remains owned by File and peer is a live DWORD.
    let success = unsafe {
        if server {
            GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut peer)
        } else {
            GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut peer)
        }
    };
    if success == 0 || peer == 0 || pid != peer {
        return Err(denied());
    }
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    // SAFETY: the process handle is closed exactly once. len matches the live buffer.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, peer);
        if process.is_null() {
            return Err(denied());
        }
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 || len as usize > buf.len() {
            return Err(denied());
        }
    }
    require_path(
        Path::new(&OsString::from_wide(&buf[..len as usize])),
        expected,
    )
}

/// How long to wait for the other side's next bytes, in seconds.
const READ_WAIT: u64 = 60;
/// A file system on a large medium can take minutes to write.
const FORMAT_WAIT: u64 = 900;

pub struct Channel(File, u64);
fn retry(timeout: u64, mut operation: impl FnMut() -> Result<usize>) -> Result<usize> {
    let limit = Instant::now() + Duration::from_secs(timeout);
    loop {
        match operation() {
            Err(e) if e.raw_os_error() == Some(ERROR_NO_DATA as i32) => {}
            Ok(0) => {}
            other => return other,
        }
        if Instant::now() >= limit {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
impl Read for Channel {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let wait = self.1;
        retry(wait, || self.0.read(buf))
    }
}
impl Write for Channel {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        retry(10, || self.0.write(&buf[..buf.len().min(65536)]))
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
fn pipe_name(token: &str) -> Result<String> {
    if token.len() != 32 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(denied());
    }
    Ok(format!(r"\\.\pipe\MontheRecovery-{token}"))
}

fn create(name: &str) -> Result<File> {
    let pipe = wide(name);
    let sddl = wide("D:P(A;;GA;;;OW)");
    let mut descriptor = null_mut();
    // SAFETY: both inputs are NUL-terminated. Windows allocates the descriptor,
    // which is copied during creation and freed on all paths after conversion.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut descriptor,
            null_mut(),
        ) == 0
        {
            return Err(Error::last_os_error());
        }
        let attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let handle = CreateNamedPipeW(
            pipe.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS | PIPE_NOWAIT,
            1,
            65536,
            65536,
            0,
            &attrs,
        );
        let err = Error::last_os_error();
        LocalFree(descriptor);
        if handle == INVALID_HANDLE_VALUE {
            return Err(err);
        }
        Ok(File::from_raw_handle(handle))
    }
}

fn elevate(path: &Path, token: &str) -> Result<u32> {
    let verb = wide("runas");
    let file = wide(path.to_str().ok_or_else(denied)?);
    let args = wide(&format!("{} {}", token, std::process::id()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        ..Default::default()
    };
    // SAFETY: argument buffers remain live and the returned process handle is closed.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return Err(Error::last_os_error());
        }
        let pid = GetProcessId(info.hProcess);
        CloseHandle(info.hProcess);
        if pid == 0 {
            return Err(denied());
        }
        Ok(pid)
    }
}

/// `Unsupported`: this copy is not the installed one, or the assistant is missing.
/// A refused UAC window keeps its native code (1223).
pub fn launch_reader() -> Result<Channel> {
    launch("monthe-reader.exe", READ_WAIT)
}

/// The assistant that writes a file system on a removable medium.
pub fn launch_formatter() -> Result<Channel> {
    launch("monthe-formatter.exe", FORMAT_WAIT)
}

fn launch(name: &str, wait: u64) -> Result<Channel> {
    let absent = |_| Error::from(ErrorKind::Unsupported);
    require_path(
        &std::env::current_exe()?,
        &installed("monthe-recovery.exe")?,
    )
    .map_err(absent)?;
    let helper = installed(name)?;
    if !helper.is_file() {
        return Err(ErrorKind::Unsupported.into());
    }
    let mut nonce = [0u8; 16];
    // SAFETY: the system RNG fills exactly the writable nonce buffer.
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            nonce.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(denied());
    }
    let token = nonce
        .into_iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    let pipe = create(&pipe_name(&token)?)?;
    let pid = elevate(&helper, &token)?;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        // SAFETY: the non-overlapped pipe is live, so no OVERLAPPED is required.
        if unsafe { ConnectNamedPipe(pipe.as_raw_handle(), null_mut()) } != 0 {
            break;
        }
        let err = Error::last_os_error();
        if err.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32) {
            break;
        }
        if err.raw_os_error() != Some(ERROR_PIPE_LISTENING as i32) {
            return Err(err);
        }
        if Instant::now() > deadline {
            return Err(ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    require_peer(&pipe, true, pid, &helper)?;
    Ok(Channel(pipe, wait))
}

pub fn connect_reader() -> Result<Channel> {
    connect("monthe-reader.exe")
}

pub fn connect_formatter() -> Result<Channel> {
    connect("monthe-formatter.exe")
}

fn connect(name: &str) -> Result<Channel> {
    require_path(&std::env::current_exe()?, &installed(name)?)?;
    let mut args = std::env::args().skip(1);
    let pipe = pipe_name(&args.next().ok_or_else(denied)?)?;
    let pid = args
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(denied)?;
    if args.next().is_some() {
        return Err(denied());
    }
    let pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
        .open(pipe)?;
    require_peer(&pipe, false, pid, &installed("monthe-recovery.exe")?)?;
    let mode = PIPE_NOWAIT;
    // SAFETY: mode is a live DWORD, the other optional input pointers are null.
    if unsafe { SetNamedPipeHandleState(pipe.as_raw_handle(), &mode, null(), null()) } == 0 {
        return Err(Error::last_os_error());
    }
    Ok(Channel(pipe, READ_WAIT))
}

#[test]
fn invalid_pipe_names() {
    assert!(pipe_name("../reader").is_err());
    assert!(pipe_name(&"z".repeat(32)).is_err());
    assert!(pipe_name(&"A".repeat(32)).is_ok());
}

#[test]
fn pipe_checks_both_peers_and_rejects_substitution() {
    let name = pipe_name(&format!("{:032x}", std::process::id())).unwrap();
    let server = create(&name).unwrap();
    assert!(create(&name).is_err());
    let client = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
        .open(&name)
        .unwrap();
    let exe = std::env::current_exe().unwrap();
    let pid = std::process::id();
    require_peer(&server, true, pid, &exe).unwrap();
    require_peer(&client, false, pid, &exe).unwrap();
    assert!(require_peer(&server, true, 0, &exe).is_err());
    assert!(require_peer(&server, true, pid, Path::new("other")).is_err());
    let mut server = Channel(server, READ_WAIT);
    let mut client = Channel(client, READ_WAIT);
    server.write_all(b"test").unwrap();
    let mut data = [0; 4];
    client.read_exact(&mut data).unwrap();
    assert_eq!(&data, b"test");
}
