<#
.SYNOPSIS
    Archon Windows PowerShell Installer
    Downloads pre-compiled Archon CLI binary, verifies SHA256 checksum, and adds to PATH.

.EXAMPLE
    irm https://archon.dev/install.ps1 | iex
    irm https://raw.githubusercontent.com/WantedChip/archon/main/scripts/install.ps1 | iex
#>

$ErrorActionPreference = "Stop"

Import-Module Microsoft.PowerShell.Utility -ErrorAction SilentlyContinue

function Get-Sha256Checksum([string]$FilePath) {
    if (Get-Command Get-FileHash -ErrorAction SilentlyContinue) {
        return (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLower()
    }
    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($FilePath)
    try {
        $hashBytes = $sha256.ComputeHash($stream)
        return ([System.BitConverter]::ToString($hashBytes) -replace "-","").ToLower()
    } finally {
        $stream.Close()
        $sha256.Dispose()
    }
}


$Repo = "WantedChip/archon"
$Target = "x86_64-pc-windows-msvc"
$InstallDir = Join-Path $HOME ".archon\bin"

Write-Host "==============================================" -ForegroundColor Cyan
Write-Host " Archon CLI Windows Installer" -ForegroundColor Cyan
Write-Host "==============================================" -ForegroundColor Cyan

# Resolve Release Tag
$Tag = $env:ARCHON_VERSION
if (-not $Tag) {
    Write-Host "Resolving latest release tag from GitHub..." -ForegroundColor Yellow
    try {
        $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "ArchonInstaller" }
        $Tag = $Release.tag_name
    } catch {
        $Tag = "v0.1.0"
    }
}

if (-not $Tag.StartsWith("v")) {
    $Tag = "v$Tag"
}

Write-Host "Installing Archon version: $Tag ($Target)" -ForegroundColor Yellow

$ArchiveName = "archon-$Tag-$Target.zip"
$DownloadUrl = "https://github.com/$Repo/releases/download/$Tag/$ArchiveName"
$ChecksumsUrl = "https://github.com/$Repo/releases/download/$Tag/SHA256SUMS.txt"

$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $TempDir -Force | Out-Null

try {
    $ZipPath = Join-Path $TempDir $ArchiveName
    Write-Host "Downloading $ArchiveName..." -ForegroundColor Yellow
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $ZipPath -UseBasicParsing

    # Verify Checksum
    Write-Host "Verifying SHA256 checksum..." -ForegroundColor Yellow
    try {
        $ChecksumFile = Join-Path $TempDir "SHA256SUMS.txt"
        Invoke-WebRequest -Uri $ChecksumsUrl -OutFile $ChecksumFile -UseBasicParsing
        $ExpectedLine = Get-Content $ChecksumFile | Where-Object { $_ -match [regex]::Escape($ArchiveName) } | Select-Object -First 1
        if ($ExpectedLine) {
            $ExpectedHash = ($ExpectedLine -split "\s+")[0].ToLower()
            $ActualHash = Get-Sha256Checksum -FilePath $ZipPath

            if ($ExpectedHash -ne $ActualHash) {
                Write-Error "Checksum verification failed! Expected: $ExpectedHash, Actual: $ActualHash"
                exit 1
            }
            Write-Host "✓ SHA256 checksum verified: $ActualHash" -ForegroundColor Green
        }

    } catch {
        Write-Host "Warning: Could not fetch SHA256SUMS.txt for online validation." -ForegroundColor DarkYellow
    }

    # Extract
    Write-Host "Extracting archive..." -ForegroundColor Yellow
    Expand-Archive -Path $ZipPath -DestinationPath $TempDir -Force

    $Bin = Get-ChildItem -Path $TempDir -Filter "archon.exe" -Recurse | Select-Object -First 1
    if (-not $Bin) {
        Write-Error "Could not locate archon.exe in extracted archive."
        exit 1
    }

    # Install
    if (-not (Test-Path $InstallDir)) {
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    }

    $DestBin = Join-Path $InstallDir "archon.exe"
    Copy-Item -Path $Bin.FullName -Destination $DestBin -Force

    Write-Host "==============================================" -ForegroundColor Green
    Write-Host " Archon CLI installed to: $DestBin" -ForegroundColor Green
    Write-Host "==============================================" -ForegroundColor Green

    # Add to User PATH if missing
    $UserPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
    if ($UserPath -notlike "*$InstallDir*") {
        $NewPath = "$UserPath;$InstallDir"
        [System.Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        $env:Path = "$env:Path;$InstallDir"
        Write-Host "Added $InstallDir to user PATH." -ForegroundColor Yellow
    }

    Write-Host "Run 'archon --version' to get started." -ForegroundColor Green
} finally {
    Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
}
