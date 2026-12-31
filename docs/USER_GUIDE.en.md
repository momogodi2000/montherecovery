# Monthe Recovery: user manual

Not signed, not validated on real hardware. Try it on images and working copies first. Licence of this guide: CC BY 4.0.

## Before anything else
- Stop writing to the drive you want to recover. Install nothing on it and do not format it.
- Always export to **another physical disk**. The application refuses the source disk.
- Mechanical noise or repeated errors: stop and send the drive to a laboratory.
- Overwritten data, or data discarded by TRIM on an SSD, is usually lost.

## Five-step start
1. Stop using the drive that lost files.
2. Open **Monthe Recovery**, then **Recover**.
3. Choose the drive (or an image) and read the diagnosis.
4. Run the **quick scan**; if files are missing, the **deep scan**.
5. Tick the files and export them to **another** disk.

## Installation and first launch
See the [Windows](installation/windows.en.md) or [Linux](installation/linux.en.md) guide. At first launch a ten-step guide presents the precautions, the permissions, the limits and a few settings. It does not touch any storage. It is shown once; the manual and legal documents stay under **About**.

## The interface
- Left: **Home**, **Recover**, **Manage storage**, **Erase** (simulation), **Sessions**, **Settings**, **About**. Alt+1 to Alt+7 open them.
- Top: French or English. The colours follow your system's light or dark theme.

On Windows, run `Monthe-Recovery-0.5.0-windows-x64-setup.exe`. On Debian or Ubuntu, install the package with `sudo apt install "./Monthe Recovery_0.5.0_amd64.deb"`. The AppImage runs without installation after `chmod +x`, but it can neither read a physical disk nor format: that needs the installed package.

## Choose a source
- **Open RAW image**: a sector-by-sector image file. No special permission.
- **Connected drives** (home screen): each drive with its model, letters or mount points, capacity, free space, volume names and file systems, and a bar drawn to the scale of its partitions (gold is used space; hatched means the system cannot tell). The list is read at start, with **Refresh**, and when you come back to the window. **Find files** or **Examine** opens the drive; if the system refuses, the permission request appears by itself. A drive reported unhealthy should be imaged first.
- **Permission**: reading a physical disk asks for system permission for a small read-only assistant. It works with the installed application only.

Read the diagnosis: readable, incompatible, corrupted, encrypted, failing or not detected.

- **Drive details**: serial number, type (HDD, SSD, NVMe), partition table, unallocated space. A fact the system does not give is shown as such. Detailed health is read on demand, with permission.
- Plugging or removing a drive refreshes the list. If the drive of a scan is removed, the results already found are kept and the scan can be resumed.
- **Lost partition table**: the application then looks for FAT32, exFAT, NTFS and EXT4 volumes at the usual positions and reads them without writing anything.

## Scan
- **Quick scan** reads the file system (FAT32, exFAT, NTFS, EXT4): names and dates are kept.
- **Deep scan** searches file signatures: PNG, JPEG, PDF, ZIP/DOCX/XLSX, GIF, MP4/MOV, WAV/AVI/WebP, SQLite, 7z, RAR 4 and 5, PPTX, GZIP, TIFF, MP3 (with an ID3 tag), MKV/WebM, ELF and EXE/DLL programs. Names are lost and files over 64 MiB are cut. Choose only the types you need to go faster.
- **Free space only** (in the deep-scan types) skips files that still exist, on FAT32, exFAT, NTFS and EXT4. A volume whose allocation map cannot be read is scanned entirely.
- A scan can be paused, cancelled and resumed with the same source. Settings offer three resource modes: **Eco** (default, lower priority), **Normal** and **Fast** (larger previews).

### Your own signatures
Create `signatures.toml` next to the settings file (`%LOCALAPPDATA%\MontheRecovery` on Windows), then restart the application. At most 32 signatures, headers of 4 to 16 bytes; a file with one mistake is ignored entirely.

```
[[signature]]
ext = "abc"
header = "41 42 43 44"
footer = "5a 5a"
max_size = 1048576
```

## Choose and preview
Search by name; filter by status, type and, after a quick scan, folder; sort by name, size or date; **Select all** takes up to 500 results. The space needed is shown. **Preview** shows text, hexadecimal or a small thumbnail; nothing is executed.

The explorer has three resizable panes (mouse or keyboard): folders and types on the left, the file list in the middle, preview and details on the right. Ctrl or Shift selects several files; the **deleted** filter shows only erased files. The **Observed** line states facts (file in several pieces, space taken by another file, possible TRIM on an SSD): it is not a chance of success.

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
**Manage storage**: choose an empty folder on another disk with about twice the source capacity free. `report.json` gives coverage and SHA-256. After an interruption, resume in the same folder. `incomplete.raw` means unreadable areas were filled with zeros. At the end a **read map** shows what was read normally, slowly or not at all. With a drive in poor health, make the image first and work on it: open it with **Open RAW image**.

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
Reopen a session and select the same source to continue. Under **Sessions** you can save a session to a file and import it on another computer; it resumes only with the same medium, and the file contains the names of the files found. After a scan, enter the operator name and save a JSON, CSV or PDF report. A local report is not a certificate. History contains file names; you can export or delete it. See the [privacy policy](legal/privacy.en.md).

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

## Settings
Language, theme, resource mode, keeping the computer awake during long operations, masking paths in reports.

## Limits of this version
No real secure erasure, no cloning or restoring to a physical disk, no RAID, macOS or phones, no FLAC recovery. Nothing has been validated on real hardware and the packages are not signed.

## Command line
`monthe --help` shows the syntax. `--json` gives structured output. Exit code 0: done; 1: error; 2: wrong usage.

## Help and donate

The "Help and donate" page sends a donation or a support request only when you press the button. Payment happens in your browser; "Check the donation status" asks the portal what really happened. Technical information is attached only if you tick the box, and you read it first. You may add up to two files (PNG, JPEG, PDF or text, 2 MB in total); never add recovered or personal files.

Contact: yvangodimomo@gmail.com · monthenetwork.com
