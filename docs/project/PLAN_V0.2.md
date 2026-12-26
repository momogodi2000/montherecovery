Monthe Recovery 0.2.0: execution plan (self-contained, usable by any AI agent)
0. Context

The owner's "Master Engineering Prompt" asks to turn Monthe Recovery 0.1.0 (working engine, CLI and desktop, CI green on commit 5a44f71) into a distributable product: isolated privileged and preview processes, logical formatting, a professional installer, first-run onboarding, legal documents, guides and PDFs with real screenshots, Windows and Linux packages, and an honest QA report. The owner then added: the application must be optimized and consume little CPU and memory, extra useful features are welcome, and this plan must be understandable by an agent with no prior knowledge. Extend the existing code. Do not rewrite it.

1. Agent handbook (read first)
1.1 Project facts
Root: E:\IT Project\montherecovery (Windows 11 x64). Remote: github.com/momogodi2000/montherecovery, branch main, publicly visible.
What it is: offline data recovery, drive diagnosis, imaging, migration and (simulated) erasure. Sources are only ever read.
Reference specification: six French PDFs in docs/ (D1 requirements, D2 analysis, D3 design, D4 build, D5 deployment, D6 report) and docs/Monthe_core_prototype.zip. Never modify them. Requirement IDs (REC-, IMG-, SAFE-, UX-, PERF-, SEC-, T01–T07) are tracked in docs/project/TRACEABILITY_MATRIX.md.
Current state and limits: docs/project/FINAL_STATUS.md.
1.2 Repository map
Path	Role
crates/block-io	BlockSource trait, ImageSource, DeviceSource, disk inventory (src/inventory.rs)
crates/partition	MBR/GPT, filesystem probing
crates/fs-fat, fs-exfat, fs-ntfs, fs-ext	Read-only filesystem parsers
crates/carving	Signature search (PNG, JPEG, PDF, ZIP/DOCX/XLSX, GIF, MP4)
crates/recovery-core	Diagnosis, export, imaging, destination checks, settings, journal, errors (FR/EN guidance)
crates/evidence	SQLite sessions (schema.sql, schema_v2.sql), scan runner, preview, JSON/CSV/PDF reports
crates/storage-manager	Migration with resumable journal
crates/sanitize	Erasure plan and engine (refusals, verification)
crates/privileged-helper	monthe-eraser: write assistant, JSON lines on stdin, simulation by default, device-write feature off
crates/cli	monthe command line (package name cli, binary monthe)
apps/desktop	React 19 + TypeScript (src/), Tauri 2 backend (src-tauri/, a separate Cargo workspace)
fixtures/	Synthetic image generators, corpus checks, bench.py
scripts/	sbom.py, checksums.py
logo/	Brand kit and Monthe-Recovery-Charte.pdf (navy #052651, blue #05488C, gold #F89E14, red #B42318 for destructive actions; Montserrat titles, Inter body). Use only these assets.
1.3 Commands and local quirks

Shell is Git Bash unless stated. Run export PATH="$HOME/.cargo/bin:$PATH" first and add < /dev/null to cargo commands (a missing redirect once hung the shell).

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --locked --features privileged-helper/device-write -- -D warnings
cargo test --workspace --locked            # 77 tests today
cargo build --release --locked
cargo check --workspace --exclude evidence --exclude cli --all-targets --target x86_64-unknown-linux-gnu
cd apps/desktop && npm ci && npm run build && npm test && npx prettier --check src tests
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --locked   # also fmt and clippy there
cd apps/desktop && npm run tauri build
node tests/smoke.mjs src-tauri/target/release/monthe-recovery.exe       # real IPC, read-only
python fixtures/check_fat.py  "$(pwd -W)/target/release/monthe.exe"    # PYTHONPATH="$(pwd -W)/tmp/fixture-tools"
python fixtures/check_signatures.py "$(pwd -W)/target/release/monthe.exe"
python fixtures/bench.py target/release/monthe.exe 1024
check_l4.py: EXT4 images from node fixtures/make_ext.cjs 1024|4096 (NODE_PATH=tmp/l4/node_modules); NTFS image path in tmp/l4/ntfspath (make_ntfs.ps1 needs PowerShell 7, absent here).
Audit: clone rustsec/advisory-db shallow into the scratchpad with git -c http.version=HTTP/1.1, then cargo audit --db <dir> --no-fetch in both workspaces; npm audit.
Tools present: Inno Setup 6 (C:\Program Files (x86)\Inno Setup 6\ISCC.exe), Chrome, Edge, Python 3.14 (reportlab, pypdf, PIL, yaml), Node 24. Absent: WSL, pwsh, gh, Windows Sandbox. Only one physical disk (the system disk). Read GitHub Actions results in the browser (logs need sign-in).
1.4 Safety rules (mandatory, override any task)
Never write to a physical disk. Destructive tests use fresh image files or virtual disks created by the test itself.
Real erasure and real formatting stay compiled out of released packages.
Recovery sources are opened read-only; exports never go to the source disk.
Every byte read from a medium is hostile: bounds and checked arithmetic.
unsafe only in crates/platform, each block with a // SAFETY: comment.
No telemetry, no network calls, works offline and without account.
Never report success, a test result, a screenshot or a hardware validation that did not happen.
Every user-facing string exists in French and English. Errors carry code, message and safe action.
1.5 Decisions already taken by the owner
Licence GPL-3.0-or-later; guides CC BY 4.0; name and logo covered by a separate trademark notice.
Copyright holder ING. MOMO GODI YVAN; publisher ETS MONTHE NETWORK, Yaoundé, Cameroon.
Public contact (provisional): yvangodimomo@gmail.com, monthenetwork.com. Do not publish a phone number. Never invent RCCM, NIU, address or a security@ mailbox.
Legal documents are written from the code's real behaviour and marked "requires review by a lawyer".
Commit and push directly to main at the end of each work package, then check CI.
Installing and uninstalling on this PC and screen control for captures are authorised. The owner must click UAC prompts; an agent cannot.
2. Targets for low resource use

Measure the baseline first (WP0); adjust a target only with a written reason.

Metric	Target
CPU, application idle or minimised	below 0.5 % of one core, no periodic timer
Cold start to usable window	under 2 s
Engine peak memory during a scan	under 256 MiB (spec PERF-02 allows 512)
Whole application (with WebView)	measured and published; lower than baseline
Scan in Eco mode	at most one worker thread, below-normal priority
Deep scan throughput, Normal mode	not lower than baseline (363 MiB/s cached, 1 GiB)
Cancel or pause	under 3 s (PERF-04), measured
Windows installer size	under 12 MiB
3. Performance findings already confirmed in the code
#	Finding	Fix
P1	App.tsx calls history every 1.5 s forever (each call opens SQLite)	Refresh on backend events (job created, state changed); no interval
P2	inventory::list() starts PowerShell for every call; DeviceSource::open calls it twice and reader("disk:…") once more	Native enumeration in crates/platform (IOCTL / sysfs); keep the current code as test oracle
P3	standard_account() in src-tauri/src/main.rs starts PowerShell at every launch	Native token check in crates/platform
P4	evidence::Store::run re-reads and hashes every candidate up to 16 MiB during the scan, only for duplicate detection	Hash only candidates that share a size, in a later pass that can be cancelled; export still hashes
P5	Parsers issue many small reads (seek + read under a mutex)	Bounded read-ahead CachedSource wrapper (1 MiB blocks, 4 blocks); essential over the reader IPC
P6	Release profile has no LTO or strip	lto = "thin", codegen-units = 1, strip = true in both workspaces; keep overflow-checks and unwinding
P7	SQLite is opened per command with default journaling	One long-lived connection for reads in the desktop, one writer; journal_mode=WAL, synchronous=NORMAL; keep secure_delete and trusted_schema=OFF
P8	Whole disks are carved, including allocated space	Optional "free space only" using the filesystem allocation bitmap
4. Work packages

Do them in order. Each ends with: checks of §1.3 green, documents updated, commit, push, CI result checked. Tick the box in docs/project/PLAN_V0.2.md.

WP0. Baseline and handover
[x] Copy this plan to docs/project/PLAN_V0.2.md. Commit the 10 pending files (Linux CI artifact + docs), push, confirm the monthe-recovery-linux-x64 artifact.
[x] Add fixtures/measure.py: start time, idle CPU over 60 s, peak working set of each process, scan throughput. Record baseline in docs/technical/PERFORMANCE.md.
Done when: CI green and baseline table filled with measured values.
WP0 evidence: [Windows measurements](../technical/PERFORMANCE.md) and [Linux artifact](https://github.com/momogodi2000/montherecovery/actions/runs/51958823282/artifacts/17916158943) (93,932,322 bytes, commit c213ed5).

WP1. Audit and threat model
[x] docs/technical/AUDIT.md: each feature classed as implemented / partial / placeholder / missing / not proven on hardware; findings with severity, recommendation, dependency, priority (include §3).
[x] docs/security/THREAT_MODEL.md: assets, trust boundaries (UI, engine, reader, writer, preview, installer), the 14 threats of the brief §6, mitigations, residual risks. State that malware already running as the same user is only partly in scope.
[Audit](../technical/AUDIT.md) and [threat model](../security/THREAT_MODEL.md). The fourteen scenarios are reconciled with brief §6.

WP2. Optimization (P1–P7)
[x] P1, P6, P7, P4, P5 first (safe Rust/TS). Create crates/platform for P2 and P3.
[x] Resource modes in recovery-core/src/settings.rs: eco (default), normal, fast: worker priority, sleep between windows, preview limits. Show the mode in settings.
[x] Pause UI updates when the window is hidden; throttle progress events to 4 per second.
Done when: measure.py shows each target of §2 met or explains why, before/after table published, corpus checks unchanged.
WP2 implementation details are in [PERFORMANCE.md](../technical/PERFORMANCE.md). Windows uses native Storage WMI queries to preserve the reference identity and hazard flags. Scan progress has a final completion notification. Recheck rate limits and hidden-window behavior before closing the last item.

WP3. IPC and elevated read assistant
[x] crates/ipc: length-prefixed JSON, {v, seq, cmd, params}, maximum frame size (requests 4 KiB, data replies 1 MiB + header), monotonically increasing seq (replay), timeouts, deny_unknown_fields, typed errors.
[x] Transport in crates/platform: Windows named pipe with random name, DACL limited to the launching user, client process id and image path verified; Linux Unix socket mode 0600 with SO_PEERCRED. Elevation by runas / pkexec. Exit when the parent disconnects or after idle timeout.
[x] New binary monthe-reader: only inventory, open{id, expected identity}, read{offset, len ≤ 1 MiB}, close. No paths, no commands, no writes. Reuse DeviceSource.
[x] Client implements BlockSource, wrapped by CachedSource, so diagnosis, scan, export and imaging are unchanged. UI: "Unlock physical drives" button that explains the UAC prompt.
Tests: malformed, oversized, replayed, unknown command, wrong peer, timeout, out-of-bounds read, identity change. Virtual disk read test in CI (Windows VHD with admin, Linux loop device).
[Reader design and test boundaries](../security/READER.md). Elevation on installed binaries awaits WP7. The quick scan uses the per-operation cache. Other operations read directly through the authenticated source.

WP4. Write assistant channel and logical formatting (EFF-01)
[x] monthe-eraser moves to crates/ipc; reuse Session, single-use token and sanitize::engine::refusals. Reader and writer stay separate binaries.
[ ] format{target, filesystem, label}: allow-list FAT32, exFAT, NTFS (Windows), ext4 (Linux); OS formatter called by absolute path with fixed argument list, no shell; label validated; refuse system, mounted-in-use, read-only, ambiguous identity; typed phrase FORMATER <label>; identity re-read just before; journal entry; progress as reported by the tool (indeterminate if none).
[x] UI screen: identity, capacity, current filesystem, data-loss warning, "formatting is not secure erasure". Feature device-format, off in releases; the screen says why.
[ ] Virtual-disk tests in CI for format and device.rs erase. docs/security/HARDWARE_VALIDATION.md: supported devices, procedure, interruption and unplug cases, sign-off by an independent reviewer.
WP4 not done: the two open boxes above (reason in COMPLETION_REPORT.md).
WP4 evidence: [validation protocol](../security/HARDWARE_VALIDATION.md). The UI and session simulate formatting. Linux laboratory formatters accept only newly created scratch images. Windows formatting, a full virtual-device erase through the locking backend, independent approval and real media validation remain outstanding.

WP5. Isolated preview
[x] Binary monthe-preview: receives at most N bytes on stdin, returns text, hex or a re-encoded PNG thumbnail (decode with the image crate, limits on dimensions and allocation). Move logic out of evidence::Store::preview.
[x] Sandbox: Windows low-integrity token + job object (memory cap, CPU time, one process); Linux landlock (no filesystem) + rlimits. 5 s timeout. Document what the sandbox does not prevent.
Tests: hostile headers, image bombs, truncated files, timeout, memory cap.
WP5 evidence: [preview boundary](../security/PREVIEW.md). The desktop package builds monthe-preview and monthe-reader from src-tauri/src/bin. On Windows the worker can still read user files and use the network.

WP6. Application features and first run
[x] First-run onboarding (10 steps of brief §5.2), stored as onboarding_version in settings; never touches storage.
[x] About (version, attribution, licence), legal document viewer (bundled), diagnostics screen.
[x] Back up sessions.db before any schema migration. Split App.tsx (1 039 lines) into one component per screen.
[ ] Extra features, in priority order (each with tests; stop and report if one grows large):
Drive health warning (read-only SMART/reliability data through the reader): advise imaging first on a failing drive; "unavailable" when not readable.
Scan options: choose file types and "free space only" (P8): faster, less CPU, fewer false positives.
Results: folder tree, sort and filter by type/size/date, select all filtered, keep folder structure on export, space needed shown before export.
Export manifest SHA256SUMS in the destination and a "verify export" action.
Keep awake during a long operation; taskbar/title completion notice.
Support bundle: versions, settings and error codes, no file names or paths; the user sees it before saving.
More signatures: RIFF (WAV, AVI), SQLite, 7z, RAR headers, each with a structural validator and hostile-input tests.
Dark theme following the system, keyboard shortcuts.
Rejected on purpose: update checks, cloud, telemetry (offline requirement); repair in place; RAID, macOS, mobiles (out of scope in D1).
WP6 progress: the viewer ships the user guide, SECURITY.md and the GPL text; the legal documents join it in WP8. The pre-migration copy of sessions.db is done; splitting App.tsx and the eight extra features are not started.

WP6 update: results screen split into Results.tsx with type filter, sorting, select all, space needed and optional folder structure; deep-scan type selection; WAV/AVI, SQLite, 7z and RAR 5 signatures; SHA256SUMS and export verification; drive health from the OS (unavailable on Linux); keep awake (Windows only); completion attention; support bundle; dark theme; Alt+1-6 shortcuts. Not done: free-space-only scan (P8, needs allocation maps), folder tree view, one file per screen for the remaining screens.

WP7. Installers
[x] Windows installer/windows/monthe.iss (Inno Setup, replaces the public NSIS/MSI): FR/EN; wizard images generated from the brand kit; welcome, licence (not preselected), privacy, security notice, requirements check (Windows x64 version, WebView2, disk space), type, folder, components, tasks, summary, progress, finish (launch unchecked, guide, release notes).
[x] Per-machine under Program Files (elevated helpers must not be user-replaceable). Stable AppId; upgrade keeps data; uninstall asks before deleting data (default No) and never touches recovered files. Record licence version and date, and disclose it. /VERYSILENT refused without /ACCEPTEULA=1. Static CRT in .cargo/config.toml. Binaries and helpers from one build.
[x] Linux .deb through Tauri bundle.linux.deb: helpers in /usr/lib/monthe-recovery, polkit policy, desktop entry, icons, dependencies; licence shown at first run.
Tests: fresh, upgrade from 0.1.0 package, custom folder, cancel, low disk space, uninstall with data kept; CI Windows runner (clean) and this PC; .deb install, launch under xvfb, upgrade, remove on CI.
WP7 status: installers pass their CI install tests; custom folder is refused by design; upgrade from 0.1.0, cancel and low-disk tests and an installation on the development PC were not done.
WP7 progress: installer/windows/monthe.iss (built by scripts/build_installer.py) and the .deb configuration exist. The install folder is fixed because the read assistant only trusts Program Files, so folder choice and the custom-folder test do not apply. CI runs fixtures/installer_test.ps1 and fixtures/deb_test.sh. Not done: install test on the owner's PC, upgrade from the 0.1.0 NSIS/MSI packages, cancel and low-disk-space tests, interactive wizard review.

WP8. Legal and documentation
[x] docs/legal/ FR and EN, each with a version: EULA, terms of use, privacy policy, disclaimer, security and data handling, copyright and trademark, third-party notices (generated from scripts/sbom.py with licence texts), contribution rules (DCO). The licence page must not add restrictions to the GPL. SPDX header in source files. Update SECURITY.md.
[x] Rewrite README.md (29 sections of brief §7). Guides A–G of brief §8 under docs/user-guides, docs/installation, docs/security, docs/technical, FR and EN; keep links from old paths.
WP8 note: the README follows the 29 topics of brief §7 grouped into 15 sections. The legal texts have had no legal review. Guides A and G stay at their old paths.

WP9. Screenshots and PDFs
[x] Real captures on synthetic images (fixtures/generate.py) with the CDP driver of tests/smoke.mjs plus screen control for native dialogs. Installer captures from a no-elevation build of the same script, stated as such.
[x] scripts/build_pdfs.mjs: Markdown to HTML to PDF with Chrome (cover, paginated contents, headers, footers, page numbers, revision history). Render pages to images and check them visually.
WP9 note: captures by apps/desktop/tests/capture.mjs on the image of scripts/demo_image.py, installer pages by scripts/capture_installer.ps1. Not captured: export to another disk (one physical disk here), the finish page of the wizard, Linux screens.

WP10. Release and report
[x] Version 0.2.0 everywhere (workspace, tauri.conf.json, package.json, installer). .github/workflows/release.yml builds packages, SBOM and SHA256SUMS as artifacts. Publishing a GitHub Release requires the owner's approval.
[x] docs/project/QA_REPORT.md (counts; automated / simulated / virtual-device / physical / installer configured / installation performed / not done), release notes, and COMPLETION_REPORT.md with the seven categories of brief §17.
5. Definition of done and limits

Done when every box above is ticked or recorded as incomplete with its reason, CI is green on main, installers install and uninstall on the CI runner and on this PC, and the report matches the evidence.

Cannot be validated by this work and must be written as such: real hardware formatting, erasure and USB media; independent security review; legal review; package signing (no certificate); interactive test on a physical Linux desktop; 32 GB throughput reference.