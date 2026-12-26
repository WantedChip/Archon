# CI/CD Automation & Baseline Migration

Enforce architectural boundaries in pull request pipelines and adopt Archon incrementally in existing repositories using `archon.todo.json` baseline snapshots.

---

## GitHub Actions Workflow

Example `.github/workflows/archon.yml` invoking the CLI flags directly:

```yaml
name: Archon Architecture Guard

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

permissions:
  contents: read
  pull-requests: write
  security-events: write

jobs:
  archon-check:
    name: Architectural Verification
    runs-on: ubuntu-latest
    steps:
      - name: Checkout Source Code
        uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - name: Build Archon CLI
        run: cargo build --release --locked --bin archon

      - name: Generate SARIF Report
        run: ./target/release/archon check --strict --format sarif > results.sarif

      - name: Upload SARIF to GitHub Code Scanning
        uses: github/codeql-action/upload-sarif@v3
        if: always()
        with:
          sarif_file: results.sarif
          category: archon-sentinel
```

> [!NOTE]
> When redirecting `--format sarif`, `--format json`, or `--format github-pr` output into a file, invoke `--github-annotations` in a separate step (without stdout redirection) so workflow annotations reach GitHub Actions cleanly and do not mix into structured files.

---

## SARIF 2.1.0 & PR Comments

- **SARIF 2.1.0 (`--format sarif`):** Generates OASIS SARIF v2.1.0 JSON for GitHub Code Scanning.
- **GitHub PR Comment (`--format github-pr`):** Generates a structured Markdown summary (aliases: `pr`, `github_pr`).
- **Scoped Scans (`--staged` / `--diff <REF>`):** Limits reported checks to git staged files or files changed since a git ref.

```bash
# Check only staged files
archon check --staged --strict

# Check files changed since origin/main
archon check --diff origin/main --format github-pr
```

---

## Brownfield Adoption Playbook (Baseline Snapshots)

### Phase 1: Record Existing Violations

```bash
archon baseline record --output archon.todo.json
```

This creates a structured snapshot matching `BaselineStore` (`{ version, metadata, violations }`):

```json
{
  "version": 1,
  "metadata": {
    "timestamp": "2026-12-26T08:00:00Z",
    "total_violations": 1,
    "tool_version": "1.0.0"
  },
  "violations": [
    {
      "rule": "domain-isolation",
      "source_file": "src/domain/legacyModel.ts",
      "target_file": "src/infrastructure/legacyDb.ts",
      "line": 12,
      "column": 1,
      "fingerprint": "0123456789abcdef",
      "message": "Domain layer must not depend on infrastructure"
    }
  ]
}
```

Each violation uses a line-shift tolerant 64-bit FNV-1a hex `fingerprint` computed from rule, source file, target file, and symbol. Commit `archon.todo.json` alongside `archon.config.json`.

### Phase 2: Enforce in CI

Enable baseline tracking in `archon.config.json`:

```json
{
  "baseline": {
    "enabled": true,
    "path": "archon.todo.json",
    "fail_on_untracked": true
  }
}
```

Or pass `--baseline archon.todo.json` to `archon check`. Pre-existing baselined violations pass while newly introduced untracked violations exit with code `1`.

### Phase 3: Prune Resolved Violations

As teams clean up legacy violations, ratchet the baseline down:

```bash
archon baseline prune --path archon.todo.json
```

Resolved entries are removed from `archon.todo.json`.
