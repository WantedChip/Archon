<#
.SYNOPSIS
    Archon Release Packaging Helper (Windows / PowerShell)
    Packages archon binaries into release archives and generates SHA256 checksums.

.DESCRIPTION
    Creates standardized distribution packages (.zip for Windows, or .tar.gz for Unix targets)
    containing archon/archon.exe, LICENSE, and README.md, along with SHA256 checksum files.

.PARAMETER Target
    The Rust target triple (default: x86_64-pc-windows-msvc).

.PARAMETER Version
    The release version tag (e.g. v1.0.0 or 1.0.0). Defaults to Cargo.toml version.

.PARAMETER BinaryPath
    Explicit path to the compiled archon executable.

.PARAMETER OutDir
    Destination directory for packaged release artifacts (default: dist).

.PARAMETER SkipBuild
    Skip cargo build if binary is missing.

.EXAMPLE
    .\scripts\release-package.ps1 -Target x86_64-pc-windows-msvc -Version 1.0.0
#>

[CmdletBinding()]
param (
    [string]$Target = "x86_64-pc-windows-msvc",
    [string]$Version = "",
    [string]$BinaryPath = "",
    [string]$OutDir = "",
    [switch]$SkipBuild
)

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

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = (Resolve-Path "$ScriptDir\..").Path

Set-Location $RepoRoot

# Detect Version from Cargo.toml if not specified
if (-not $Version) {
    if (Test-Path "Cargo.toml") {
        $CargoContent = Get-Content "Cargo.toml" -Raw
        if ($CargoContent -match 'version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            $Version = "0.1.0"
        }
    } else {
        $Version = "0.1.0"
    }
}

# Ensure Version has 'v' prefix
if (-not $Version.StartsWith("v")) {
    $VersionTag = "v$Version"
} else {
    $VersionTag = $Version
}

# Resolve Output Directory
if (-not $OutDir) {
    $OutDir = Join-Path $RepoRoot "dist"
} elseif (-not [System.IO.Path]::IsPathRooted($OutDir)) {
    $OutDir = Join-Path $RepoRoot $OutDir
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " Archon Release Packaging Helper (Windows)" -ForegroundColor Cyan
Write-Host " Target:     $Target" -ForegroundColor Cyan
Write-Host " Version:    $VersionTag" -ForegroundColor Cyan
Write-Host " Output Dir: $OutDir" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# Determine Binary Filename
$BinName = "archon.exe"
if (-not $Target.Contains("windows")) {
    $BinName = "archon"
}

# Locate or Build Binary
if (-not $BinaryPath) {
    $Candidate1 = Join-Path $RepoRoot "target\$Target\release\$BinName"
    $Candidate2 = Join-Path $RepoRoot "target\release\$BinName"

    if (Test-Path $Candidate1) {
        $BinaryPath = $Candidate1
    } elseif (Test-Path $Candidate2) {
        $BinaryPath = $Candidate2
    } elseif (-not $SkipBuild) {
        Write-Host "Binary not found. Building archon for target $Target..." -ForegroundColor Yellow
        cargo build --release --locked --bin archon
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Cargo build failed with exit code $LASTEXITCODE"
            exit $LASTEXITCODE
        }
        $BinaryPath = Join-Path $RepoRoot "target\release\$BinName"
    } else {
        Write-Error "Binary not found and -SkipBuild was specified."
        exit 1
    }
}

if (-not (Test-Path $BinaryPath)) {
    Write-Error "Binary file '$BinaryPath' does not exist!"
    exit 1
}

# Verify LICENSE and README.md
if (-not (Test-Path "LICENSE")) {
    Write-Error "LICENSE file missing in repository root!"
    exit 1
}

if (-not (Test-Path "README.md")) {
    Write-Error "README.md file missing in repository root!"
    exit 1
}

# Ensure Output Directory exists
if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
}

$StageName = "archon-$VersionTag-$Target"
$StageDir = Join-Path $OutDir $StageName

if (Test-Path $StageDir) {
    Remove-Item -Path $StageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

Write-Host "Staging release payload into $StageDir..." -ForegroundColor Yellow
Copy-Item -Path $BinaryPath -Destination (Join-Path $StageDir $BinName) -Force
Copy-Item -Path "LICENSE" -Destination (Join-Path $StageDir "LICENSE") -Force
Copy-Item -Path "README.md" -Destination (Join-Path $StageDir "README.md") -Force

# Package Archive
Set-Location $OutDir
$ArchiveName = "$StageName.zip"
$ArchivePath = Join-Path $OutDir $ArchiveName

Write-Host "Creating ZIP archive: $ArchiveName..." -ForegroundColor Yellow
if (Test-Path $ArchivePath) {
    Remove-Item -Path $ArchivePath -Force
}

Compress-Archive -Path $StageName -DestinationPath $ArchivePath -Force

# Clean up Staging Directory
Remove-Item -Path $StageDir -Recurse -Force

# Compute SHA256 Checksum
Write-Host "Computing SHA256 checksum..." -ForegroundColor Yellow
$Hash = Get-Sha256Checksum -FilePath $ArchivePath
$ChecksumLine = "$Hash  $ArchiveName"


# Write individual .sha256 file
Set-Content -Path (Join-Path $OutDir "$ArchiveName.sha256") -Value $ChecksumLine -Encoding ascii

# Update unified SHA256SUMS.txt
$UnifiedPath = Join-Path $OutDir "SHA256SUMS.txt"
$AllLines = @()
if (Test-Path $UnifiedPath) {
    $AllLines = Get-Content $UnifiedPath | Where-Object { $_ -notmatch [regex]::Escape($ArchiveName) }
}
$AllLines += $ChecksumLine
$AllLines = $AllLines | Sort-Object -Unique
Set-Content -Path $UnifiedPath -Value $AllLines -Encoding ascii

$FileSize = (Get-Item $ArchivePath).Length
$FileSizeFormatted = "$([math]::Round($FileSize / 1MB, 2)) MB"

Write-Host "==========================================================" -ForegroundColor Green
Write-Host " Release Package Created Successfully!" -ForegroundColor Green
Write-Host " Archive:  $ArchivePath ($FileSizeFormatted)" -ForegroundColor Green
Write-Host " SHA256:   $Hash" -ForegroundColor Green
Write-Host " Checksum: $(Join-Path $OutDir "$ArchiveName.sha256")" -ForegroundColor Green
Write-Host " Unified:  $UnifiedPath" -ForegroundColor Green
Write-Host "==========================================================" -ForegroundColor Green
