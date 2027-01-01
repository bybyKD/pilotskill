# Test the published one-line installer in an isolated Windows user directory.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$temp = Join-Path ([IO.Path]::GetTempPath()) ('pilotskill-release-test-' + [guid]::NewGuid().ToString('N'))
$oldLocal = $env:LOCALAPPDATA
try {
    $remote = Invoke-RestMethod 'https://bybykd.github.io/pilotskill/install.ps1' -TimeoutSec 60
    if ($remote -isnot [string]) { throw 'The published installer was not served as text.' }
    $local = [IO.File]::ReadAllText((Join-Path $root 'docs/install.ps1'))
    if ($remote.Replace("`r`n","`n").TrimEnd() -cne $local.Replace("`r`n","`n").TrimEnd()) {
        throw 'Published installer differs from the reviewed repository version.'
    }
    $env:LOCALAPPDATA = $temp
    $remote | Invoke-Expression
    $binary = Join-Path $temp 'Programs/PilotSkill/bin/pilotskill.exe'
    if (-not [IO.File]::Exists($binary)) { throw 'Installed executable missing.' }
    & $binary --version
    if ($LASTEXITCODE -ne 0) { throw 'Version check failed.' }
    & $binary demo
    if ($LASTEXITCODE -ne 0) { throw 'Demo failed.' }
    Write-Host 'Published Windows installer smoke test passed.'
} finally {
    $env:LOCALAPPDATA = $oldLocal
    if ([IO.Directory]::Exists($temp)) { [IO.Directory]::Delete($temp, $true) }
}
