# Security and data handling

> Version 1.0 · 2026-12-26 · Requires review by a lawyer before official publication. No legal review has taken place.

- The application runs with a standard account and refuses to start as administrator or root.
- Sources are opened read-only. Exporting to the source disk is refused.
- Only `monthe-reader` can be elevated (UAC or polkit); it offers inventory and reading only.
- Previews are decoded by a restricted process. On Windows that process can still read the user's files and use the network.
- Logs and reports are unsigned local files: someone with access to the account can change them.
- Malware already running in your session is only partly covered.

Details: `docs/security/THREAT_MODEL.md`. To report a vulnerability, see `SECURITY.md`.
