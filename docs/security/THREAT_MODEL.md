# Threat model · Monthe Recovery 0.2 design

This assessment describes the 0.1.0 starting point and proposed controls.
Reconciled with the 14 threats of the owner's brief, section 6 (table below).

## Assets and boundaries

Preserve source bytes, correct disk identity, user consent, destination integrity,
evidence metadata, recovered contents and build provenance. Treat all media, file
names, labels, previous sessions and renderer inputs as untrusted.

* The standard-user WebView sends typed requests to the Rust engine. Native dialogs own path selection. The engine must recheck all IDs and states.
* The engine reads images locally. A future elevated reader may return bounded bytes for an enumerated disk. Its token and handles must stay inside that process.
* Release builds exclude real erasure. The stdin helper `monthe-eraser` is for simulation and lab images only.
* `monthe-formatter` is elevated on demand over the same verified local channel as the reader. It accepts only the format, confirmation and execution requests, and itself refuses anything that is not a removable, writable, unambiguous medium without the system or the program on it; the identity the person confirmed is compared again just before writing. It calls the system formatter by absolute path with a fixed argument list. Residual risks: a USB hard disk full of data counts as removable; a medium swapped between the last check and the formatter's own open of the drive letter is not detected.
* A restricted worker decodes previews and returns a new thumbnail; see [PREVIEW.md](PREVIEW.md).
* Local storage includes SQLite, sidecars, configuration, logs, receipts and reports. Export folders may be shared or removable.
* CI produces artifacts. An installer with machine privileges must protect all executable paths and update them as one version.

Malware already running as the same user is only partly in scope. It can read user
files and interfere with the UI. Peer checks reduce accidental cross-session access.
A compromised kernel, administrator or firmware defeats local guarantees.

| # | Threat | Existing protection and next control | Residual risk or validation |
|---|---|---|---|
| 1 | Source altered by recovery | Read-only BlockSource. Verify hashes before and after corpus runs. | Other software can write concurrently. |
| 2 | Export overwrites original media | Physical destination checks and no-clobber publication. Revalidate volume handles. | Remount races, aliases and layered storage. |
| 3 | Disk replacement during resume | Compare geometry and sampled fingerprints. Check handle identity again. | Unsampled changes or cloned identifiers. |
| 4 | Corrupt offsets, cycles or overflow | Checked ranges, traversal limits and release overflow checks. Expand hostile corpus. | Parser logic errors. |
| 5 | CPU or memory exhaustion | Candidate paging, bounded samples, cancellation. Add decode and time budgets. | Slow or blocked kernel I/O. |
| 6 | Code execution through preview | Restricted worker process, re-encoded thumbnail, limits and timeout. | File reads on Windows, network access, decoder vulnerabilities. |
| 7 | Malicious path or report content | Native folder selection and safe export names. Test links, reserved names and spreadsheet formulas. | External viewers and concurrent directory changes. |
| 8 | Unauthorized elevated client | No public elevated reader. Require private endpoint, peer credentials and verified installed binary. | Same-user process injection. |
| 9 | Replayed or oversized command | Current writer bounds lines and consumes a temporary token. Require length, version, sequence and deadline checks. | Crash or stalled peer. |
| 10 | Wrong disk erased or formatted | Compile out physical actions. Require frozen identity, lock, phrase and hazard refusals in laboratory builds. | Independent review and unplug testing pending. |
| 11 | Interrupted job appears successful | Checkpoints and verified exports. Exercise power loss and classify uncertain outcomes explicitly. | Cached writes and firmware behavior. |
| 12 | Sensitive metadata retained | Path masking, history deletion and local journal. Cover backup copies and SQLite WAL in retention guidance. | Other users with file access and old backups. |
| 13 | False recovery or sanitization assurance | Label partial results, include verification and media limits. Test truncated samples. | Structural validity cannot establish original content. |
| 14 | Replaced installer, helper or dependency | Locked dependencies, audits and checksums. Require protected install roots, provenance and signature verification. | Unsigned builds and compromised CI remain risks. |

## Coverage of the brief's threat list
| Brief §6 | Rows above |
|---|---|
| Malicious storage devices | 3, 4, 10 |
| Corrupted filesystems | 4, 5 |
| Malformed file metadata | 4, 7 |
| Malicious recovered files | 6 |
| Privileged process abuse | 8, 10 |
| IPC attacks | 8, 9 |
| Path traversal | 7 |
| Arbitrary file access | 2, 7, 8 |
| Unauthorized device writes | 10 |
| Dependency vulnerabilities | 14 |
| Race conditions | 2, 3, 7 |
| Resource exhaustion | 5 |
| Log and evidence manipulation | 11, 13. Reports and journals are local files without signature: a user with access to them can alter them. |
| Sensitive information exposure | 12 |

Review gates are recorded in [the plan](../project/PLAN_V0.2.md).
An automated test cannot supply independent reviewer approval.
