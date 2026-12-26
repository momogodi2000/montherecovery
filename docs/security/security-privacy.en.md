# Security and privacy guide

## Permission boundaries
| Process | Rights | Can do |
|---|---|---|
| `monthe-recovery` (interface and engine) | standard user; refuses to start elevated | read images, export, report |
| `monthe-reader` | elevated on request | list disks, open one, read ranges |
| `monthe-preview` | restricted | decode one bounded sample |
| `monthe-eraser` | not shipped | laboratory and simulation only |

## Communication between processes
Private named pipe (Windows) or socket (Linux), both ends verified, typed length-limited messages with sequence numbers, 60 s idle timeout. Details: [READER.md](READER.md).

## Preview isolation
See [PREVIEW.md](PREVIEW.md). On Windows the worker can still read the user's files and use the network.

## Data and audit logs
See the [privacy policy](../legal/privacy.en.md). Logs hold time, event code and a masked subject. They are plain files without signature: they help diagnosis, they are not evidence.

## Destructive operations
Real erasure is compiled out of released packages. Formatting is compiled in for removable media only, through a separate elevated assistant that holds no erasure code, on the owner's decision of 26 December 2026, before physical validation. Activating erasure would require the [hardware validation protocol](HARDWARE_VALIDATION.md) and an independent review.

## Current limits
No independent audit; unsigned packages; same-user malware only partly covered; history not encrypted; parsers not fuzzed by a dedicated campaign. See the [threat model](THREAT_MODEL.md). Report flaws as described in [SECURITY.md](../../SECURITY.md).
