# Monthe Recovery: user manual

Not signed, not validated on real hardware. Try it on images and working copies first. Licence of this guide: CC BY 4.0.

## Before anything else
- Stop writing to the drive you want to recover. Install nothing on it and do not format it.
- Always export to **another physical disk**. The application refuses the source disk.
- Mechanical noise or repeated errors: stop and send the drive to a laboratory.
- Overwritten data, or data discarded by TRIM on an SSD, is usually lost.

## Installation and first launch
See the [Windows](installation/windows.en.md) or [Linux](installation/linux.en.md) guide. At first launch a ten-step guide presents the precautions, the permissions, the limits and a few settings. It does not touch any storage. It is shown once; the manual and legal documents stay under **About**.

## The interface
- Left: **Home**, **Recover**, **Manage storage**, **Erase** (simulation), **Sessions**, **Settings**, **About**. Alt+1 to Alt+7 open them.
- Top: French or English. The colours follow your system's light or dark theme.

## Choose a source
- **Open RAW image**: a sector-by-sector image file. No special permission.
- **Connected drives** (home screen): each drive with its model, letters or mount points, capacity, free space, volume names and file systems, and a bar drawn to the scale of its partitions (gold is used space; hatched means the system cannot tell). The list is read at start, with **Refresh**, and when you come back to the window. **Find files** or **Examine** opens the drive; if the system refuses, the permission request appears by itself. A drive reported unhealthy should be imaged first.
- **Permission**: reading a physical disk asks for system permission for a small read-only assistant. It works with the installed application only.

Read the diagnosis: readable, incompatible, corrupted, encrypted, failing or not detected.

## Scan
- **Quick scan** reads the file system (FAT32, exFAT, NTFS, EXT4): names and dates are kept.
- **Deep scan** searches file signatures: PNG, JPEG, PDF, ZIP/DOCX/XLSX, GIF, MP4, WAV/AVI, SQLite, 7z, RAR 4 and 5. Names are lost and files over 64 MiB are cut. Choose only the types you need to go faster.
- **Free space only** (in the deep-scan types) skips files that still exist, on FAT32, exFAT, NTFS and EXT4. A volume whose allocation map cannot be read is scanned entirely.
- A scan can be paused, cancelled and resumed with the same source. Settings offer three resource modes: **Eco** (default, lower priority), **Normal** and **Fast** (larger previews).

## Choose and preview
Search by name; filter by status, type and, after a quick scan, folder; sort by name, size or date; **Select all** takes up to 500 results. The space needed is shown. **Preview** shows text, hexadecimal or a small thumbnail; nothing is executed.

| Status | Meaning |
|---|---|
| Validated | the structure is complete |
| Partial | part of the file is missing |
| Suspect | the space may have been reused |
| Unverifiable | the content cannot be checked |

## Export
1. Tick files, keep or untick **Keep the folder structure**, then **Choose destination** on another disk.
2. Each copy is read back and compared. Nothing is ever overwritten.
3. A `SHA256SUMS` file is written beside the files. Later, **Sessions → Verify an export** checks them again.

"Verified copy" means the copy matches what was read, not that the original file is intact.

## Disk images
**Manage storage**: choose an empty folder on another disk with about twice the source capacity free. `report.json` gives coverage and SHA-256. After an interruption, resume in the same folder. `incomplete.raw` means unreadable areas were filled with zeros.

## Migrate a drive
1. **Manage storage**, open the source, choose the target format, then a backup folder on another disk.
2. Fix the listed problems (file too large, forbidden name, collision, space) or accept renames.
3. **Copy then compare**. The source is only read.
4. Type the displayed phrase, then reformat **yourself** with your operating system's tool.
5. Select the empty volume, then **Restore and verify**.

The backup is never deleted. Permissions, owners, links, alternate streams and empty folders are not preserved.

## Formatting a removable drive
In **Manage storage**, choose the USB key, USB disk or SD card, the file system and a volume name, type the phrase shown, then confirm a second time and accept the system permission window. **Every file on the drive is lost.** Recover what matters first. Internal disks, the system disk, write-protected media and, on Windows, drives with several volumes or no letter are refused; on Linux the volume must be unmounted first. This has not yet been validated on real hardware. Formatting is not secure erasure.

## Erasure
Only **simulations** are offered: no byte is changed. Do not rely on this application before giving a drive away.

## Sessions, reports and history
Reopen a session and select the same source to continue. After a scan, enter the operator name and save a JSON, CSV or PDF report. A local report is not a certificate. History contains file names; you can export or delete it. See the [privacy policy](legal/privacy.en.md).

## Troubleshooting and questions
| Problem or code | What to do |
|---|---|
| The application does not start | use a standard account, not administrator or root; only one instance runs |
| `ACCESS_DENIED` | unlock the drive, or use an image |
| `READER_UNAVAILABLE` | use the installed application and accept the system prompt |
| `DEST_SAME_DISK` | pick another physical disk |
| `NO_SPACE` | free space or select fewer files |
| `IDENTITY_CHANGED` | reopen the right source |
| `HASH_MISMATCH` | delete nothing and copy again |
| `UNSUPPORTED_FEATURE` | try the deep scan |

**Can it recover everything?** No. **Does it send my data?** No. **Can it erase my disk securely?** Not in this version. **Where are my files?** In the folder you chose at export.

## Command line
`monthe --help` shows the syntax. `--json` gives structured output. Exit code 0: done; 1: error; 2: wrong usage.

Contact: yvangodimomo@gmail.com · monthenetwork.com
