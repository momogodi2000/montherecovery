# Monthe Recovery: user guide

Version 0.1.0, unsigned, not validated on hardware. Use it for trials on images and working copies.

## First
- Stop writing to the drive you want to recover. Install nothing on it and do not format it.
- Always export to **another physical disk**. The application refuses the source disk.
- Mechanical noise or repeated errors: stop and send the drive to a laboratory.
- Overwritten data, or data discarded by TRIM on an SSD, is usually lost.

## Installation
Windows 11 x64: run the `-windows-x64-setup.exe` installer (it installs under Program Files). Check its digest against `SHA256SUMS` first:

```powershell
Get-FileHash .\package-name -Algorithm SHA256
```

The package is not signed, so Windows shows a warning. Use a standard account: the application refuses to start as administrator.
Linux x64: `.deb` and AppImage packages are built by continuous integration but have not been installed or tried yet. Check their digest with `sha256sum -c SHA256SUMS`.

## Recover files
1. Open **Recover** and choose a RAW image or a listed drive.
2. Read the diagnosis: readable, incompatible, corrupted, encrypted, failing or not detected.
3. Run the quick scan (keeps names and dates), then the deep scan if needed (signatures, names are lost).
4. Filter, preview, tick files, then **Export** to another disk.
5. Check your files. "Verified copy" means the copy matches what was read, not that the original file is intact.

A scan can be paused and resumed with the same source. **Cancel operation** stops an export, an image or a copy.

## Create an image
From storage management, choose an empty folder on another disk with about twice the source capacity free. `report.json` gives coverage and SHA-256. After an interruption, resume in the same folder. `incomplete.raw` means unreadable areas were filled with zeros.

## Migrate a drive
1. **Manage**, open the source, choose the target format, then a backup folder on another disk.
2. Fix the listed problems (file too large, forbidden name, collision, space) or accept renames.
3. **Copy then compare**. The source is only read.
4. Type the displayed phrase to authorise reformatting, then reformat **yourself** with your operating system tool.
5. Select the empty volume, then **Restore and verify**.

The backup is never deleted. Permissions, owners, links, alternate streams and empty folders are not preserved.

## Erasure
Only a **simulation** is offered: no byte is erased. Do not rely on this application before giving a drive away.

## Reports, history, privacy
After a scan, enter the operator name and save a JSON, CSV or PDF report. A local report is not a certificate. For evidential work use a hardware write blocker.
History contains file names. You can export or delete it. Settings let you mask paths and set how long logs are kept. Nothing is sent over the network.

| Data | Windows | Linux |
|---|---|---|
| Sessions | `%LOCALAPPDATA%\MontheRecovery` | `~/.local/share/monthe-recovery` |
| Settings `config.toml` | same folder | `~/.config/monthe-recovery` |
| Logs | `logs` subfolder | `~/.local/state/monthe-recovery/logs` |

Back up `sessions.db` with the application closed. Uninstalling leaves your exports alone.

## Command line
Run `monthe` without arguments for the syntax. `--json` gives structured output. Exit code 0: done; 1: error; 2: wrong usage.

## Errors
Each message gives an action. `DEST_SAME_DISK`: pick another disk. `NO_SPACE`: free some space. `IDENTITY_CHANGED`: reopen the right source. `HASH_MISMATCH`: delete nothing and copy again.
