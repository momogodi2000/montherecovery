# Privacy policy

> Version 1.1 · 2026-12-31 · Requires review by a lawyer before official publication. No legal review has taken place.

## Summary
Monthe Recovery works offline, without an account and without telemetry. Recovery opens no network connection. New builds optionally contact https://monthenetwork.com to check versions, manually or after you enable automatic checks. Requests contain only app name, version, platform and release channel; the server also receives normal connection metadata such as IP address. No file, drive identity, scan result or diagnostic is uploaded. Update preferences are stored in the local WebView; a downloaded update package stays in the application data folder, under `updates`. Donations open the official portal in your browser; GeniusPay handles checkout and the portal retains payment references, amount, currency, application and status. No payment secret is stored in the recovery app. The interface is displayed by a system component (Microsoft Edge WebView2 on Windows, WebKitGTK on Linux) governed by its vendor's rules.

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
