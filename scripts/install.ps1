<#
.SYNOPSIS
    Archon Windows PowerShell Installer
    Downloads pre-compiled Archon CLI binary, verifies SHA256 checksum (fail-closed), and adds to PATH.

.EXAMPLE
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

function Get-WindowsTargetTriple {
    $Arch = $null
    try {
        $Arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    } catch {
        $Arch = $env:PROCESSOR_ARCHITECTURE
    }

    switch -Regex ($Arch) {
        '^(Arm64|ARM64)$' { return "aarch64-pc-windows-msvc" }
        '^(X64|AMD64)$'   { return "x86_64-pc-windows-msvc" }
        default {
            throw "Unsupported Windows architecture: '$Arch'. Supported: x86_64 (X64/AMD64) and ARM64."
        }
    }
}

$Repo = "WantedChip/archon"
$Target = Get-WindowsTargetTriple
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
        throw "Failed to resolve latest release tag from GitHub API: $_"
    }
}

if (-not $Tag -or $Tag -eq "null") {
    throw "Could not determine Archon release tag. Set `$env:ARCHON_VERSION (e.g. 'v1.0.0')."
}

if (-not $Tag.StartsWith("v")) {
    $Tag = "v$Tag"
}

if ($Tag -notmatch '^v?[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.-]+)?$') {
    throw "Invalid release tag format: '$Tag'."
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

    # Verify Checksum (fail-closed)
    Write-Host "Downloading and verifying SHA256SUMS.txt (fail-closed)..." -ForegroundColor Yellow
    $ChecksumFile = Join-Path $TempDir "SHA256SUMS.txt"
    try {
        Invoke-WebRequest -Uri $ChecksumsUrl -OutFile $ChecksumFile -UseBasicParsing
    } catch {
        throw "Failed to download SHA256SUMS.txt from $ChecksumsUrl. Refusing to install unverified binary. Details: $_"
    }

    $ExpectedHash = $null
    foreach ($Line in (Get-Content -Path $ChecksumFile)) {
        $Trimmed = $Line.Trim()
        if (-not $Trimmed) { continue }
        $Parts = $Trimmed -split '\s+'
        if ($Parts.Length -ge 2) {
            $EntryFile = $Parts[1]
            if ($EntryFile -eq $ArchiveName -or $EntryFile -eq "./$ArchiveName") {
                $ExpectedHash = $Parts[0].ToLower()
                break
            }
        }
    }

    if (-not $ExpectedHash) {
        throw "No checksum entry found for '$ArchiveName' in SHA256SUMS.txt. Refusing to install unverified binary."
    }

    if ($ExpectedHash -notmatch '^[0-9a-f]{64}$') {
        throw "Invalid SHA256 hash format for '$ArchiveName': '$ExpectedHash'."
    }

    $ActualHash = Get-Sha256Checksum -FilePath $ZipPath
    if ($ExpectedHash -ne $ActualHash) {
        throw "Checksum verification failed! Expected: $ExpectedHash, Actual: $ActualHash"
    }
    Write-Host "✓ SHA256 checksum verified: $ActualHash" -ForegroundColor Green

    # Extract
    Write-Host "Extracting archive..." -ForegroundColor Yellow
    Expand-Archive -Path $ZipPath -DestinationPath $TempDir -Force

    $Bin = Get-ChildItem -Path $TempDir -Filter "archon.exe" -Recurse | Select-Object -First 1
    if (-not $Bin) {
        throw "Could not locate archon.exe in extracted archive."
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

    # Add to User PATH if missing (exact normalized entry comparison)
    $NormalizedInstallDir = $InstallDir.TrimEnd('\').ToLowerInvariant()
    $UserPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
    $PathEntries = @()
    if ($UserPath) {
        $PathEntries = $UserPath -split ';' | ForEach-Object { $_.Trim().TrimEnd('\').ToLowerInvariant() } | Where-Object { $_ -ne '' }
    }

    if ($PathEntries -notcontains $NormalizedInstallDir) {
        $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
        [System.Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        $env:Path = if ($env:Path) { "$env:Path;$InstallDir" } else { $InstallDir }
        Write-Host "Added $InstallDir to user PATH." -ForegroundColor Yellow
    }

    Write-Host "Run 'archon --version' to get started." -ForegroundColor Green
} finally {
    Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
}
