# PilotSkill Windows installer. Generated from the release's pinned archive hash.
param([switch]$Upgrade)
& {
    param([bool]$UpgradeRequested)
    $ErrorActionPreference = 'Stop'
    $version = '0.1.0-beta.5'
    $expected = 'eec7d708993ac8e501858300ddf7b348ccc8627bd87ac3071fb0d6922a681008'
    $previousHashes = @()
    $base = 'https://github.com/bybyKD/pilotskill/releases/download/v0.1.0-beta.5'
    if ($env:OS -ne 'Windows_NT') { throw 'This installer requires Windows.' }
    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
    if ($arch -ne 'AMD64') { throw 'This beta supports x86-64 Windows only.' }
    if (-not $env:LOCALAPPDATA) { throw 'LOCALAPPDATA is not set.' }
    if ($expected -notmatch '^[a-f0-9]{64}$') { throw 'Installer checksum is not configured.' }

    function Assert-NoReparse([string]$Path) {
        $current = [IO.Path]::GetFullPath($Path)
        while ($current) {
            $item = Get-Item -LiteralPath $current -Force -ErrorAction SilentlyContinue
            if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw "Refusing to use a symbolic link or junction: $current"
            }
            $parent = [IO.Directory]::GetParent($current)
            if (-not $parent) { break }
            $current = $parent.FullName
        }
    }
    function File-Hash([string]$Path) {
        (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $bin = Join-Path $env:LOCALAPPDATA 'Programs\PilotSkill\bin'
    $dest = Join-Path $bin 'pilotskill.exe'
    Assert-NoReparse $dest
    $temp = Join-Path ([IO.Path]::GetTempPath()) ('pilotskill-' + [guid]::NewGuid().ToString('N'))
    $stage = $null
    $lock = $null
    $lockPath = Join-Path $bin '.pilotskill-install-lock'
    $oldProtocol = [Net.ServicePointManager]::SecurityProtocol
    try {
        [IO.Directory]::CreateDirectory($temp) | Out-Null
        $archive = Join-Path $temp 'release.zip'
        [Net.ServicePointManager]::SecurityProtocol = $oldProtocol -bor [Net.SecurityProtocolType]::Tls12
        $url = "$base/pilotskill-$version-windows-x86_64.zip"
        Write-Host "Downloading PilotSkill $version for Windows x86-64..."
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $archive -TimeoutSec 180 -MaximumRedirection 5
        if ((File-Hash $archive) -ne $expected) { throw 'Checksum mismatch. Nothing was installed.' }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($archive)
        try {
            $entries = @($zip.Entries | Where-Object { $_.FullName -ceq 'pilotskill.exe' })
            if ($entries.Count -ne 1 -or $entries[0].Length -le 0 -or $entries[0].Length -gt 209715200) {
                throw 'Invalid binary in release archive.'
            }
            $downloaded = Join-Path $temp 'pilotskill.exe'
            $inputStream = $entries[0].Open()
            try {
                $outputStream = [IO.File]::Open($downloaded, [IO.FileMode]::CreateNew)
                try { $inputStream.CopyTo($outputStream) } finally { $outputStream.Dispose() }
            } finally { $inputStream.Dispose() }
        } finally { $zip.Dispose() }

        Assert-NoReparse $dest
        [IO.Directory]::CreateDirectory($bin) | Out-Null
        Assert-NoReparse $lockPath
        $lock = [IO.File]::Open($lockPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        Assert-NoReparse $dest
        $oldHash = $null
        if ([IO.File]::Exists($dest)) {
            $oldHash = File-Hash $dest
            if ($oldHash -eq (File-Hash $downloaded)) {
                Write-Host "PilotSkill is already installed at $dest"
                return
            }
            if (-not $UpgradeRequested) { throw 'A different binary exists. Use -Upgrade for a verified older release.' }
            if ($previousHashes -notcontains $oldHash) { throw 'Existing binary is not a supported official release. Nothing was replaced.' }
        } elseif (Test-Path -LiteralPath $dest) {
            throw 'Destination exists and is not a regular file.'
        }
        $stage = Join-Path $bin ('.pilotskill-stage-' + [guid]::NewGuid().ToString('N'))
        [IO.File]::Copy($downloaded, $stage, $false)
        Assert-NoReparse $dest
        if ($oldHash) {
            if ((File-Hash $dest) -ne $oldHash) { throw 'Existing binary changed during upgrade.' }
            $backup = Join-Path $bin ('.pilotskill-backup-' + [guid]::NewGuid().ToString('N') + '.exe')
            [IO.File]::Replace($stage, $dest, $backup)
            Write-Host "Previous binary backed up to $backup"
        } else {
            [IO.File]::Move($stage, $dest)
        }
        $stage = $null
        Write-Host "Installed PilotSkill to $dest"
        Write-Host "Run: & `"$dest`" demo"
        Write-Host 'Your PATH and Codex settings were left unchanged.'
    } finally {
        [Net.ServicePointManager]::SecurityProtocol = $oldProtocol
        if ($stage -and [IO.File]::Exists($stage)) { [IO.File]::Delete($stage) }
        if ($lock) {
            $lock.Dispose()
            [IO.File]::Delete($lockPath)
        }
        if ([IO.Directory]::Exists($temp)) { [IO.Directory]::Delete($temp, $true) }
    }
} ([bool]$Upgrade)
