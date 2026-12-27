# QA report · 0.2.0 · 26 December 2026

## Counts
Workspace tests: 96 passed, 0 failed, 2 ignored. Desktop backend: 3 passed. Windows 11 x64, rustc 1.101.0, Node 24.

## Automated, on this PC
fmt, clippy (`-D warnings`), tests in both Cargo workspaces; Linux cross-check of the crates that need no C compiler; UI build, `layout.mjs` (mocked IPC), prettier; built application `smoke.mjs` (real IPC, read-only); `check_fat.py` (FAT32 3/3, exFAT 3/3, source unchanged); `check_signatures.py` (3/3 digests, partial PDF, 8/8 hostile ZIPs refused). `check_l4.py` was not rerun for 0.2.0 (last results: EXT4 12/12, NTFS 6/6).

## Automated, in CI (GitHub Actions "Quality")
Runs 14 and 15 (commits `31cb6bb`, `980c14a`) succeeded: Rust on Windows and Ubuntu, dependency audit, desktop build with Windows installer test, Linux packages with `.deb` test. Check the run of the latest commit before relying on a package. Only job results and annotations were read, not logs.

## By kind of evidence
| Kind | What it covers |
|---|---|
| Automated | the tests above |
| Simulated | erasure and formatting screens: no byte written |
| Virtual device | read-only access to a new loop device (Linux) and VHD (Windows) in CI |
| Physical device | **none** (inventory compared once on the development disk, read-only) |
| Installer configured and compiled | Windows Inno Setup, Debian package, AppImage |
| Installation performed | CI runners only: Windows silent refusal without licence, refusal of another folder, install, upgrade over itself, data kept, uninstall; Debian install, launch under xvfb, reinstall, removal, data kept |
| Not done | installation on the development PC or a user PC; interactive wizard up to the end; upgrade from the 0.1.0 NSIS/MSI; cancel and low-disk cases; AppImage launch; Linux desktop session; UAC/polkit unlock by a person; export to a second physical disk; Windows 10 |

## Performance
See [PERFORMANCE.md](../technical/PERFORMANCE.md): measured after WP2, not remeasured for 0.2.0. Idle CPU (0.49 % and 0.80 % of a core in two runs) misses the 0.5 % target on the repeat; cold start was not measured; installer 6.3 MB (target under 12 MiB).

## 0.3.0 (2026-12-26)

- Automated: 100 workspace tests, desktop tests, layout test (5 widths, permission-on-demand with a fixture). CI "Quality" #20 (65d57ca) succeeded on Windows and Linux, including package build and the `.deb` script.
- Virtual device (CI only): formatting and overwrite of a new Linux loop device, green since #19.
- On one Windows PC: the real application listed an NVMe disk and a USB key with letters, capacity and free space; documentation captures redone with the drive list masked.
- Built here, not installed: `Monthe-Recovery-0.3.0-windows-x64-setup.exe`.
- Not done: installing 0.3.0, accepting a real UAC prompt on a drive, any run on a Linux desktop.

## 0.3.0, second pass (2026-12-26)

- Automated on this PC: 123 workspace and feature tests, desktop tests, layout test (explorer with 2 500 loaded rows, resizing, multiple selection, refused permission, format confirmations).
- CI "Quality" #23 to #26 succeeded (explorer, drives, errors, health). Check the run for the formatting commit: it formats a new VHD.
- On one Windows PC: real application captures of the explorer and of the format section (drive list masked); drive facts read live; installer built.
- Not done: formatting a physical key, reading SMART from hardware, accepting a UAC or polkit prompt, plugging or unplugging during a scan, any Linux desktop run, installing this build.

## 0.4.0 (2026-12-27)

- Automated on this PC (Windows 11, Rust 1.101.0): 131 workspace, feature and desktop tests, layout test.
- CI "Quality" #31 to #33 failed at `clippy` on runners whose Rust version was not pinned; the toolchain is now pinned in `rust-toolchain.toml`. Check the run of the latest commit.
- CI #27 to #30 succeeded, including formatting of a new VHD and of a loop device.
- Captures of the real application retaken (drive list masked); manuals rebuilt in French and English.
- Not done: any physical drive, any Linux desktop session, installing 0.4.0, performance measurements.
