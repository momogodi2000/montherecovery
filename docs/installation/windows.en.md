# Windows installation guide

## Requirements
Windows 10 version 1809 or later, 64-bit (x64); Microsoft Edge WebView2 runtime (present on current Windows); administrator approval for the installation only. Tested on Windows 11 and on Windows Server in continuous integration; not tried on Windows 10.

## Get and check the package
The package is `Monthe-Recovery-<version>-windows-x64-setup.exe`, produced by the repository's CI (artifact `monthe-recovery-windows-x64`) or by `python scripts/build_installer.py`. Compare its digest with `SHA256SUMS`:

```powershell
Get-FileHash .\Monthe-Recovery-0.2.0-windows-x64-setup.exe -Algorithm SHA256
```

It is **not signed**: Windows SmartScreen warns about an unknown publisher. Continue only if the digest matches.

## The wizard
1. Language (French or English) and welcome.
2. Licence (GPL): choose "I accept" to continue; nothing is preselected.
3. Privacy text.
4. Security notice.
5. Installation type: typical, or custom (application, user guides, command-line tool).
6. Additional task: desktop shortcut (off by default).
7. Summary, then progress.
8. Finish: launch, open the guide, view the release notes (all unticked).

There is **no folder choice**: the program goes to `C:\Program Files\Monthe Recovery`, because the elevated read assistant only trusts that protected folder. A missing WebView2 or an unsupported Windows stops the wizard with a message.

Silent installation requires accepting the licence: `/VERYSILENT /ACCEPTEULA=1`.

These screenshots come from a no-elevation build of the same script, stopped before installing.


![Welcome](../images/installer/en/01-welcome.png)

![Licence](../images/installer/en/02-licence.png)

![Privacy](../images/installer/en/03-privacy.png)

![Security notice](../images/installer/en/04-security.png)

![Components](../images/installer/en/05-components.png)

![Additional tasks](../images/installer/en/06-tasks.png)

![Summary](../images/installer/en/07-summary.png)

## First launch and permissions
Start it from the Start menu with a standard launch (not "Run as administrator"). Only **Unlock physical drive** triggers a UAC prompt.

## Upgrade
Run the newer installer. History and settings are kept. A 0.1.0 per-user installation is a separate copy: uninstall it in Windows Settings.

## Uninstall
Windows Settings → Apps, or the Start menu entry. You are asked whether to delete history, settings and logs; the answer defaults to **No**. Exported and recovered files are never touched.

## Troubleshooting
| Symptom | Action |
|---|---|
| "WebView2 is missing" | install the WebView2 Runtime from Microsoft |
| The application closes immediately | do not run it as administrator |
| `READER_UNAVAILABLE` | run the installed copy and accept the UAC prompt; an administrator account different from yours may be refused |
| Installation log needed | run the installer with `/LOG=install.log` |
