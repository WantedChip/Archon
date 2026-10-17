# CI/CD Automation & Baseline Migration

Enforce architectural boundaries continuously in automated pull request pipelines and adopt Archon incrementally in large brownfield codebases without stalling feature delivery.

---

## GitHub Actions Workflow

Create `.github/workflows/archon.yml` in your repository:

```yaml
name: Archon Architecture Guard

on:
  push:
    branches: [main, master]
  pull_request:
    branches: [main, master]

permissions:
  contents: read
  pull-requests: write
  security-events: write

jobs:
  archon-sentinel:
    name: Architectural Verification
    runs-on: ubuntu-latest
    steps:
      - name: Checkout Source Code
        uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - name: Install Archon Sentinel
        uses: WantedChip/archon-action@v1
        with:
          version: '0.8.4'

      - name: Run Architecture Audit & Generate SARIF
        run: |
          archon check \
            --strict \
            --sarif results.sarif \
            --format console

      - name: Upload SARIF to GitHub Code Scanning
        uses: github/codeql-action/upload-sarif@v3
        if: always()
        with:
          sarif_file: results.sarif
          category: archon-sentinel
```

---

## SARIF 2.1.0 Integration

Archon natively generates OASIS SARIF (Static Analysis Results Interchange Format) version 2.1.0 reports. When uploaded to GitHub:

1. **Security & Code Scanning Tab:** Architectural boundary violations and cycles appear alongside security findings.
2. **In-Line Pull Request Annotations:** Violations are highlighted directly in the PR "Files changed" diff on the exact offending line.
3. **Audit History:** Suppressed rules (using inline ignore pragmas) are preserved as audits, providing accountability during architectural reviews.

---

## Fast PR Checks with Staged Scanning

For large enterprise monorepos with hundreds of thousands of lines of code, running full audits on small PRs can be optimized further with git diff scope:

```bash
# Verify only files modified in this pull request branch
archon check --staged --strict
```

Archon inspects the git working tree or diff index, parses only the modified source files, and verifies that none of their imports or immediate downstream dependents violate layer rules.

---

## Brownfield Adoption Playbook (Zero-Tolerance Migration)

Adopting an architectural linter in an existing codebase with hundreds of existing boundary violations can be daunting. Archon solves this via the **Baseline Debt Snapshot** system:

### Phase 1: Snapshot Existing Violations (Day 1)
Run `baseline --record` to capture all current boundary violations without breaking existing code:

```bash
archon baseline --record
```

This generates `archon.todo.json` in your repository root:
```json
[
  {
    "rule": "domain-denies-infrastructure",
    "source_file": "src/domain/legacyModel.ts",
    "target_file": "src/infrastructure/legacyDb.ts",
    "line": 12,
    "recorded_at": "2026-10-17T16:00:00Z"
  }
]
```

Commit `archon.todo.json` into git alongside `archon.config.json`.

### Phase 2: Lock Down CI (Day 2)
In CI, run `archon check` pointing to the baseline snapshot:

```bash
archon check --config archon.config.json
```

Because all pre-existing violations are recorded in the baseline snapshot, **CI passes with 0 failures**.

> [!IMPORTANT]
> Any **new** architectural violation or cyclic import introduced in a pull request is not in the baseline snapshot and will immediately fail CI!

### Phase 3: Ratchet Down Technical Debt (Ongoing)
Whenever an engineer refactors or cleans up a legacy violation, run:

```bash
archon baseline --update
```

Archon automatically prunes the resolved entries from `archon.todo.json`. The debt count only ever decreases, guaranteeing that architectural quality steadily improves over time.
