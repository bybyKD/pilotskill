# Offline installer checks with a fixture archive. Run on Windows with PowerShell.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$temp = Join-Path ([IO.Path]::GetTempPath()) ('pilotskill-test-' + [guid]::NewGuid().ToString('N'))
$oldLocal = $env:LOCALAPPDATA
$oldFixture = $env:PILOTSKILL_TEST_ARCHIVE
try {
    [IO.Directory]::CreateDirectory($temp) | Out-Null
    $env:LOCALAPPDATA = Join-Path $temp 'local'
    $fixture = Join-Path $temp 'fixture'
    [IO.Directory]::CreateDirectory($fixture) | Out-Null
    [IO.File]::WriteAllText((Join-Path $fixture 'pilotskill.exe'), 'new binary fixture')
    $archive = Join-Path $temp 'fixture.zip'
    Compress-Archive -Path (Join-Path $fixture 'pilotskill.exe') -DestinationPath $archive
    $env:PILOTSKILL_TEST_ARCHIVE = $archive
    $hash = (Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    $dest = Join-Path $env:LOCALAPPDATA 'Programs\PilotSkill\bin\pilotskill.exe'
    $oldFile = Join-Path $temp 'old.exe'
    [IO.File]::WriteAllText($oldFile, 'old official fixture')
    $oldHash = (Get-FileHash $oldFile -Algorithm SHA256).Hash.ToLowerInvariant()
    $template = Get-Content (Join-Path $root 'scripts/install-windows.template.ps1') -Raw
    $script = Join-Path $temp 'install.ps1'
    $template.Replace('__VERSION__','test').Replace('__SHA256__',$hash).Replace('__PREVIOUS_BINARY_HASHES__',("'"+$oldHash+"'")) |
        Set-Content -LiteralPath $script -Encoding UTF8
    function Invoke-WebRequest {
        param([switch]$UseBasicParsing, [string]$Uri, [string]$OutFile, [int]$TimeoutSec, [int]$MaximumRedirection)
        [IO.File]::Copy($env:PILOTSKILL_TEST_ARCHIVE, $OutFile)
    }
    & $script
    if (-not [IO.File]::Exists($dest)) { throw 'Install failed.' }
    & $script
    [IO.File]::WriteAllText($dest, 'unknown binary')
    $failed = $false
    try { & $script -Upgrade } catch { $failed = $true }
    if (-not $failed -or [IO.File]::ReadAllText($dest) -ne 'unknown binary') { throw 'Unknown binary was not preserved.' }
    [IO.File]::Copy($oldFile, $dest, $true)
    & $script -Upgrade
    if ([IO.File]::ReadAllText($dest) -ne 'new binary fixture') { throw 'Upgrade failed.' }
    if (@(Get-ChildItem (Split-Path $dest) -Filter '.pilotskill-backup-*.exe').Count -ne 1) { throw 'Backup missing.' }
    Write-Host 'Windows installer checks passed.'
} finally {
    $env:LOCALAPPDATA = $oldLocal
    $env:PILOTSKILL_TEST_ARCHIVE = $oldFixture
    if ([IO.Directory]::Exists($temp)) { [IO.Directory]::Delete($temp, $true) }
}
