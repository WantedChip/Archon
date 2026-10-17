# Getting Started with Archon

Archon is an ultra-fast, deterministic architectural boundary and cycle sentinel for polyglot software engineering teams. Built in Rust with Tree-Sitter intermediate representation (IR) parsers, Archon enforces modular boundaries, prevents dependency cycles, and tracks technical debt without slowing down CI pipelines or developer feedback loops.

---

## Why Archon?

Modern software projects frequently suffer from architectural erosion:
- **Leaky Abstractions:** Presentation or Controller components directly querying persistence layers or raw database connection pools.
- **Circular Dependency Webs:** Hidden import loops that prevent modular compilation, inflate bundle sizes, and break tree-shaking.
- **Slow Linter Feedback:** Traditional AST linters written in interpreted languages can take tens of seconds on repositories exceeding 100k lines of code.

Archon solves these challenges with:
- **Sub-Millisecond Execution:** Parallelized via Rayon and memory-mapped file I/O with incremental content-hashed caching.
- **Polyglot Parsing:** Native Tree-Sitter support for TypeScript, JavaScript, Python, Go, and Rust.
- **Dual-Mode Enforcement:** A native CLI for CI/CD pre-commit gates paired with an in-browser WebAssembly engine and real-time LSP daemon.

---

## Installation

Choose your preferred installation method:

### 1. One-Line Install Script
- **macOS & Linux (Shell):**
  ```bash
  curl -fsSL https://archon.dev/install.sh | sh
  ```
- **Windows (PowerShell):**
  ```powershell
  irm https://archon.dev/install.ps1 | iex
  ```

### 2. Package Managers
- **Homebrew (macOS & Linux):**
  ```bash
  brew tap wantedchip/tap
  brew install archon
  ```
- **Cargo (Rust Toolchain):**
  ```bash
  cargo install archon-cli --locked
  ```
- **NPM (Node.js Ecosystem):**
  ```bash
  npm install -g @wantedchip/archon
  ```

### 3. Direct Pre-Compiled Binary Download & SHA256 Verification
Download standalone pre-compiled release archives directly from [GitHub Releases](https://github.com/WantedChip/archon/releases) for:
- Linux: `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl` (`.tar.gz`)
- macOS: `x86_64-apple-darwin` (Intel), `aarch64-apple-darwin` (Apple Silicon) (`.tar.gz`)
- Windows: `x86_64-pc-windows-msvc` (`.zip`)

Verify SHA256 integrity using the published `SHA256SUMS.txt`:
```bash
# Linux
sha256sum --check --ignore-missing SHA256SUMS.txt

# macOS
shasum -a 256 -c SHA256SUMS.txt

# Windows PowerShell
Get-FileHash archon-*.zip -Algorithm SHA256
```

Verify your installation:
```bash
archon --version
```


---

## 3-Minute Quickstart

### 1. Initialize Configuration
Scaffold an architectural rule specification in your repository root:

```bash
archon init --preset clean
```

This creates an `archon.config.json` file defining your project's layer hierarchy and boundary rules.

### 2. Inspect Your Configuration
```json
{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": "1.0",
  "layers": [
    { "name": "domain", "match": "src/domain/**" },
    { "name": "application", "match": "src/application/**" },
    { "name": "infrastructure", "match": "src/infrastructure/**" },
    { "name": "presentation", "match": "src/presentation/**" }
  ],
  "rules": [
    { "from": "domain", "deny": ["application", "infrastructure", "presentation"] },
    { "from": "application", "deny": ["infrastructure", "presentation"] },
    { "from": "infrastructure", "deny": ["presentation"] }
  ]
}
```

### 3. Run Architectural Audit
Execute a verification sweep across your codebase:

```bash
archon check
```

Output:
```
ARCHON SENTINEL [v0.8.4]
Scanning 1,420 source files across 4 architectural layers...

✓ AST intermediate representation built in 3.8ms
✓ 0 architectural layer violations detected
✓ 0 circular dependency cycles found
✓ Incremental cache updated (.archon/cache.bin)

Status: PASSED [Duration: 4.12ms]
```

---

## Core Architectural Concepts

### Architectural Layers
Layers represent logical tiers within your codebase defined by glob expressions. Every file in your repository is mapped to at most one layer according to declaration order.

> [!NOTE]
> If a file does not match any declared layer glob, it is considered unconstrained unless strict mode is enabled.

### Boundary Rules
Rules define directional dependency constraints between layers:
- **`deny`:** Explicitly forbids imports from the source layer into target layers.
- **`allow`:** Restricts imports strictly to the listed whitelist; any unlisted layer import triggers a violation.

### Circular Dependency Cycles
Archon executes Tarjan's Strongly Connected Components (SCC) algorithm to identify cycles at the file and symbol levels. Circular dependencies are rejected by default with exit code `2`.

### Incremental Caching
Archon stores BLAKE3 content hashes for all source files in `.archon/cache.bin`. Unchanged files skip AST reparsing, allowing subsequent runs on large repositories to finish in microseconds.
