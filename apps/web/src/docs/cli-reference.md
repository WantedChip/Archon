# CLI Command Reference & Flags

The `archon` CLI provides high-performance architectural analysis, graph visualization, blast radius inspection, and baseline debt recording.

---

## Global Options

The following flags can be passed to any `archon` subcommand:

| Flag | Short | Description |
| :--- | :--- | :--- |
| `--config <PATH>` | `-c` | Path to custom configuration file (default: `./archon.config.json`). |
| `--quiet` | `-q` | Suppress non-error terminal logs. |
| `--verbose` | `-v` | Enable detailed AST extraction and Rayon parallel thread telemetry. |
| `--no-cache` | | Bypass `.archon/cache.bin` and force a full rescan. |
| `--help` | `-h` | Display help and usage details for command or subcommand. |
| `--version` | `-V` | Print Archon binary version. |

---

## Command: `archon check`

Performs static AST evaluation across your repository, verifying all layer boundary rules and cycle constraints.

```bash
archon check [OPTIONS]
```

### Options

| Flag | Description |
| :--- | :--- |
| `--strict` | Fail with non-zero exit code on architectural warnings or unassigned files. |
| `--format <FORMAT>` | Output format: `console` (default), `json`, or `sarif`. |
| `--sarif <PATH>` | Automatically write a SARIF 2.1.0 report to the designated file path. |
| `--staged` | Fast pre-commit mode: evaluates only git staged or changed files and their immediate downstream dependents. |
| `--threads <NUM>` | Number of Rayon worker threads (default: system logical cores). |
| `--bail` | Terminate analysis immediately upon encountering the first violation. |

### Example
```bash
archon check --strict --sarif reports/archon.sarif --threads 8
```

---

## Command: `archon baseline`

Manages legacy technical debt snapshots (`archon.todo.json`), enabling gradual adoption in existing brownfield codebases without blocking CI.

```bash
archon baseline [OPTIONS]
```

### Options

| Flag | Description |
| :--- | :--- |
| `--record` | Capture all existing violations and write them into the baseline snapshot file. |
| `--update` | Prune resolved violations from the baseline, ratcheting down technical debt. |
| `--file <PATH>` | Custom path to the baseline file (default: `archon.todo.json`). |
| `--threshold <NUM>` | Fail if the current count of violations exceeds this threshold. |

### Example
```bash
# Day 1: Snapshot existing violations
archon baseline --record

# Day 15: Prune fixed violations to ratcheting baseline
archon baseline --update
```

---

## Command: `archon impact`

Performs transitive symbol reachability and blast radius analysis to reveal downstream modules affected by changes in a target file.

```bash
archon impact --target <PATH> [OPTIONS]
```

### Options

| Flag | Description |
| :--- | :--- |
| `--target <PATH>` | Source file or directory to compute blast radius for. **(Required)** |
| `--depth <NUM>` | Maximum traversal hops to explore (default: unlimited). |
| `--format <FORMAT>` | Output format: `console` or `json`. |
| `--all` | Output blast radius for every modified module in the current git diff. |

### Example
```bash
archon impact --target src/domain/user.ts --depth 3
```

Output:
```
BLAST RADIUS REPORT: src/domain/user.ts
Downstream Reachability: 14 modules affected across 3 layers

Direct Dependents (Hop 1):
  - src/application/userService.ts [application]
  - src/application/authService.ts [application]

Transitive Dependents (Hop 2):
  - src/presentation/userController.ts [presentation]
  - src/presentation/authController.ts [presentation]
```

---

## Command: `archon graph`

Generates architectural dependency graphs in multiple machine-readable and visual formats.

```bash
archon graph [OPTIONS]
```

### Options

| Flag | Description |
| :--- | :--- |
| `--format <FORMAT>` | Output format: `json` (node-link), `dot` (Graphviz), or `mermaid`. |
| `--output <PATH>` | Output file destination (default: stdout). |
| `--cycles-only` | Filter output to show only nodes and edges participating in circular dependency loops. |

### Example
```bash
archon graph --format mermaid --output docs/architecture.mmd
```

---

## Command: `archon init`

Scaffolds a new `archon.config.json` configuration file with preconfigured layer rules.

```bash
archon init [OPTIONS]
```

### Options

| Flag | Description |
| :--- | :--- |
| `--preset <PRESET>` | Preset template to initialize: `clean`, `hexagonal`, `ddd`, or `fsd` (default: `clean`). |
| `--force` | Overwrite existing `archon.config.json` if already present. |

### Example
```bash
archon init --preset hexagonal
```

---

## Command: `archon lsp`

Spawns the Archon Language Server Protocol (LSP) daemon communicating over stdio.

```bash
archon lsp [OPTIONS]
```

### Options

| Flag | Description |
| :--- | :--- |
| `--stdio` | Listen and respond to LSP JSON-RPC messages via standard input/output (default). |
| `--log-level <LEVEL>` | Daemon log verbosity: `error`, `warn`, `info`, or `debug`. |

---

## Exit Codes Matrix

Archon uses distinct exit codes to simplify CI/CD scripting:

| Exit Code | Meaning | Remediation |
| :---: | :--- | :--- |
| `0` | **Success** | All layer boundaries valid, zero cycles detected. |
| `1` | **Boundary Violation** | An unauthorized import was detected across layer boundaries. |
| `2` | **Cycle Detected** | Circular dependency cycle identified. |
| `3` | **Configuration Error** | `archon.config.json` is missing, malformed, or unparseable. |
| `4` | **Baseline Regression** | A new architectural violation was introduced beyond the baseline snapshot. |

---

## Environment Variables

- `ARCHON_CACHE_DIR`: Directory where incremental AST caches are stored (default: `.archon`).
- `ARCHON_STRICT`: When set to `1` or `true`, enforces `--strict` globally.
- `NO_COLOR`: Disables ANSI color escapes in terminal output.
