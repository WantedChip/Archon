# Getting Started with Archon

Archon is a deterministic architectural boundary and cycle linter written in Rust. Using native Tree-Sitter AST parsers in the CLI and LSP, Archon enforces modular layer boundaries, detects circular dependencies, computes blast-radius reachability, and tracks legacy violations via baseline snapshots.

---

## Why Archon?

Modern software projects frequently suffer from architectural erosion:
- **Leaky Abstractions:** Presentation or controller modules directly importing persistence layers or concrete database adapters.
- **Circular Dependency Loops:** Hidden import cycles that complicate refactoring, module boundaries, and testing.
- **Slow Linter Feedback:** Interpreted AST linters can struggle on large polyglot repositories.

Archon addresses these with:
- **Fast Native Execution:** Parallel file scanning with content-hashed incremental caching (XXH3).
- **Polyglot Parsing:** Native Tree-Sitter grammars in `archon-parser` for TypeScript/JavaScript, Python, Go, and Rust.
- **Multiple Interfaces:** A native CLI (`archon`) for local and CI workflows, an embedded stdio LSP server (`archon lsp`), and an interactive browser playground running a client-side TypeScript simulation (with a separate pure-Rust `archon-wasm` crate in the workspace).

---

## Installation

See the full [Installation Guide](/docs/installation) for all platforms, source builds, and checksum verification.

Quick build from source (requires Rust 1.80+ and a C compiler for Tree-Sitter grammars):

```bash
git clone https://github.com/WantedChip/archon.git
cd archon
cargo build --release --locked --bin archon
```

Verify your installation:

```bash
archon --version
```

Expected output:

```text
archon 1.0.0
```

> [!NOTE]
> The repository includes installer scripts at `scripts/install.sh` and `scripts/install.ps1` with fail-closed `SHA256SUMS.txt` verification. Hosted installer URLs (`archon.dev`), Homebrew tap, and npm packages are **planned / unreleased**.

---

## 3-Minute Quickstart

### 1. Initialize Configuration

Scaffold a default `archon.config.json` in your repository root by auto-detecting project structure:

```bash
archon init
```

Pass `--force` (`-f`) to overwrite an existing `archon.config.json`.

### 2. Inspect Your Configuration

```json
{
  "version": "1",
  "root": ".",
  "ignore": [
    "**/node_modules/**",
    "**/target/**",
    "**/dist/**",
    "**/.git/**",
    "**/vendor/**",
    "**/__pycache__/**",
    "**/.venv/**"
  ],
  "layers": [
    { "name": "domain", "patterns": ["**/domain/**"] },
    { "name": "application", "patterns": ["**/application/**"] },
    { "name": "infrastructure", "patterns": ["**/infrastructure/**"] },
    { "name": "presentation", "patterns": ["**/presentation/**"] }
  ],
  "rules": [
    { "name": "domain-isolation", "from": "domain", "deny": ["application", "infrastructure", "presentation"], "severity": "error" },
    { "name": "application-isolation", "from": "application", "deny": ["infrastructure", "presentation"], "severity": "error" },
    { "name": "infrastructure-boundaries", "from": "infrastructure", "deny": ["presentation"], "severity": "warn" }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "max_depth": null,
    "ignore_type_only": false
  },
  "public_api": {
    "enabled": false,
    "severity": "error",
    "enforce_layer_facades": false
  },
  "baseline": {
    "enabled": false,
    "path": "archon.todo.json",
    "fail_on_untracked": true
  },
  "require_ignore_reason": false
}
```

### 3. Run Architectural Check

Execute validation across your repository:

```bash
archon check
```

Archon exits with:
- `0` when no blocking violations or cycles are found
- `1` when boundary, public API, suppression, or cycle violations fail the check
- `2` on configuration, CLI flag, or I/O errors

---

## Core Architectural Concepts

### Architectural Layers
Layers represent logical tiers defined by `name` and glob `patterns` arrays. Every file is matched against layers in configuration order.

### Boundary Rules
Rules define directional dependency constraints from a source layer (`from`):
- **`deny`:** Target layers forbidden from being imported.
- **`allow`:** Whitelist of target layers permitted to be imported.
- **`to` + `mode`:** Single-target rule using `"allow"` or `"deny"`.
- **`allowed_dependencies`:** Optional whitelist declared directly on a layer definition.

### Circular Dependency Cycles
Archon runs Tarjan's Strongly Connected Components (SCC) algorithm to detect cycles. Cycle enforcement is controlled via the `cycles` block (`enabled`, `severity`, `max_depth`, `ignore_type_only`).

### Incremental Caching
Archon stores **XXH3** 64-bit content hashes and cached AST entities/edges in `.archon/cache/archon_cache.bin`. Pass `--no-cache` to `archon check` to bypass the cache, or run `archon cache clean` to remove cached files.
