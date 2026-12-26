# CLI Command Reference & Flags

Complete command-line reference matching `crates/archon-cli/src/cli.rs`.

Top-level usage:

```bash
archon [COMMAND]
archon --help     # -h
archon --version  # -V
```

---

## Command: `archon check` (alias: `scan`)

Runs architectural rule validation, public API verification, and circular dependency checks.

```bash
archon check [PATH] [OPTIONS]
```

### Arguments & Options

| Flag / Arg | Short | Default | Description |
| :--- | :---: | :--- | :--- |
| `[PATH]` | | `.` | Target path or directory to inspect. |
| `--format <FORMAT>` | `-f` | `text` | Output format: `text`, `json`, `sarif`, or `github-pr` (aliases: `pr`, `github_pr`). |
| `--config <PATH>` | `-c` | auto-discover | Explicit path to Archon configuration file. |
| `--baseline <PATH>` | `-b` | `archon.todo.json` | Path to baseline snapshot file. |
| `--strict` | | `false` | Treat warnings as errors, failing on any warning. |
| `--github-annotations` | | `false` | Emit GitHub workflow command annotations (`::error`, `::warning`). |
| `--staged` | | `false` | Scan only git staged files (conflicts with `--diff`). |
| `--diff <REF>` | | none | Scan files changed since git ref (conflicts with `--staged`). |
| `--no-cache` | | `false` | Bypass the content-hashed incremental cache (`.archon/cache/archon_cache.bin`). |

### Examples
```bash
archon check --strict --format text
archon check --format sarif > results.sarif
archon check --format github-pr > archon-comment.md
archon check --diff origin/main --github-annotations
```

---

## Command: `archon baseline`

Manages architectural violation baseline snapshots (`archon.todo.json`).

### `archon baseline record`

Snapshots existing violations into a baseline file.

```bash
archon baseline record [PATH] [OPTIONS]
```

| Flag / Arg | Short | Default | Description |
| :--- | :---: | :--- | :--- |
| `[PATH]` | | `.` | Root directory to inspect. |
| `--output <PATH>` | `-o` | `archon.todo.json` | Output path for the baseline snapshot file. |
| `--config <PATH>` | `-c` | auto-discover | Explicit path to Archon configuration file. |

### `archon baseline prune`

Prunes resolved or stale violations from an existing baseline snapshot.

```bash
archon baseline prune [PATH] [OPTIONS]
```

| Flag / Arg | Short | Default | Description |
| :--- | :---: | :--- | :--- |
| `[PATH]` | | `.` | Root directory to inspect. |
| `--path <PATH>` | | `archon.todo.json` | Path to baseline snapshot file to prune (alias: `--baseline-path`). |
| `--config <PATH>` | `-c` | auto-discover | Explicit path to Archon configuration file. |

### Examples
```bash
archon baseline record --output archon.todo.json
archon baseline prune --path archon.todo.json
```

---

## Command: `archon impact`

Computes downstream blast-radius reachability for mutating a symbol or file.

```bash
archon impact <SYMBOL> [PATH] [OPTIONS]
```

### Arguments & Options

| Flag / Arg | Short | Default | Description |
| :--- | :---: | :--- | :--- |
| `<SYMBOL>` | | *(required)* | Target symbol name, fully qualified identifier, or file path. |
| `[PATH]` | | `.` | Target root directory to inspect. |
| `--depth <NUM>` | `-d` | unlimited | Maximum directed traversal hop depth cutoff. |
| `--format <FORMAT>` | `-f` | `text` | Output format: `text` or `json`. |
| `--config <PATH>` | `-c` | auto-discover | Explicit path to Archon configuration file. |

### Example
```bash
archon impact UserRepository . --depth 3 --format text
```

---

## Command: `archon graph`

Generates an architecture diagram or exports the dependency graph.

```bash
archon graph [PATH] [OPTIONS]
```

### Arguments & Options

| Flag / Arg | Short | Default | Description |
| :--- | :---: | :--- | :--- |
| `[PATH]` | | `.` | Root directory of the repository to inspect. |
| `--format <FORMAT>` | `-f` | `mermaid` | Export format: `mermaid`, `dot`, or `json`. |
| `--output <PATH>` | `-o` | stdout | Output file path. |
| `--layer <LAYER>` | `-l` | none | Filter nodes by architectural layer name. |
| `--depth <NUM>` | `-d` | unlimited | Traversal neighborhood depth around `--focus` node. |
| `--focus <NODE>` | | none | Focus node identifier or file path for neighborhood extraction. |
| `--mode <MODE>` | `-m` | `entity` | Granularity aggregation mode: `entity`, `file`, or `layer`. |
| `--config <PATH>` | `-c` | auto-discover | Explicit path to Archon configuration file. |

### Examples
```bash
archon graph --format mermaid --mode layer --output docs/architecture.mmd
archon graph --format dot --focus src/domain/user.ts --depth 2
```

---

## Command: `archon init`

Scaffolds a default `archon.config.json` by auto-detecting project structure.

```bash
archon init [PATH] [OPTIONS]
```

| Flag / Arg | Short | Default | Description |
| :--- | :---: | :--- | :--- |
| `[PATH]` | | `.` | Target project directory to initialize. |
| `--force` | `-f` | `false` | Force overwrite if `archon.config.json` already exists. |

---

## Command: `archon cache clean`

Clears binary cache files in `.archon/cache` (including `archon_cache.bin`).

```bash
archon cache clean [PATH]
```

| Flag / Arg | Default | Description |
| :--- | :--- | :--- |
| `[PATH]` | `.` | Root directory containing `.archon/cache`. |

---

## Command: `archon lsp`

Spawns the Language Server Protocol daemon communicating over stdio. Takes no flags.

```bash
archon lsp
```

---

## Exit Codes Matrix

| Exit Code | Constant | Meaning |
| :---: | :--- | :--- |
| `0` | `EXIT_SUCCESS` | Clean execution with zero blocking violations. |
| `1` | `EXIT_VIOLATIONS` | Architectural boundary, public API, suppression, or circular dependency violations detected. |
| `2` | `EXIT_ERROR` | Configuration error, invalid CLI flags, or file I/O error. |

---

## Environment Variables

- `NO_COLOR`: Disables ANSI color escapes in terminal output.
