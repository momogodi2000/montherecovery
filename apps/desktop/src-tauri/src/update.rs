// SPDX-License-Identifier: GPL-3.0-or-later
//! Updates from the official portal. Only the application name, version, platform and
//! channel leave this computer. A package is downloaded only when the release
//! manifest carries a valid Ed25519 signature from the key fixed at build time, and
//! it is kept only when its size and SHA-256 match that manifest. Nothing installs
//! itself: the person confirms, and the ordinary installer opens.
use crate::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const ORIGIN: &str = "https://monthenetwork.com";
const APP: &str = "montherecovery";
/// Raw 32-byte public key in base64. Builds without it never download anything.
const PUBKEY: Option<&str> = option_env!("MONTHE_UPDATE_PUBKEY");
const PLATFORM: &str = if cfg!(windows) {
    "windows-x64"
} else {
    "linux-x64"
};
const MAX_ANSWER: u64 = 64 << 10;
const MAX_PACKAGE: u64 = 512 << 20;
/// Silence longer than this ends the attempt; the next one continues where it stopped.
/// One request per attempt: the portal limits and counts download requests.
const STALL: Duration = Duration::from_secs(60);

const UNAVAILABLE: &str = "PORTAL_UNAVAILABLE";
const UNTRUSTED: &str = "UPDATE_SIGNATURE";
const CORRUPT: &str = "UPDATE_CORRUPT";

