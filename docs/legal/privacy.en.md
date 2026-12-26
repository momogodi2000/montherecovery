# Privacy policy

> Version 1.0 · 2026-12-26 · Requires review by a lawyer before official publication. No legal review has taken place.

## Summary
Monthe Recovery works offline, without an account and without telemetry. The application code opens no network connection. The interface is displayed by a system component (Microsoft Edge WebView2 on Windows, WebKitGTK on Linux) governed by its vendor's rules.

## Data kept on the computer
| Data | Content | Windows location | Linux location | Retention |
|---|---|---|---|---|
| Sessions (`sessions.db`) | names, sizes, dates, offsets and digests of files found; source fingerprint and geometry; exports made | `%LOCALAPPDATA%\MontheRecovery` | `~/.local/share/monthe-recovery` | until deleted |
| Pre-migration copy (`sessions.v1.bak`) | older database | same | same | until "Delete all" |
| Settings (`config.toml`) | language, resource mode, masking, log retention | same | `~/.config/monthe-recovery` | until deleted |
| Logs | time, event code, masked subject | `...\MontheRecovery\logs` | `~/.local/state/monthe-recovery/logs` | 30 days by default |
| Accepted licence | version and date (Windows installer only) | registry `HKLM\Software\Monthe Recovery` | none | until uninstalled |

Recovered file names can be sensitive. The history is not encrypted: protection relies on your account and on disk encryption.

## What you create
Exported files, disk images, reports (which include the operator name you type), exported history and diagnostics are written where you choose. Diagnostics hold no file name or path.

## Your choices
Delete one session or all history, mask paths, set log retention. Windows uninstallation keeps the data unless you explicitly ask; removing the Linux package always keeps it (delete the folders above).

## Contact
ETS MONTHE NETWORK, Yaoundé, Cameroon · yvangodimomo@gmail.com. The publisher receives none of this data.
