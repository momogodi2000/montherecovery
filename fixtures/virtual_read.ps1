# SPDX-License-Identifier: GPL-3.0-or-later
# CI only. A unique, new virtual disk is attached read-only and never initialized.
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Requires a disposable CI runner' }
$folder=[IO.Directory]::CreateTempSubdirectory('monthe-vhd-')
$vhd=Join-Path $folder.FullName 'synthetic.vhd'
$script=Join-Path $folder.FullName 'create.txt'
if (Test-Path -LiteralPath $vhd) {throw 'Expected a fresh VHD path'}
@"
create vdisk file="$vhd" maximum=64 type=fixed
exit
"@ | Set-Content -Encoding ascii -LiteralPath $script
& "$env:SystemRoot\System32\diskpart.exe" /s $script
$before=(Get-FileHash -LiteralPath $vhd).Hash
Mount-DiskImage -ImagePath $vhd -Access ReadOnly -NoDriveLetter | Out-Null
try {
    $disk=@(Get-DiskImage -ImagePath $vhd | Get-Disk)
    if ($disk.Count -ne 1 -or !$disk[0].IsReadOnly -or $disk[0].IsSystem -or $disk[0].IsBoot) {throw 'Invalid virtual test disk'}
    $env:MONTHE_TEST_VHD=[string]$disk[0].Number
    cargo test --locked -p monthe-reader --test virtual_media -- --ignored
} finally {
    Dismount-DiskImage -ImagePath $vhd
}
if ((Get-FileHash -LiteralPath $vhd).Hash -ne $before) { throw 'Source modified' }
