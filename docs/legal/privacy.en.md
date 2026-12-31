# Privacy policy

> Version 1.1 · 2026-12-31 · Requires review by a lawyer before official publication. No legal review has taken place.

## Summary
Monthe Recovery works offline, without an account and without telemetry. Recovery and diagnosis open no network connection. The application contacts https://monthenetwork.com only in these cases, and the server also receives normal connection metadata such as the IP address:

- **Update check**, manually or after you turn automatic checks on: application name, version, platform and release channel. A downloaded update package stays in the application data folder, under `updates`.
- **Donation**, when you press the button: a random identifier, the application name, amount, country, interface language and, only if you type it, your email address. You pay on a page that opens in your browser; the payment is processed by GeniusPay, which receives what you enter there under its own privacy rules. No bank details are entered in the application. The portal retains the payment reference, amount, currency, country, application and status. The identifier of your last donation is kept on this computer so that you can check its status.
- **Support request**, when you press Send: any files you add yourself (at most two PNG, JPEG, PDF or text files, 2 MB in total, each listed before sending; only the file name travels, not its folder), the category, your email address, optional name, subject, message, application version, system (Windows or Linux), language and, only if you tick the box, the technical information shown to you beforehand (version, system, processor type, language and error codes of the session). The application adds no file, file name, path, drive identity, serial number, scan result or recovered content by itself.

The portal keeps donation and support records as needed to handle them; write to the publisher to ask for access or deletion. The interface is displayed by a system component (Microsoft Edge WebView2 on Windows, WebKitGTK on Linux) governed by its vendor's rules.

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
ETS MONTHE NETWORK, Yaoundé, Cameroon · yvangodimomo@gmail.com. The publisher receives none of the data in this table.
