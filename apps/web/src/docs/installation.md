# Installation Guide

Install Archon from source, via the repository's installer scripts (once release archives are published), or from GitHub Release archives with fail-closed SHA256 verification.

---

## 1. Build from Source (Available Now)

### Prerequisites
- Rust 1.80+ (`rustup default stable`)
- C compiler (for Tree-Sitter C grammars: `gcc`, `clang`, or MSVC Build Tools)

### Cargo Build
```bash
git clone https://github.com/WantedChip/archon.git
cd archon
cargo build --release --locked --bin archon
```

The resulting binary is placed at:
- Unix: `target/release/archon`
- Windows: `target/release/archon.exe`

You can also install directly from a local checkout:

```bash
cargo install --path crates/archon-cli --locked
```

---

## 2. Installer Scripts & Package Managers

The repository includes platform installer scripts with **fail-closed `SHA256SUMS.txt` verification** (installation aborts if `SHA256SUMS.txt` cannot be downloaded, has no matching entry, or fails checksum comparison):

- **macOS & Linux (`scripts/install.sh`):**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/WantedChip/archon/main/scripts/install.sh | bash
  ```
- **Windows PowerShell (`scripts/install.ps1`):**
  ```powershell
  irm https://raw.githubusercontent.com/WantedChip/archon/main/scripts/install.ps1 | iex
  ```

> [!NOTE]
> The following distribution channels are **planned / unreleased** and not yet published:
> - Hosted domain installer URLs (`https://archon.dev/install.sh`, `https://archon.dev/install.ps1`)
> - Crates.io publication (`cargo install archon-cli --locked`)
> - Homebrew tap (`brew tap wantedchip/tap && brew install archon`)
> - npm package (`npm install -g @wantedchip/archon`)

---

## 3. Release Archive Target Matrix & SHA256 Verification

The release workflow (`.github/workflows/release.yml`) defines a 7-target build matrix:

| Target Triple | OS / Architecture | ABI / Runtime | Format |
| :--- | :--- | :--- | :--- |
| `x86_64-unknown-linux-gnu` | Linux x86_64 | GNU C Library (glibc) | `.tar.gz` |
| `x86_64-unknown-linux-musl` | Linux x86_64 | Static musl | `.tar.gz` |
| `aarch64-unknown-linux-gnu` | Linux ARM64 | GNU C Library | `.tar.gz` |
| `aarch64-unknown-linux-musl` | Linux ARM64 | Static musl | `.tar.gz` |
| `x86_64-apple-darwin` | macOS Intel | x86_64 | `.tar.gz` |
| `aarch64-apple-darwin` | macOS Apple Silicon | arm64 | `.tar.gz` |
| `x86_64-pc-windows-msvc` | Windows x86_64 | MSVC | `.zip` |

### Manual SHA256 Verification

Always verify downloaded release archives against `SHA256SUMS.txt` published alongside the release:

#### Linux
```bash
sha256sum --check --ignore-missing SHA256SUMS.txt
```

#### macOS
```bash
shasum -a 256 -c SHA256SUMS.txt
```

#### Windows (PowerShell)
```powershell
$Archive = "archon-v1.0.0-x86_64-pc-windows-msvc.zip"
$ExpectedLine = Get-Content SHA256SUMS.txt | Where-Object { $_ -match ([regex]::Escape($Archive) + '$') } | Select-Object -First 1
if (-not $ExpectedLine) { throw "Archive entry missing from SHA256SUMS.txt" }
$ExpectedHash = ($ExpectedLine -split "\s+")[0].ToLower()
$ActualHash = (Get-FileHash $Archive -Algorithm SHA256).Hash.ToLower()
if ($ExpectedHash -ne $ActualHash) { throw "Checksum mismatch!" }
Write-Host "SHA256 verified: $ActualHash"
```

---

## 4. Post-Installation Verification

```bash
archon --version
```

Expected output:

```text
archon 1.0.0
```

View available commands and flags:

```bash
archon --help
```
