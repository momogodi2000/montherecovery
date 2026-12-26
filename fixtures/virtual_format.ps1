# SPDX-License-Identifier: GPL-3.0-or-later
# CI only. Formats a virtual disk that this script has just created, then deletes it.
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Requires a disposable CI runner' }
$folder=[IO.Directory]::CreateTempSubdirectory('monthe-format-')
$vhd=Join-Path $folder.FullName 'synthetic.vhd'
$script=Join-Path $folder.FullName 'create.txt'
@"
create vdisk file="$vhd" maximum=128 type=fixed
attach vdisk
create partition primary
format fs=ntfs quick label=LABINIT
assign
exit
"@ | Set-Content -Encoding ascii -LiteralPath $script
& "$env:SystemRoot\System32\diskpart.exe" /s $script
if ($LASTEXITCODE -ne 0) { throw 'diskpart failed' }
try {
    $disk=@(Get-DiskImage -ImagePath $vhd | Get-Disk)
    if ($disk.Count -ne 1 -or $disk[0].IsSystem -or $disk[0].IsBoot) {throw 'Invalid virtual test disk'}
    $env:MONTHE_TEST_VHD=[string]$disk[0].Number
    $log=Join-Path $folder.FullName 'test.log'
    cargo test --locked -p privileged-helper --features device-format --lib format_a_new_virtual_disk -- --ignored --nocapture *>&1 | Tee-Object -FilePath $log
    if ($LASTEXITCODE -ne 0) {
        $tail=(Get-Content -LiteralPath $log -Tail 20) -join '%0A'
        Write-Output "::error::format on VHD failed%0A$tail"
        throw 'virtual format test failed'
    }
} finally {
    Dismount-DiskImage -ImagePath $vhd | Out-Null
    Remove-Item -Recurse -Force -LiteralPath $folder.FullName
}
