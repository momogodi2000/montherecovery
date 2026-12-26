//! One short-lived process per bounded preview. No raw image reaches the UI.
use evidence::Result;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preview {
    kind: String,
    mime: String,
    data: String,
    truncated: bool,
}
const ERROR: &str = "PREVIEW_UNAVAILABLE";

impl Preview {
    fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 1 << 20 {
            return Err(ERROR);
        }
        let p: Self = serde_json::from_slice(bytes).map_err(|_| ERROR)?;
        let valid = match (p.kind.as_str(), p.mime.as_str()) {
            ("text" | "hex", "text/plain") => p.data.len() <= 65536,
            ("image", "image/png") => {
                p.data.starts_with("iVBORw0KGgo")
                    && p.data.len() < 800000
                    && p.data
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'+' | b'='))
            }
            _ => false,
        };
        valid.then_some(p).ok_or(ERROR)
    }
}

pub(crate) fn run(sample: Vec<u8>, total: u64) -> Result<Preview> {
    let exe = std::env::current_exe().map_err(|_| ERROR)?;
    let folder = exe.parent().ok_or(ERROR)?;
    #[cfg(target_os = "linux")]
    let folder = if folder == std::path::Path::new("/usr/bin") {
        std::path::Path::new("/usr/lib/monthe-recovery")
    } else {
        folder
    };
    let path = folder.join(format!("monthe-preview{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(path);
    command.current_dir(folder).env_clear();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
    }
    execute(command, sample, total, Duration::from_secs(5))
}
fn execute(mut cmd: Command, sample: Vec<u8>, total: u64, deadline: Duration) -> Result<Preview> {
    if sample.len() > 4 << 20 || sample.len() as u64 > total {
        return Err(ERROR);
    }
    let now = Instant::now();
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ERROR)?;
    let mut stdin = child.stdin.take().ok_or(ERROR)?;
    let stdout = child.stdout.take().ok_or(ERROR)?;
    let worker = std::thread::spawn(move || -> Result<Preview> {
        stdin
            .write_all(&total.to_le_bytes())
            .and_then(|_| stdin.write_all(&sample))
            .map_err(|_| ERROR)?;
        drop(stdin);
        let mut out = Vec::new();
        stdout
            .take((1 << 20) + 1)
            .read_to_end(&mut out)
            .map_err(|_| ERROR)?;
        Preview::parse(&out)
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return worker.join().map_err(|_| ERROR)?,
            Ok(Some(_)) => return Err(ERROR),
            Ok(None) if now.elapsed() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ERROR);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_active_and_oversize_reply() {
        assert!(Preview::parse(
            br#"{"kind":"image","mime":"image/svg+xml","data":"<svg/>","truncated":false}"#
        )
        .is_err());
        assert!(Preview::parse(&vec![0; (1 << 20) + 1]).is_err());
    }
    #[test]
    fn hanging_worker_is_killed() {
        if std::env::var_os("MONTHE_TEST_STALL").is_some() {
            std::thread::sleep(Duration::from_secs(8));
            return;
        }
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "preview::tests::hanging_worker_is_killed"])
            .env("MONTHE_TEST_STALL", "1");
        let now = Instant::now();
        assert!(execute(cmd, vec![1], 1, Duration::from_millis(150)).is_err());
        assert!(now.elapsed() < Duration::from_secs(5));
    }
}
