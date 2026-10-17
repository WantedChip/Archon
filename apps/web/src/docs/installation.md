# Installation Guide

Archon distributes pre-compiled, statically linked, stripped release binaries across all tier-1 operating systems and architectures. Choose your preferred installation method below.

---

## 1. Quick Install (One-Line Script)

The fastest way to install the Archon CLI is via our automated installer scripts, which detect your CPU architecture, operating system, and C runtime, verify SHA256 checksums, and place the binary into your PATH.

### macOS & Linux (Shell)
```bash
curl -fsSL https://archon.dev/install.sh | sh
```
*Or using the GitHub raw script directly:*
```bash
curl -fsSL https://raw.githubusercontent.com/WantedChip/archon/main/scripts/install.sh | bash
```

### Windows (PowerShell)
Open PowerShell (Run as Administrator or standard user) and execute:
```powershell
irm https://archon.dev/install.ps1 | iex
```
*Or using the GitHub raw script directly:*
```powershell
irm https://raw.githubusercontent.com/WantedChip/archon/main/scripts/install.ps1 | iex
```

---

## 2. Package Managers

### Homebrew (macOS & Linux)
Install Archon via our official Homebrew tap:
```bash
brew tap wantedchip/tap
brew install archon
```

To upgrade to the latest version:
```bash
brew update && brew upgrade archon
```

### Cargo (Rust Toolchain)
If you have the Rust toolchain installed, compile and install Archon from crates.io with locked dependencies:
```bash
cargo install archon-cli --locked
```

To update an existing installation:
```bash
cargo install archon-cli --locked --force
```

### NPM (Node.js Ecosystem)
For JavaScript and TypeScript monorepo workflows, Archon provides a cross-platform npm distribution:
```bash
npm install -g @wantedchip/archon
```
*Or execute on-demand without permanent installation via npx:*
```bash
npx @wantedchip/archon check
```

---

## 3. Direct Binary Download & SHA256 Verification

For air-gapped systems, isolated CI containers, or custom deployment pipelines, download pre-compiled release archives directly from [GitHub Releases](https://github.com/WantedChip/archon/releases).

### Supported Tier-1 Targets

| Target Triple | OS / Architecture | ABI / Runtime | Format |
| :--- | :--- | :--- | :--- |
| `x86_64-unknown-linux-gnu` | Linux x86_64 | GNU C Library (glibc 2.17+) | `.tar.gz` |
| `x86_64-unknown-linux-musl` | Linux x86_64 | Fully Static musl (Alpine compatible) | `.tar.gz` |
| `aarch64-unknown-linux-gnu` | Linux ARM64 (Graviton, Raspberry Pi 4+) | GNU C Library | `.tar.gz` |
| `aarch64-unknown-linux-musl` | Linux ARM64 | Fully Static musl | `.tar.gz` |
| `x86_64-apple-darwin` | macOS 64-bit | Intel x86_64 | `.tar.gz` |
| `aarch64-apple-darwin` | macOS 64-bit | Apple Silicon (M1/M2/M3/M4) | `.tar.gz` |
| `x86_64-pc-windows-msvc` | Windows 64-bit | Microsoft Visual C++ Runtime | `.zip` |

### Manual Verification Instructions

Always verify the SHA256 checksum of downloaded release archives against the authoritative `SHA256SUMS.txt` published with every release.

#### Linux
```bash
# 1. Download release archive and checksum file
curl -LO https://github.com/WantedChip/archon/releases/download/v1.0.0/archon-v1.0.0-x86_64-unknown-linux-gnu.tar.gz
curl -LO https://github.com/WantedChip/archon/releases/download/v1.0.0/SHA256SUMS.txt

# 2. Verify SHA256 checksum
sha256sum --check --ignore-missing SHA256SUMS.txt
# Expected output: archon-v1.0.0-x86_64-unknown-linux-gnu.tar.gz: OK

# 3. Extract and move to PATH
tar -xzf archon-v1.0.0-x86_64-unknown-linux-gnu.tar.gz
sudo mv archon-v1.0.0-x86_64-unknown-linux-gnu/archon /usr/local/bin/
```

#### macOS
```bash
# 1. Download release archive and checksum file
curl -LO https://github.com/WantedChip/archon/releases/download/v1.0.0/archon-v1.0.0-aarch64-apple-darwin.tar.gz
curl -LO https://github.com/WantedChip/archon/releases/download/v1.0.0/SHA256SUMS.txt

# 2. Verify SHA256 checksum
shasum -a 256 -c SHA256SUMS.txt 2>&1 | grep "OK"
# Expected output: archon-v1.0.0-aarch64-apple-darwin.tar.gz: OK

# 3. Extract and move to PATH
tar -xzf archon-v1.0.0-aarch64-apple-darwin.tar.gz
sudo mv archon-v1.0.0-aarch64-apple-darwin/archon /usr/local/bin/
```

#### Windows (PowerShell)
```powershell
# 1. Download release archive
Invoke-WebRequest -Uri "https://github.com/WantedChip/archon/releases/download/v1.0.0/archon-v1.0.0-x86_64-pc-windows-msvc.zip" -OutFile "archon.zip"

# 2. Verify SHA256 checksum against SHA256SUMS.txt
$ExpectedHash = (Get-Content SHA256SUMS.txt | Where-Object { $_ -match "archon-v1.0.0-x86_64-pc-windows-msvc.zip" }).Split()[0]
$ActualHash = (Get-FileHash archon.zip -Algorithm SHA256).Hash.ToLower()

if ($ExpectedHash -eq $ActualHash) {
    Write-Host "✓ SHA256 verified: $ActualHash" -ForegroundColor Green
} else {
    Write-Error "Checksum mismatch!"
}

# 3. Extract to directory
Expand-Archive -Path "archon.zip" -DestinationPath "$HOME\.archon\bin" -Force
```

---

## 4. Building from Source

To compile the latest release or development build from source:

### Prerequisites
- Rust 1.80+ (`rustup default stable`)
- C compiler (for Tree-Sitter C parsers: `gcc`, `clang`, or MSVC Build Tools)

### Build Commands
```bash
git clone https://github.com/WantedChip/archon.git
cd archon
cargo build --release --locked --bin archon
```

The resulting binary will be located at:
- Unix: `target/release/archon`
- Windows: `target/release/archon.exe`

---

## 5. Post-Installation Verification

Test that Archon is properly installed and reachable on your system:

```bash
archon --version
```
Expected output:
```
archon 0.1.0
```

Run the built-in diagnostic and help command:
```bash
archon --help
```

---

## 6. Shell Auto-Completions

Generate command-line autocompletions for your active shell:

### Bash
```bash
archon completion bash > ~/.local/share/bash-completion/completions/archon
```

### Zsh
```bash
archon completion zsh > ~/.zsh/completion/_archon
```

### Fish
```bash
archon completion fish > ~/.config/fish/completions/archon.fish
```

### PowerShell
```powershell
archon completion powershell | Out-String | Invoke-Expression
```