#[derive(Deserialize)]
struct Answer {
    app: String,
    platform: String,
    channel: String,
    available: bool,
    update_available: bool,
    release: Option<Release>,
    #[serde(default)]
    manifest: Option<String>,
    #[serde(default)]
    signature: Option<String>,
}
#[derive(Deserialize)]
struct Release {
    version: String,
    #[serde(default)]
    notes: Option<String>,
}
#[derive(Deserialize)]
struct Manifest {
    app: String,
    platform: String,
    channel: String,
    version: String,
    #[serde(default)]
    mandatory: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Asset {
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

/// What the interface is told. It never receives an address to download from.
#[derive(Serialize, Debug, Default)]
pub(crate) struct Offer {
    available: bool,
    update_available: bool,
    version: Option<String>,
    notes: Option<String>,
    mandatory: bool,
    /// The manifest signature was checked and the package can be fetched here.
    verified: bool,
    name: Option<String>,
    size: Option<u64>,
}

/// A newer version only: never the same one, never an older one.
fn newer(offered: &str, current: &str) -> bool {
    matches!((Version::parse(offered), Version::parse(current)), (Ok(o), Ok(c)) if o > c)
}

/// The file name is used on disk, so only plain names of package files pass.
fn package_name(name: &str) -> bool {
    let kind = if cfg!(windows) {
        name.ends_with(".exe")
    } else {
        name.ends_with(".deb") || name.ends_with(".AppImage")
    };
    kind && name.len() <= 120
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
}

/// Paths on the portal, or its full address. Object storage is reached by redirect.
fn address(url: &str) -> Option<String> {
    if url.starts_with('/') && !url.starts_with("//") && !url.contains('\\') {
        return Some(format!("{ORIGIN}{url}"));
    }
    url.strip_prefix(ORIGIN)
        .filter(|rest| rest.starts_with('/'))
        .map(|_| url.to_owned())
}

fn signed_manifest(manifest: &str, signature: &str, key: &str) -> Result<Manifest> {
    let key: [u8; 32] = STANDARD
        .decode(key.trim())
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or(UNTRUSTED)?;
    let signature = STANDARD.decode(signature.trim()).map_err(|_| UNTRUSTED)?;
    let signature = Signature::from_slice(&signature).map_err(|_| UNTRUSTED)?;
    VerifyingKey::from_bytes(&key)
        .and_then(|k| k.verify_strict(manifest.as_bytes(), &signature))
        .map_err(|_| UNTRUSTED)?;
    serde_json::from_str(manifest).map_err(|_| UNTRUSTED)
}

/// Reads one answer of the portal. Returns what to show and, when everything is
/// signed and consistent, the package that may be downloaded.
fn evaluate(
    body: &[u8],
    channel: &str,
    current: &str,
    key: Option<&str>,
) -> Result<(Offer, Option<Asset>)> {
    let answer: Answer = serde_json::from_slice(body).map_err(|_| UNAVAILABLE)?;
    if answer.app != APP || answer.platform != PLATFORM || answer.channel != channel {
        return Err(UNAVAILABLE);
    }
    let mut offer = Offer {
        available: answer.available,
        ..Offer::default()
    };
    let Some(release) = answer.release.filter(|_| answer.update_available) else {
        return Ok((offer, None));
    };
    let notes = release.notes.map(|n| n.chars().take(4000).collect());
    let (Some(manifest), Some(signature), Some(key)) = (answer.manifest, answer.signature, key)
    else {
        // Nothing to check against: announce it and send the person to the portal.
        if newer(&release.version, current) {
            offer.update_available = true;
            offer.version = Some(release.version);
            offer.notes = notes;
        }
        return Ok((offer, None));
    };
    // From here on only the signed values count.
    let manifest = signed_manifest(&manifest, &signature, key)?;
    if manifest.app != APP || manifest.platform != PLATFORM || manifest.channel != channel {
        return Err(UNTRUSTED);
    }
    if !newer(&manifest.version, current) {
        return Ok((offer, None));
    }
    // The installer for Windows; the Debian package first on Linux.
    let mut assets: Vec<Asset> = manifest
        .assets
        .into_iter()
        .filter(|a| {
            package_name(&a.name)
                && address(&a.url).is_some()
                && (1..=MAX_PACKAGE).contains(&a.size)
                && a.sha256.len() == 64
                && a.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        })
        .collect();
    assets.sort_by_key(|a| a.name.ends_with(".AppImage"));
    let asset = assets.into_iter().next();
    offer.update_available = true;
    offer.verified = asset.is_some();
    offer.notes = notes.filter(|_| release.version == manifest.version);
    offer.version = Some(manifest.version);
    offer.mandatory = manifest.mandatory;
    offer.name = asset.as_ref().map(|a| a.name.clone());
    offer.size = asset.as_ref().map(|a| a.size);
    Ok((offer, asset))
}

/// A reader that gives up on a silent connection. The blocking reads happen on their
/// own thread, which ends when the connection does.
struct Stalling {
    pieces: std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>>,
    current: std::io::Cursor<Vec<u8>>,
    limit: Duration,
}
impl Stalling {
    fn new(mut source: impl Read + Send + 'static, limit: Duration) -> Self {
        let (send, pieces) = std::sync::mpsc::sync_channel(4);
        std::thread::spawn(move || loop {
            let mut piece = vec![0; 1 << 16];
            let result = source.read(&mut piece).map(|n| {
                piece.truncate(n);
                piece
            });
            let last = result.as_ref().map_or(true, Vec::is_empty);
            if send.send(result).is_err() || last {
                break;
            }
        });
        Self {
            pieces,
            current: std::io::Cursor::new(Vec::new()),
            limit,
        }
    }
}
impl Read for Stalling {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        use std::sync::mpsc::RecvTimeoutError;
        if self.current.position() == self.current.get_ref().len() as u64 {
            match self.pieces.recv_timeout(self.limit) {
                Ok(piece) => self.current = std::io::Cursor::new(piece?),
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
                Err(RecvTimeoutError::Timeout) => return Err(std::io::ErrorKind::TimedOut.into()),
            }
        }
        self.current.read(out)
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(3)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent("Monthe-Recovery")
        .build()
        .into()
}

pub(crate) fn check(preview: bool) -> Result<(Offer, Option<Asset>)> {
    let channel = if preview { "preview" } else { "stable" };
    let current = env!("CARGO_PKG_VERSION");
    let url = format!(
        "{ORIGIN}/api/v1/releases/{APP}?platform={PLATFORM}&current={current}&channel={channel}"
    );
    let mut answer = agent()
        .get(&url)
        .config()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .call()
        .map_err(|_| UNAVAILABLE)?;
    let body = answer
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_to_vec()
        .map_err(|_| UNAVAILABLE)?;
    // A build variable that was left empty means no key.
    let key = PUBKEY.filter(|k| !k.trim().is_empty());
    evaluate(&body, channel, current, key)
}

fn matches(path: &Path, asset: &Asset) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    if file.metadata().map_or(true, |m| m.len() != asset.size) {
        return false;
    }
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hash.update(&buffer[..n]),
            Err(_) => return false,
        }
    }
    format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&asset.sha256)
}

/// Gets the bytes from `from` to `to` (both included). The boolean is true when the
/// server ignored the range and sent the whole file.
type Fetch<'a> = dyn FnMut(u64, u64) -> Result<(bool, Box<dyn Read>)> + 'a;

