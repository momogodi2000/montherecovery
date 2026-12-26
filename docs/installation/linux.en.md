# Linux installation guide

## Requirements
x86_64, a desktop session, WebKitGTK 4.1 and GTK 3 (installed as dependencies), polkit (`pkexec`) to read physical disks. The `.deb` is built and install-tested on the CI's Ubuntu runner only; no interactive test on a physical Linux desktop has been done.

## Get and check the package
The CI artifact `monthe-recovery-linux-x64` holds the `.deb`, an AppImage and `SHA256SUMS`.

```sh
sha256sum -c SHA256SUMS
```

## Install
```sh
sudo apt install ./"Monthe Recovery"_*_amd64.deb
```

| Installed | Path |
|---|---|
| Application | `/usr/bin/monthe-recovery` |
| Preview worker | `/usr/bin/monthe-preview` |
| Read assistant | `/usr/lib/monthe-recovery/monthe-reader` |
| Polkit policy | `/usr/share/polkit-1/actions/com.monthenetwork.recovery.policy` |
| Desktop launcher and icons | created by the package |

The licence is shown in the first-launch guide and under **About**.

## Launch and permissions
Open **Monthe Recovery** from the application menu, as your normal user. **Unlock physical drive** opens a polkit prompt for the read assistant only. Images need no permission.

## AppImage
Make it executable and run it. It can work on images, but it **cannot unlock physical drives**, because the assistant must be installed in a root-owned folder.

## Upgrade and remove
Install the newer package the same way. To remove: `sudo apt remove <package name>` (`dpkg -I file.deb` shows the name). Your data in `~/.local/share/monthe-recovery`, `~/.config/monthe-recovery` and `~/.local/state/monthe-recovery` is kept; delete those folders yourself if wanted.

## Troubleshooting
| Symptom | Action |
|---|---|
| Missing library | install with `apt`, which resolves dependencies |
| No unlock prompt | check that a polkit agent runs in your session |
| Preview unavailable | the kernel must support Landlock |
| Refuses to start | do not run it with `sudo` |
