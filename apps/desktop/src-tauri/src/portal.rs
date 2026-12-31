// SPDX-License-Identifier: GPL-3.0-or-later
use evidence::Result;

/// Only two fixed official URLs can leave the WebView. No user-controlled command or URL.
pub(crate) fn open(page: &str) -> Result<()> {
    let url = match page {
        "downloads" => "https://monthenetwork.com/fr/applications/montherecovery#download",
        "donate" => "https://monthenetwork.com/donate.html?app=montherecovery",
        _ => return Err("PORTAL_INVALID_PAGE"),
    };
    browse(url)
}

/// Opens an address in the system browser. Callers give a fixed address, or one they
/// have checked.
pub(crate) fn browse(url: &str) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").ok_or("PORTAL_UNAVAILABLE")?;
        std::process::Command::new(std::path::PathBuf::from(root).join("System32/rundll32.exe"))
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|_| "PORTAL_UNAVAILABLE")?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("/usr/bin/xdg-open")
            .arg(url)
            .spawn()
            .map_err(|_| "PORTAL_UNAVAILABLE")?;
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = url;
        Err("PORTAL_UNSUPPORTED")
    }
}