/// Continues a partial file, checks it, then gives it its final name.
fn receive(
    folder: &Path,
    asset: &Asset,
    fetch: &mut Fetch,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf> {
    std::fs::create_dir_all(folder).map_err(|_| "IO_ERROR")?;
    let target = folder.join(&asset.name);
    if matches(&target, asset) {
        return Ok(target);
    }
    // Named after the expected content: another release never continues this file.
    let partial = folder.join(format!("{}.part", asset.sha256.to_ascii_lowercase()));
    let mut done = std::fs::metadata(&partial).map_or(0, |m| m.len());
    if done > asset.size {
        done = 0;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(done == 0)
        .append(done > 0)
        .open(&partial)
        .map_err(|_| "IO_ERROR")?;
    if fs2::available_space(folder).map_err(|_| "IO_ERROR")? < asset.size - done {
        return Err("NO_SPACE");
    }
    let mut buffer = vec![0; 1 << 16];
    while done < asset.size {
        let (whole, mut body) = fetch(done, asset.size - 1)?;
        if whole && done > 0 {
            drop(file);
            file = File::create(&partial).map_err(|_| "IO_ERROR")?;
            done = 0;
        }
        let before = done;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("CANCELLED");
            }
            let n = body.read(&mut buffer).map_err(|_| UNAVAILABLE)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > asset.size {
                drop(file);
                let _ = std::fs::remove_file(&partial);
                return Err(CORRUPT);
            }
            file.write_all(&buffer[..n]).map_err(|_| "IO_ERROR")?;
            progress(done, asset.size);
        }
        if done == before {
            return Err(UNAVAILABLE);
        }
    }
    file.sync_all().map_err(|_| "IO_ERROR")?;
    drop(file);
    if !matches(&partial, asset) {
        let _ = std::fs::remove_file(&partial);
        return Err(CORRUPT);
    }
    // Only a file of the expected name that failed the check above is replaced.
    std::fs::rename(&partial, &target).map_err(|_| "IO_ERROR")?;
    Ok(target)
}

