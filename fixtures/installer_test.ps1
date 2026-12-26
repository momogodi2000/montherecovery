# SPDX-License-Identifier: GPL-3.0-or-later
# Installs, upgrades and removes the Windows package. Needs an elevated shell.
# usage: installer_test.ps1 -Setup <setup.exe> [-Log <result file>]
param([Parameter(Mandatory)][string]$Setup, [string]$Log)
$ErrorActionPreference = 'Stop'
$app = Join-Path $env:ProgramFiles 'Monthe Recovery'
$data = Join-Path $env:LOCALAPPDATA 'MontheRecovery'
$key = 'HKLM:\SOFTWARE\Monthe Recovery'
$marker = Join-Path $data 'installer-test.marker'
$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

$setupLog = Join-Path $env:TEMP 'monthe-setup.log'
function Say($text) {
    Write-Output $text
    if ($Log) { Add-Content -LiteralPath $Log -Value $text -Encoding utf8 }
    # CI logs need a sign-in; annotations do not.
    if ($env:GITHUB_ACTIONS -and $text -match '^(FAIL|ERROR)') {
        $tail = if (Test-Path $setupLog) { (Get-Content $setupLog -Tail 8) -join '%0A' }
        Write-Output "::error::$text%0A$tail"
    }
}
function Check($ok, $name) { if (-not $ok) { Say "FAIL $name"; throw $name }; Say "PASS $name" }
function Invoke-Setup($extra) {
    (Start-Process -FilePath $Setup -ArgumentList ($quiet + $extra + "/LOG=$setupLog") -Wait -PassThru).ExitCode
}

trap { Say "ERROR $($_.Exception.Message) (line $($_.InvocationInfo.ScriptLineNumber))"; exit 1 }
Say "START $Setup"

# Never run over an installation the test did not create.
if (Test-Path $app) { Say 'FAIL an installation already exists'; exit 1 }

Check ((Invoke-Setup @()) -ne 0 -and -not (Test-Path $app)) 'silent install without /ACCEPTEULA=1 is refused'
$elsewhere = Join-Path $env:TEMP 'monthe-elsewhere'
Check ((Invoke-Setup @('/ACCEPTEULA=1', "/DIR=$elsewhere")) -ne 0 -and -not (Test-Path "$elsewhere\monthe-recovery.exe")) 'another folder is refused'

Check ((Invoke-Setup @('/ACCEPTEULA=1', '/TASKS=desktopicon')) -eq 0) 'fresh install'
foreach ($file in 'monthe-recovery.exe', 'monthe-reader.exe', 'monthe-formatter.exe', 'monthe-preview.exe', 'monthe.exe', 'LICENSE.txt', 'docs\USER_GUIDE.fr.md', 'unins000.exe') {
    Check (Test-Path (Join-Path $app $file)) "installed $file"
}
Check ((Get-ItemProperty $key).LicenseAccepted -eq 'GPL-3.0-or-later') 'licence acceptance recorded'
& (Join-Path $app 'monthe.exe') --help | Out-Null
Check ($LASTEXITCODE -eq 0) 'command line tool runs'

New-Item -ItemType Directory -Force $data | Out-Null
Set-Content -LiteralPath $marker -Value 'kept'
Check ((Invoke-Setup @('/ACCEPTEULA=1')) -eq 0) 'install over the existing version'
Check (Test-Path $marker) 'data kept by upgrade'

$uninstall = Start-Process -FilePath (Join-Path $app 'unins000.exe') -ArgumentList $quiet -Wait -PassThru
Check ($uninstall.ExitCode -eq 0) 'uninstall'
for ($i = 0; $i -lt 60 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 500 }
Check (-not (Test-Path $app)) 'program folder removed'
Check (-not (Test-Path $key)) 'registry entry removed'
Check (Test-Path $marker) 'silent uninstall keeps user data'
Remove-Item -LiteralPath $marker
Say 'DONE'
