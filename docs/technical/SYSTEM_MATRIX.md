# System interaction matrix · 0.3.0

Levels: file, filesystem (read by our parsers), block, device. "CI" means an
automated test on a disposable runner; **no line has been validated on a
physical drive by a person** unless it says so.

| Function | Level | Windows | Linux | Rights | Writes | Protections | Tests | Limits / status |
|---|---|---|---|---|---|---|---|---|
| Drive inventory (`platform`) | device | WMI `MSFT_Disk`, `MSFT_Partition` | sysfs, mountinfo, swaps | user | no | incomplete topology refused | live on one Windows PC | verified on Windows only |
| Volume name, format, free space | filesystem | `MSFT_Volume` | udev database, `statvfs` | user | no | kept apart from identity | unit, live | unmounted volumes: free space unknown |
| Media, partition table, unallocated | device | `MSFT_PhysicalDisk`, `MSFT_Disk` | sysfs, udev | user | no | "not reported" instead of a guess | unit, live | USB media type often unreported |
| Hot plug | device | `CM_Register_Notification` | netlink uevents | user | no | callback cannot unwind | registration, parser | no physical plug test |
| System health verdict | device | `HealthStatus` | none | user | no | unknown is not healthy | - | Windows only |
| Detailed health (`smart.rs`) | device | `MSFT_StorageReliabilityCounter` | NVMe log page 2, ATA SMART READ DATA (`SG_IO`) | elevated reader | no | fixed commands, checksum, bounded | built buffers | **never run on hardware** |
| Reading a physical drive (`reader`) | block | `\\.\PhysicalDriveN`, named pipe, UAC | `/dev/X`, Unix socket, polkit | elevated on demand | no | peer and path checks, identity, bounds | unit, CI loop/VHD | elevation window not clicked in tests |
| Filesystem parsing, carving | filesystem | own code | own code | none | no | checked arithmetic, bounds | unit, synthetic images | see COMPATIBILITY.md |
| Export | file | standard files | standard files | user | destination only | other physical disk, free space, SHA-256 | unit, CI | - |
| Disk image | block to file | own code | own code | user or reader | destination only | never on the source, resumable | unit | bad-sector map: 0.4.0 |
| Format removable media (`removable.rs`) | device | `System32\format.com` | `mkfs.fat`, `mkfs.exfat`, `mkfs.ext4` | elevated on demand | **yes, destroys files** | USB/SD/MMC only, not system, not write-protected, not ambiguous, not holding the program, identity compared, typed phrase, second confirmation | unit refusals, CI VHD and loop | **never on a physical drive** |
| Secure erasure | device | not shipped | not shipped | - | simulation only | compiled out | synthetic files, loop | not available |
| Keep awake | system | `SetThreadExecutionState` | `systemd-inhibit` | user | no | setting to disable | - | - |
| Preview | file | job object | process limits | none | no | isolated process | unit | - |
