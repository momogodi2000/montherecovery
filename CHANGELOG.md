# Changelog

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
