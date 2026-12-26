# Engineering audit · 0.1.0 before WP2

Scope covers the code on main at c213ed5 and WP0 tests. Implemented means a working path exists within the stated limits. Hardware claims require separate evidence. See [measurements](PERFORMANCE.md), [coverage](../project/TRACEABILITY_MATRIX.md) and [limitations](../project/COMPATIBILITY.md).

| Capability | State | Evidence and boundary |
|---|---|---|
| Offline CLI, read-only image access, partition diagnosis | Implemented | block-io, partition and recovery-core. Synthetic images and source digest checks. |
| FAT32, exFAT, NTFS, EXT4 | Partial | All 24 synthetic digest checks passed. Limited metadata variants and deletion recovery. |
| Deep recovery and duplicate groups | Partial | carving and evidence. Validation varies by format. Only bounded files get digests. |
| Device access and inventory | Partial | Commands run as user. No authenticated elevated reader. |
| Export, imaging and migration | Not proven on hardware | Local test doubles, synthetic copies, journal and refusal tests. Only one physical disk. |
| SQLite restart, reports and local history | Implemented | evidence schema v2, receipt tests, JSON/CSV/PDF. Migration backup missing. |
| Preview | Partial | Bounded samples, encoded media reaches WebView. No decoder isolation. |
| Desktop FR/EN, settings and progress | Partial | Layout and IPC tests. No onboarding, resource policy or complete bilingual error audit. |
| Erasure | Partial | Simulation and image backend. Physical backend compiled out by default. Privileged transport missing. |
| Logical format | Missing | No formatter, review, or virtual tests. |
| Installation | Partial | NSIS/MSI and Linux CI build paths. No validated install lifecycle or signature. |
| Guides and compliance | Partial | Existing bilingual guides and licence. Missing reviewed disclosures and illustrated manuals. |
| Extra WP6 functions | Missing or partial | Flat results with paging and search, per-export hashes. No full tree, manifest verification, SMART, or allocation filter. |

## Findings ordered by dependency

Severity reflects plausible impact. Priority names the first work package responsible.

| ID | Severity | Observation and recommendation | Dependency | Priority |
|---|---|---|---|---|
| P1 | Medium | App.tsx polls history every 1.5 s. Refresh on state and visibility changes. | Tauri events | WP2 |
| P6 | Low | Both release profiles omit LTO and stripping. Enable thin LTO and retain overflow checks. | rebuild | WP2 |
| P7 | Medium | Each Store::open starts a migration transaction. Reuse connections and separate reading from WAL writes. | SQLite locking tests | WP2 |
| P4 | Medium | Store::run rereads every candidate up to 16 MiB. Hash size collisions in a cancellable pass. | size index | WP2 |
| P5 | Medium | ImageSource seeks under a mutex. Bound read ahead and fall back on exact reads after errors. | BlockSource | WP2 |
| P2 | Medium | Repeated process launches for disk inventory. Compare native snapshots against existing output without dropping identity checks. | platform | WP2 |
| P3 | Medium | standard_account spawns a process. Check the current token natively and fail closed. | platform | WP2 |
| S1 | High | Reader elevation missing. Bind a bounded read-only protocol to verified peers and device identity. | P2, P5 | WP3 |
| S2 | Critical | Write protocol on stdin lacks authenticated transport. Keep physical features out of distribution. | IPC and independent review | WP4 |
| S3 | High | Browser decodes untrusted images. Re-encode with resource limits and OS isolation. | platform | WP5 |
| S4 | High | Source samples cannot detect every swap. Revalidate opened handles and destination volume before publishing. | native identity | WP3–6 |
| S5 | Medium | SQLite v1 migration has no recovery copy. Back up before schema change, disclose retention. | consistent SQLite backup | WP6 |
| P8 | Medium | Deep scans visit allocated space. Offer verified free ranges only where allocation metadata is reliable. | filesystem adapters | WP6 |
| S6 | High | Unsigned installers and missing protected helper location. Verify ACLs and package integrity. | clean runners, certificate | WP7–10 |
| S7 | Medium | Technical defaults and legal disclosures can diverge. Review bilingual terms against shipped binaries. | feature freeze and lawyer | WP8–10 |
