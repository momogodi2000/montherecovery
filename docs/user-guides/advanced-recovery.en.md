# Advanced recovery guide

## Order of work
1. Stop using the media. 2. If the drive is weak, **image it first** and work on the image. 3. Quick scan. 4. Deep scan with only the types you need. 5. Export to another disk. 6. Verify.

## Devices
An image gives repeatable results and spares a failing drive. A hardware write blocker is recommended for evidence. The identity (model, serial, size, sectors) and a sampled fingerprint are checked again before resuming; a sample cannot prove that unsampled sectors are unchanged.

## File systems
| System | Quick scan | Limits |
|---|---|---|
| FAT32, exFAT | names, dates, deleted entries | deleted files are assumed contiguous: results are suspect |
| NTFS | MFT records, resident and non-resident data | compressed or encrypted files are not decoded |
| EXT4 | inodes and directories of the live tree | deleted entries usually lose their extents |

MBR and GPT partition tables are read. RAID, LVM, encrypted volumes and macOS file systems are not supported.

## Carving
Signatures are checked against the file's own structure (chunk CRCs, markers, box sizes, header checksums). Carving assumes the file is contiguous: fragmented files come out partial or wrong. Limit: 64 MiB per file. By default the whole disk is scanned, so existing files appear too; choose **Free space only** to skip allocated space (FAT32, exFAT, NTFS, EXT4).

## Integrity
Export reads each copy back and compares SHA-256, then writes `SHA256SUMS`. Imaging records coverage and digest in `report.json`. A digest of a damaged source proves only what was read; compare with a known reference when you have one.
