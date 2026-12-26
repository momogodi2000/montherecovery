# Completion report · 0.2.0 · 26 December 2026

Details and counts: [QA_REPORT.md](QA_REPORT.md). Plan with check boxes: [PLAN_V0.2.md](PLAN_V0.2.md).

## 1. Completed and verified (by automated tests)
- Read-only quick and deep scans, preview, verified export, imaging, migration (`crates/`).
- WAV/AVI, SQLite, 7z, RAR 5 validators (`crates/carving/src/containers.rs`); type selection; sorting and filtering.
- `SHA256SUMS` and export verification (`crates/recovery-core/src/manifest.rs`).
- Separate read assistant with bounded IPC (`crates/ipc`, `crates/reader`); restricted preview process (`crates/preview`).
- Windows installer and `.deb`: compiled and install-tested on clean CI runners.

## 2. Implemented but not fully validated
- UAC / polkit unlock of a physical drive (no interactive test).
- Drive health, keep awake, completion attention, support bundle, dark theme, shortcuts.
- AppImage (built, never launched).
- Screens in French and English; captures taken in the real Windows application.
- Legal documents (no legal review).

## 3. Partially implemented
- `App.tsx` split: results, types, about and first-run are separate; other screens are not.
- Results: names show paths; there is no folder tree view.
- Screenshots: none of an export (one physical disk), of the wizard's last page, or of Linux.

## 4. Not implemented
- Real logical formatting of a device (EFF-01) and virtual-disk tests of formatting and erasure. Only the simulation and a Linux laboratory formatter on temporary images exist. Writing disk-destroying code that cannot be run and observed here was left out.
- Free-space-only scan (needs allocation maps). RAR 4. Keep awake and drive health on Linux.

## 5. Blocked by the environment
Linux desktop session; second physical disk; code-signing certificate; legal and independent security review; Windows 10 machine.

## 6. Blocked by physical hardware
Real erasure and formatting, USB media, failing-drive behaviour, write-blocker use, 32 GB throughput reference.

## 7. Installer and packaging status
| Item | State |
|---|---|
| Windows | Inno Setup 6, `installer/windows/monthe.iss`, built by `scripts/build_installer.py`; per machine, FR/EN, licence not preselected; 6.3 MB locally |
| Linux | `.deb` and AppImage from Tauri (`apps/desktop/src-tauri/tauri.conf.json`), polkit policy in `installer/linux/` |
| Where | CI artifacts `monthe-recovery-windows-x64` and `monthe-recovery-linux-x64`; `.github/workflows/release.yml` adds SBOM and notices (not yet run) |
| Legal documents | licence and privacy in the wizard; texts in `docs/legal/` installed and readable under About |
| Install / uninstall | passed on CI runners; not performed on this PC |
| Signed | no |

## Main commands
`cargo test --workspace --locked` · `npm run build && npm test` · `python scripts/build_installer.py` · `node scripts/build_pdfs.mjs` · `python scripts/notices.py`

## Remaining risks and release requirements
Unsigned packages; no hardware or independent validation; same-user malware partly covered; history not encrypted. Before a public release: sign the packages, obtain legal and security review, test on real machines and media, and approve the GitHub Release.
