// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop listens in its own private runtime directory. pkexec starts the client.
use std::{
    fs::{self, Permissions},
    io::{Error, ErrorKind, Result},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const READER: &str = "/usr/lib/monthe-recovery/monthe-reader";
const FORMATTER: &str = "/usr/lib/monthe-recovery/monthe-formatter";
const DESKTOP: &str = "/usr/bin/monthe-recovery";
/// How long the application waits for an answer. A damaged area can be slow.
const IDLE: Duration = Duration::from_secs(180);
/// A file system on a large medium can take minutes to write.
const FORMAT_WAIT: Duration = Duration::from_secs(900);
pub type Channel = UnixStream;

fn denied() -> Error {
    Error::new(ErrorKind::PermissionDenied, "peer")
}
fn check_binary(path: &Path, expected: &str) -> Result<()> {
    let actual = fs::canonicalize(path)?;
    if actual != Path::new(expected) {
        return Err(denied());
    }
    for ancestor in actual.ancestors() {
        let meta = fs::metadata(ancestor)?;
        if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
            return Err(denied());
        }
    }
    Ok(())
}

fn verify(stream: &UnixStream, pid: u32, uid: u32) -> Result<()> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of_val(&cred) as libc::socklen_t;
    // SAFETY: the stream keeps its fd alive, and both output pointers refer to
    // initialized writable memory with the advertised size and alignment.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut len,
        )
    };
    if rc != 0
        || len as usize != std::mem::size_of_val(&cred)
        || cred.pid <= 0
        || cred.pid as u32 != pid
        || cred.uid != uid
    {
        return Err(denied());
    }
    stream.set_read_timeout(Some(IDLE))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    Ok(())
}

/// `Unsupported`: this copy is not the packaged one, or the assistant is missing.
/// `Interrupted`: polkit was dismissed or refused.
pub fn launch_reader() -> Result<Channel> {
    launch(READER)
}

/// The assistant that writes a file system on a removable medium.
pub fn launch_formatter() -> Result<Channel> {
    let channel = launch(FORMATTER)?;
    channel.set_read_timeout(Some(FORMAT_WAIT))?;
    Ok(channel)
}

fn launch(helper: &str) -> Result<Channel> {
    let absent = |_| Error::from(ErrorKind::Unsupported);
    check_binary(&std::env::current_exe()?, DESKTOP).map_err(absent)?;
    check_binary(Path::new(helper), helper).map_err(absent)?;
    // SAFETY: geteuid returns a scalar without dereferencing caller memory.
    let uid = unsafe { libc::geteuid() };
    let root = format!("/run/user/{uid}");
    let meta = fs::symlink_metadata(&root)?;
    if uid == 0 || !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
        return Err(denied());
    }
    let dir = tempfile::Builder::new()
        .prefix("monthe-")
        .tempdir_in(root)?;
    fs::set_permissions(dir.path(), Permissions::from_mode(0o700))?;
    let path = dir.path().join("reader.sock");
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let mut child = Command::new("/usr/bin/pkexec")
        .arg(helper)
        .arg(&path)
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(60);
    let result = loop {
        match listener.accept() {
            Ok((stream, _)) => break verify(&stream, pid, 0).map(|_| stream),
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => break Err(e),
        }
        if let Some(status) = child.try_wait()? {
            // pkexec: 126 dismissed, 127 not authorised.
            return Err(match status.code() {
                Some(126 | 127) => ErrorKind::Interrupted.into(),
                _ => denied(),
            });
        }
        if Instant::now() >= deadline {
            break Err(ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    result
}

pub fn connect_reader() -> Result<Channel> {
    connect(READER)
}

pub fn connect_formatter() -> Result<Channel> {
    connect(FORMATTER)
}

fn connect(helper: &str) -> Result<Channel> {
    // SAFETY: geteuid has no arguments and returns the current effective uid.
    if unsafe { libc::geteuid() } != 0 {
        return Err(denied());
    }
    check_binary(&std::env::current_exe()?, helper)?;
    let uid: u32 = std::env::var("PKEXEC_UID")
        .map_err(|_| denied())?
        .parse()
        .map_err(|_| denied())?;
    let mut args = std::env::args_os().skip(1);
    let path = std::path::PathBuf::from(args.next().ok_or_else(denied)?);
    let pid: u32 = args
        .next()
        .and_then(|a| a.to_str()?.parse().ok())
        .ok_or_else(denied)?;
    let parent = path.parent().ok_or_else(denied)?;
    if uid == 0
        || pid == 0
        || args.next().is_some()
        || path.file_name() != Some("reader.sock".as_ref())
        || parent.parent() != Some(Path::new(&format!("/run/user/{uid}")))
        || !parent
            .file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with("monthe-"))
    {
        return Err(denied());
    }
    let stream = UnixStream::connect(path)?;
    verify(&stream, pid, uid)?;
    check_binary(Path::new(&format!("/proc/{pid}/exe")), DESKTOP)?;
    // The assistant waits for its next order as long as the application is there.
    stream.set_read_timeout(None)?;
    Ok(stream)
}

#[test]
fn local_peer_checks_uid_and_pid() {
    let (a, _b) = UnixStream::pair().unwrap();
    // SAFETY: geteuid has no pointer parameters.
    let uid = unsafe { libc::geteuid() };
    verify(&a, std::process::id(), uid).unwrap();
    assert!(verify(&a, 0, uid).is_err());
    assert!(verify(&a, std::process::id(), uid.wrapping_add(1)).is_err());
}
