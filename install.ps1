# Install openstudio on Windows (x64).
#
#   irm https://raw.githubusercontent.com/8liam/openstudio/main/install.ps1 | iex
#
# Environment:
#   OPENSTUDIO_VERSION      Release to install, e.g. 0.1.0-alpha.5. Defaults to the newest.
#   OPENSTUDIO_INSTALL_DIR  Install folder. Defaults to %LOCALAPPDATA%\Programs\openstudio.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Repo = '8liam/openstudio'
$Platform = 'windows-x64'

function Fail([string]$Message) {
    Write-Host "openstudio install: $Message" -ForegroundColor Red
    throw $Message
}

$arch = $env:PROCESSOR_ARCHITEW6432
if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
if ($arch -ne 'AMD64') {
    Fail "no build for Windows $arch. Builds exist for Windows x64, macOS Apple Silicon and Linux x86_64."
}

[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

if ($env:OPENSTUDIO_VERSION) {
    $version = $env:OPENSTUDIO_VERSION.TrimStart('v')
    $url = "https://github.com/$Repo/releases/download/v$version/openstudio-$version-$Platform.zip"
} else {
    # Releases are listed newest first. Take the newest one that has a Windows build,
    # prereleases included.
    $releases = Invoke-RestMethod -UseBasicParsing -Headers @{ Accept = 'application/vnd.github+json' } `
        -Uri "https://api.github.com/repos/$Repo/releases?per_page=30"
    $asset = $releases |
        ForEach-Object { $_.assets } |
        Where-Object { $_.name -like "*-$Platform.zip" } |
        Select-Object -First 1
    if (-not $asset) { Fail "could not find a $Platform release at https://github.com/$Repo/releases" }
    $url = $asset.browser_download_url
}

$archive = Split-Path -Leaf $url
$version = $archive -replace '^openstudio-', '' -replace "-$Platform\.zip$", ''
$dest = if ($env:OPENSTUDIO_INSTALL_DIR) { $env:OPENSTUDIO_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\openstudio' }
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("openstudio-install-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null

try {
    Write-Host "Downloading openstudio $version for $Platform"
    $zip = Join-Path $tmp $archive
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip
    Invoke-WebRequest -UseBasicParsing -Uri "$url.sha256" -OutFile "$zip.sha256"

    $expected = ((Get-Content -Raw "$zip.sha256").Trim() -split '\s+')[0].ToLowerInvariant()
    $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
    if ($expected -ne $actual) { Fail "checksum mismatch for $archive" }
    Write-Host 'Checksum verified'

    $unpacked = Join-Path $tmp 'unpacked'
    Expand-Archive -Path $zip -DestinationPath $unpacked
    if (-not (Test-Path (Join-Path $unpacked 'openstudio.exe'))) { Fail 'archive has no openstudio.exe' }

    if (Get-Process -Name openstudio -ErrorAction SilentlyContinue) {
        Fail 'openstudio is running. Close it and run the installer again.'
    }
    if (Test-Path $dest) {
        # Only replace a folder that holds an earlier openstudio install.
        $previous = Join-Path $dest 'openstudio.exe'
        $empty = -not (Get-ChildItem -Force $dest | Select-Object -First 1)
        if (-not ((Test-Path $previous) -or $empty)) {
            Fail "$dest exists and is not an openstudio install. Set OPENSTUDIO_INSTALL_DIR to another folder."
        }
        Remove-Item -Recurse -Force $dest
    }
    New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force | Out-Null
    Move-Item -Path $unpacked -Destination $dest

    $exe = Join-Path $dest 'openstudio.exe'
    $programs = [Environment]::GetFolderPath('Programs')
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut((Join-Path $programs 'openstudio.lnk'))
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $dest
    $shortcut.Save()

    Write-Host "Installed $exe"
    Write-Host 'Start it from the Start menu: openstudio'
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
