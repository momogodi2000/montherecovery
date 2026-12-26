# Administrator and troubleshooting guide

## Deployment
Windows: per-machine installer, `/VERYSILENT /ACCEPTEULA=1 /LOG=file` for unattended use; program under `C:\Program Files\Monthe Recovery`. Linux: `apt install ./package.deb`. No service, driver, scheduled task or network access is added.

## Configuration
`config.toml` (see the privacy policy for its location): `langue` (`fr`/`en`), `resource_mode` (`eco`/`normal`/`fast`), `masquer_chemins`, `conserver_journaux_jours` (0–3650), `memoire_max_mio` (128–4096), `onboarding_version`. Unknown keys make the file invalid and the safe defaults apply. Real erasure cannot be enabled from this file.

## Diagnostics
**About → Diagnostics** shows versions, settings, session counts and the last event codes, and can save them. It holds no file name or path. Logs: `monthe-YYYY-MM-DD.log`.

## Common problems
| Problem | Check |
|---|---|
| Does not start | standard account; no other instance; WebView2 / WebKitGTK present |
| Cannot unlock a disk | installed copy; UAC or polkit prompt accepted; folder permissions unchanged |
| Database error after an upgrade | close the application; `sessions.v1.bak` holds the earlier database |
| Upgrade fails | close the application and run the installer with `/LOG` |

Never repair a damaged source drive with system tools before recovery.

## Support
Send the version, the steps, the error code and the saved diagnostics to yvangodimomo@gmail.com. Do not send recovered files or disk images. No response time is guaranteed, except the 7-day target for security reports.
