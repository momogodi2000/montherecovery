# Monthe Recovery

Offline data recovery, drive diagnosis, imaging and migration for Windows and Linux. French and English interface.

> **Status: 0.5.0, pre-release.** Unsigned packages, not validated on real hardware, no independent security or legal review. Real erasure is disabled. Real formatting is limited to removable media and has not been tried on a physical drive.

*En bref : logiciel libre de récupération de données, hors ligne et sans compte. Documentation en français : [manuel](docs/USER_GUIDE.fr.md), [installation Windows](docs/installation/windows.fr.md), [Linux](docs/installation/linux.fr.md).*

![Scan results on a synthetic demo image](docs/images/en/05-results.png)

## 1. Purpose
Get files back from a damaged or emptied medium without making things worse: sources are only read, results say how reliable they are, and nothing leaves the computer.

## 2. Key features and status
| Feature | State |
|---|---|
| Quick scan of FAT32, exFAT, NTFS, EXT4 | implemented, tested on synthetic images |
| Deep scan: PNG, JPEG, PDF, ZIP/DOCX/XLSX, GIF, MP4, WAV/AVI, SQLite, 7z, RAR 4/5 | implemented, structure checks only |
| Preview in a restricted process | implemented |
| Verified export, `SHA256SUMS`, later verification | implemented |
| Disk imaging with resume | implemented |
| Migration (backup, you reformat, restore) | implemented |
| Physical drives through a read-only assistant | implemented; UAC/polkit flow not tested interactively |
| Drive health from the system | Windows only, best effort |
| Erasure, low-level format | **simulation only**, not available |
| Update check, signed and verified download | implemented; needs the publisher key at build time |
| Formatting of removable media (USB, SD) | implemented; tried on virtual disks only, never on a physical drive |
| Free-space-only deep scan (FAT32, exFAT, NTFS, EXT4) | implemented |
| RAID, macOS, mobile devices | not available |

## 3. Architecture
```
 React UI (WebView) ── typed commands ──> Rust engine (standard user)
                                           ├── images (read-only)
                                           ├── monthe-preview  (restricted, one sample)
                                           └── monthe-reader   (elevated, read-only) ──> disks
```
Stack: Rust (stable), Tauri 2, React 19, SQLite, Inno Setup.

## 4. Repository
`crates/` engine · `apps/desktop/` application · `fixtures/` synthetic media and tests · `installer/` · `scripts/` · `docs/`.

## 5. Systems and requirements
Windows 10 1809+ or 11, x64, WebView2. Linux x86_64 with WebKitGTK 4.1 and polkit. A second physical disk to export to. Tested on Windows 11 and the CI's Windows Server and Ubuntu runners.

## 6. Installation
Windows: run the setup program (licence, privacy, security notice, components; fixed folder under Program Files). [Guide](docs/installation/windows.en.md).
Linux: `sudo apt install ./<package>.deb`. [Guide](docs/installation/linux.en.md).
Packages are CI artifacts; no public release has been published yet.

## 7. Development, build and tests
```sh
cargo test --workspace --locked
cargo build --release --locked
cd apps/desktop && npm ci && npm run build && npm test
python scripts/build_installer.py
```
Details and corpus checks: [developer guide](docs/DEVELOPER.en.md).

## 8. Usage and first run
A ten-step guide opens at first launch. Then: choose an image or a drive, read the diagnosis, scan, preview, export to another disk. [User manual](docs/USER_GUIDE.en.md), [PDF editions](docs/pdf/), [advanced recovery](docs/user-guides/advanced-recovery.en.md).

## 9. Security, permissions and privacy
The application refuses to run elevated; only the read assistant can be. No telemetry. Recovery runs offline. Updates from the official portal are optional; donations and support requests are sent only when you ask, and payment happens in the browser. See [portal privacy and behavior](docs/project/OFFICIAL_PORTAL.md). [Security and privacy guide](docs/security/security-privacy.en.md), [threat model](docs/security/THREAT_MODEL.md), [privacy policy](docs/legal/privacy.en.md).

## 10. Limitations
Overwritten or trimmed data is lost. Fragmented files are not reassembled by the deep scan. Carved files are limited to 64 MiB. See the [disclaimer](docs/legal/disclaimer.en.md).

## 11. Troubleshooting
[Administrator guide](docs/technical/administration.en.md).

## 12. Roadmap
Hardware validation and independent review before any destructive feature; signed packages. [Plan and progress](docs/project/PLAN_V0.2.md).

## 13. Contributing
[CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately: [SECURITY.md](SECURITY.md).

## 14. Licence and attribution
Code: GPL-3.0-or-later ([LICENSE](LICENSE)). Guides: CC BY 4.0. Name and logo: [reserved](docs/legal/copyright-trademark.en.md). [Third-party notices](docs/legal/THIRD_PARTY_NOTICES.md).

## 15. Developer and contact
© ING. MOMO GODI YVAN · ETS MONTHE NETWORK, Yaoundé, Cameroon · yvangodimomo@gmail.com · [monthenetwork.com](https://monthenetwork.com)
