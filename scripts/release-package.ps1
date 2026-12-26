<#
.SYNOPSIS
    Archon Release Packaging Helper (Windows / PowerShell)
    Packages archon binaries into release archives and generates SHA256 checksums.

.DESCRIPTION
    Creates standardized distribution packages (.zip for Windows, .tar.gz for Unix targets)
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

# Detect Host Target
$HostTarget = ""
if (Get-Command rustc -ErrorAction SilentlyContinue) {
    $HostLine = (& rustc -vV) | Where-Object { $_ -like "host: *" } | Select-Object -First 1
    if ($HostLine) {
        $HostTarget = $HostLine.Substring(6).Trim()
    }
}

# Detect Version from Cargo.toml if not specified
if (-not $Version) {
    if (Test-Path "Cargo.toml") {
        $CargoContent = Get-Content "Cargo.toml" -Raw
        if ($CargoContent -match '\[workspace\.package\][\s\S]*?version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            $Version = "1.0.0"
        }
    } else {
        $Version = "1.0.0"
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
Write-Host " Host:       $HostTarget" -ForegroundColor Cyan
Write-Host " Version:    $VersionTag" -ForegroundColor Cyan
Write-Host " Output Dir: $OutDir" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# Determine Binary Filename
$IsWindowsTarget = $Target.Contains("windows")
$BinName = if ($IsWindowsTarget) { "archon.exe" } else { "archon" }

# Locate or Build Binary
if (-not $BinaryPath) {
    $Candidate1 = Join-Path $RepoRoot "target\$Target\release\$BinName"
    $Candidate2 = Join-Path $RepoRoot "target\release\$BinName"

    if (Test-Path $Candidate1) {
        $BinaryPath = $Candidate1
    } elseif ($HostTarget -and ($Target -eq $HostTarget) -and (Test-Path $Candidate2)) {
        $BinaryPath = $Candidate2
    } elseif (-not $SkipBuild) {
        Write-Host "Binary not found. Building archon for target $Target..." -ForegroundColor Yellow
        cargo build --release --locked --bin archon --target $Target
        if ($LASTEXITCODE -ne 0) {
            throw "Cargo build failed for target '$Target' with exit code $LASTEXITCODE"
        }
        $BinaryPath = Join-Path $RepoRoot "target\$Target\release\$BinName"
    } else {
        throw "Binary not found for target '$Target' and -SkipBuild was specified."
    }
}

if (-not (Test-Path $BinaryPath)) {
    throw "Binary file '$BinaryPath' does not exist!"
}

# Verify LICENSE and README.md
if (-not (Test-Path "LICENSE")) {
    throw "LICENSE file missing in repository root!"
}

if (-not (Test-Path "README.md")) {
    throw "README.md file missing in repository root!"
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
if ($IsWindowsTarget) {
    $ArchiveName = "$StageName.zip"
    $ArchivePath = Join-Path $OutDir $ArchiveName

    Write-Host "Creating ZIP archive: $ArchiveName..." -ForegroundColor Yellow
    if (Test-Path $ArchivePath) {
        Remove-Item -Path $ArchivePath -Force
    }

    Compress-Archive -Path $StageName -DestinationPath $ArchivePath -Force
} else {
    if (-not (Get-Command tar -ErrorAction SilentlyContinue)) {
        throw "'tar' utility is required to package Unix target '$Target' as .tar.gz."
    }

    $ArchiveName = "$StageName.tar.gz"
    $ArchivePath = Join-Path $OutDir $ArchiveName

    Write-Host "Creating tar.gz archive: $ArchiveName..." -ForegroundColor Yellow
    if (Test-Path $ArchivePath) {
        Remove-Item -Path $ArchivePath -Force
    }

    & tar -czf $ArchiveName $StageName
    if ($LASTEXITCODE -ne 0) {
        throw "tar failed with exit code $LASTEXITCODE"
    }
}

# Clean up Staging Directory
Remove-Item -Path $StageDir -Recurse -Force

# Compute SHA256 Checksum
Write-Host "Computing SHA256 checksum..." -ForegroundColor Yellow
$Hash = Get-Sha256Checksum -FilePath $ArchivePath
$ChecksumLine = "$Hash  $ArchiveName"

# Write individual .sha256 file
Set-Content -Path (Join-Path $OutDir "$ArchiveName.sha256") -Value $ChecksumLine -Encoding ascii

# Update unified SHA256SUMS.txt using exact filename matching
$UnifiedPath = Join-Path $OutDir "SHA256SUMS.txt"
$AllLines = @()
if (Test-Path $UnifiedPath) {
    $AllLines = Get-Content $UnifiedPath | Where-Object {
        $Trimmed = $_.Trim()
        if (-not $Trimmed) { return $false }
        $Parts = $Trimmed -split '\s+'
        if ($Parts.Length -lt 2) { return $false }
        return ($Parts[1] -ne $ArchiveName -and $Parts[1] -ne "./$ArchiveName")
    }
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
