# Changelog

## 0.5.0 (unreleased, pre-release)

### Fixed
- The read assistant no longer stops after one idle minute (every later scan then reported the drive as removed, until restart). A closed assistant is asked again.
- One unreadable sector no longer disconnects the drive: scans and imaging continue.
- Exporting no longer starts PowerShell several times per file.
- A standard account that types another administrator's password can use the assistants.
- Formatting can no longer wait forever: a volume held by another program is reported, and the formatter is stopped after 10 minutes.
- A drive without medium or with missing properties no longer empties the drive list; system queries have a time limit.

### Added
- Progress text and elapsed time for long operations; examining a drive can be cancelled.
- "Help and donate" page: donations (payment in the browser, status confirmed by the portal) and support requests with optional technical information shown before sending and up to two files you pick.
- Windows signing of binaries, installer and uninstaller when a certificate is configured (none yet).
- Update check against the official portal, signed manifest, verified and resumable download, confirmed installation.
- Installer: refuses a downgrade, closes the running application on upgrade, updated privacy page.

## 0.4.0 (unreleased, pre-release)

### Added
- Search for volumes that no partition table lists (read only).
- Disk images: two-pass handling of bad areas, kept across resume, with a read map.
- Carving: WebP, TIFF, GZIP, PPTX, MP3 (with an ID3 tag), MOV, MKV/WebM, ELF, PE, and your own signatures in `signatures.toml`.
- Observed facts per file (pieces, space taken by another file, TRIM), without any score.
- Export and import of a session as a checked file.

### Not included
- Cloning or restoring to a physical drive, FLAC, real secure erasure.

## 0.3.0 (unreleased, pre-release)

### Added
- Results explorer: folders and types, virtual file list, preview and details, resizable panes, deleted-only filter.
- Drive list with names, letters, capacity and free space; serial number, media type, partition table, unallocated space; hot-plug detection.
- Errors that say the operation, the access needed and offer to try again.
- Detailed drive health on demand (read only).
- Free-space-only deep scan, RAR 4 signature, folder filter, result types, settings screen, themes.
- Real formatting of removable media (USB, SD) through a separate elevated assistant. Not validated on real hardware.

### Changed
- New interface. A removed drive leaves a scan interrupted with its results, resumable.

### Not included
- Real secure erasure (simulation only). No signed packages.

## 0.2.0
Installer, Linux packages, read-only drive assistant, isolated preview, legal documents in French and English. See `docs/RELEASE_NOTES.md`.

## 0.1.0
First version.