pub(crate) fn download(
    folder: &Path,
    asset: &Asset,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf> {
    let url = address(&asset.url).ok_or(UNTRUSTED)?;
    let agent = agent();
    let mut fetch = |from: u64, to: u64| -> Result<(bool, Box<dyn Read>)> {
        let answer = agent
            .get(&url)
            .header("Range", &format!("bytes={from}-{to}"))
            .call()
            .map_err(|_| UNAVAILABLE)?;
        let status = answer.status().as_u16();
        if status != 200 && status != 206 {
            return Err(UNAVAILABLE);
        }
        let body = answer
            .into_body()
            .into_with_config()
            .limit(MAX_PACKAGE)
            .reader();
        Ok((status == 200, Box::new(Stalling::new(body, STALL))))
    };
    receive(folder, asset, &mut fetch, cancel, progress)
}

/// Checks the file again, then opens it the way a double click would. The installer
/// shows its own window and asks for its own permission.
pub(crate) fn install(path: &Path, asset: &Asset) -> Result<()> {
    if !matches(path, asset) {
        return Err(CORRUPT);
    }
    #[cfg(windows)]
    let mut command = {
        let windows = std::env::var_os("SystemRoot").ok_or("IO_ERROR")?;
        std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
    };
    #[cfg(not(windows))]
    let mut command = std::process::Command::new("/usr/bin/xdg-open");
    // An AppImage is replaced by the person: show the folder that holds it.
    let shown = if path.extension().is_some_and(|e| e == "AppImage") {
        path.parent().ok_or("IO_ERROR")?
    } else {
        path
    };
    command.arg(shown).spawn().map_err(|_| "IO_ERROR")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const NAME: &str = if cfg!(windows) {
        "setup.exe"
    } else {
        "app.deb"
    };

    fn asset(data: &[u8]) -> Asset {
        Asset {
            name: NAME.into(),
            url: "/downloads/x".into(),
            size: data.len() as u64,
            sha256: format!("{:x}", Sha256::digest(data)),
        }
    }

    /// A portal answer signed with a key that exists only in this test.
    fn answer(version: &str, app: &str, url: &str, tamper: bool) -> (Vec<u8>, String) {
        let key = SigningKey::from_bytes(&[7; 32]);
        let a = asset(b"x");
        let manifest = serde_json::json!({"app":app,"platform":PLATFORM,"channel":"stable",
            "version":version,"mandatory":false,
            "assets":[{"name":a.name,"url":url,"size":a.size,"sha256":a.sha256}]})
        .to_string();
        let signature = STANDARD.encode(key.sign(manifest.as_bytes()).to_bytes());
        let manifest = if tamper {
            manifest.replace("\"size\":1", "\"size\":2")
        } else {
            manifest
        };
        let body = serde_json::json!({"app":APP,"platform":PLATFORM,"channel":"stable",
            "available":true,"update_available":true,"check_after_seconds":3600,
            "release":{"version":version,"notes":"n"},
            "manifest":manifest,"signature":signature});
        (
            body.to_string().into_bytes(),
            STANDARD.encode(key.verifying_key().to_bytes()),
        )
    }

    #[test]
    fn only_a_signed_newer_release_of_this_application_is_downloadable() {
        // The portal may give its download endpoint, with a query, instead of a file path.
        assert!(address("/api/v1/download?app=montherecovery&version=1.0.0&file=a.exe").is_some());
        for bad in [
            "http://monthenetwork.com/a.exe",
            "//other.example/a.exe",
            "https://monthenetwork.com.example/a.exe",
        ] {
            assert!(address(bad).is_none(), "{bad}");
        }
        let read = |version: &str, app: &str, url: &str, tamper| {
            let (body, key) = answer(version, app, url, tamper);
            evaluate(&body, "stable", "1.0.0", Some(&key))
        };
        let (offer, found) = read("1.1.0", APP, "/downloads/x", false).unwrap();
        assert!(offer.verified && found.is_some());
        assert_eq!(read("1.1.0", APP, "/d", true).unwrap_err(), UNTRUSTED);
        assert_eq!(read("1.1.0", "other", "/d", false).unwrap_err(), UNTRUSTED);
        for old in ["1.0.0", "0.9.0", "1.0.0-rc.1", "nonsense"] {
            let (offer, found) = read(old, APP, "/d", false).unwrap();
            assert!(!offer.update_available && found.is_none(), "{old}");
        }
        for url in ["https://example.com/x", "//example.com/x", "file:///x"] {
            assert!(read("1.1.0", APP, url, false).unwrap().1.is_none(), "{url}");
        }
        // Without the key in the build, or with another key, nothing is fetched.
        let (body, _) = answer("1.1.0", APP, "/d", false);
        let (offer, found) = evaluate(&body, "stable", "1.0.0", None).unwrap();
        assert!(offer.update_available && !offer.verified && found.is_none());
        let other = SigningKey::from_bytes(&[8; 32]).verifying_key();
        let other = STANDARD.encode(other.to_bytes());
        assert_eq!(
            evaluate(&body, "stable", "1.0.0", Some(&other)).unwrap_err(),
            UNTRUSTED
        );
        assert!(evaluate(&body, "preview", "1.0.0", None).is_err());
    }

    #[test]
    fn a_silent_connection_is_given_up() {
        struct Silent;
        impl Read for Silent {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                std::thread::sleep(Duration::from_millis(500));
                Ok(0)
            }
        }
        let mut reader = Stalling::new(Silent, Duration::from_millis(50));
        let error = reader.read(&mut [0; 8]).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        let mut reader = Stalling::new(std::io::Cursor::new(vec![3; 100_000]), STALL);
        let mut all = Vec::new();
        reader.read_to_end(&mut all).unwrap();
        assert_eq!(all, vec![3; 100_000]);
    }

    #[test]
    fn a_download_resumes_and_a_wrong_file_is_never_kept() {
        let folder = tempfile::tempdir().unwrap();
        let data: Vec<u8> = (0..9 * 1024 * 1024u32).map(|i| i as u8).collect();
        let expected = asset(&data);
        let stop = AtomicBool::new(false);
        let serve = |content: Vec<u8>, pieces: usize| {
            let mut served = 0;
            move |from: u64, to: u64| -> Result<(bool, Box<dyn Read>)> {
                served += 1;
                if served > pieces {
                    return Err(UNAVAILABLE);
                }
                // The connection gives at most 4 MiB before it ends.
                let end = (to as usize + 1).min(from as usize + (4 << 20));
                let part = content[from as usize..end].to_vec();
                Ok((false, Box::new(std::io::Cursor::new(part))))
            }
        };
        // The link drops after 4 MiB.
        let mut first = serve(data.clone(), 1);
        assert_eq!(
            receive(folder.path(), &expected, &mut first, &stop, &mut |_, _| {}),
            Err(UNAVAILABLE)
        );
        let mut starts = Vec::new();
        let mut rest = serve(data.clone(), 9);
        let mut watched = |from, to| {
            starts.push(from);
            rest(from, to)
        };
        let path = receive(
            folder.path(),
            &expected,
            &mut watched,
            &stop,
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(starts, [4 << 20, 8 << 20]);
        assert_eq!(std::fs::read(&path).unwrap(), data);
        std::fs::remove_file(path).unwrap();
        // Altered content of the right length.
        let mut altered = data.clone();
        altered[100] ^= 1;
        let mut bad = serve(altered, 9);
        assert_eq!(
            receive(folder.path(), &expected, &mut bad, &stop, &mut |_, _| {}),
            Err(CORRUPT)
        );
        assert_eq!(folder.path().read_dir().unwrap().count(), 0);
        stop.store(true, Ordering::Relaxed);
        let mut good = serve(data, 9);
        assert_eq!(
            receive(folder.path(), &expected, &mut good, &stop, &mut |_, _| {}),
            Err("CANCELLED")
        );
    }
}
