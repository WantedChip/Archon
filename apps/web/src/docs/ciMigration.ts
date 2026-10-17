import { DocArticle } from './types';

export const ciMigrationDoc: DocArticle = {
  id: 'ci-migration',
  title: 'CI/CD & Baseline Migration',
  category: 'Integrations',
  categoryOrder: 6,
  description:
    'Automate architectural governance in GitHub Actions, configure SARIF code scanning, and gradually eliminate legacy technical debt with archon.todo.json.',
  readTime: '6 min read',
  keywords: [
    'ci',
    'cd',
    'github actions',
    'action.yml',
    'pr comment',
    'annotations',
    'sarif',
    'code scanning',
    'baseline',
    'migration',
    'brownfield',
    'archon.todo.json',
  ],
  previous: { id: 'lsp-setup', title: 'LSP & Editor Setup' },
  next: undefined,
  sections: [
    {
      id: 'github-actions',
      title: 'Automating with GitHub Actions',
      description: 'The official composite GitHub Action provides zero-overhead pull request checks.',
      blocks: [
        {
          type: 'paragraph',
          text: 'The official `WantedChip/archon@v1` composite GitHub Action runs `archon check` on every commit and pull request. It can post sticky diagnostic PR comments, generate inline workflow diff annotations, and output SARIF files for GitHub Code Scanning.',
        },
        {
          type: 'code',
          language: 'yaml',
          code: `name: Archon Architecture Guard
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  archon-guard:
    name: Verify Architectural Boundaries
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pull-requests: write # Required for sticky PR comment
      security-events: write # Required for SARIF upload
    steps:
      - name: Checkout Codebase
        uses: actions/checkout@v4
        with:
          fetch-depth: 0 # Full git history for diff comparisons

      - name: Run Archon Sentinel
        uses: WantedChip/archon@v1
        with:
          config_path: "archon.config.json"
          strict: true
          annotations: true
          pr_comment: true
          sarif_file: "archon-results.sarif"

      - name: Upload SARIF to GitHub Code Scanning
        if: always()
        uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: "archon-results.sarif"`,
          title: '.github/workflows/archon-ci.yml',
          caption: 'Complete GitHub Actions workflow with annotations, sticky comments, and SARIF upload.',
        },
      ],
    },
    {
      id: 'pr-feedback',
      title: 'Inline PR Diff Annotations & Sticky Comments',
      description: 'Real-time visual feedback on PRs where developers already review code.',
      blocks: [
        {
          type: 'paragraph',
          text: 'When Archon runs in CI with `annotations: true` and `pr_comment: true`, it provides two synchronized layers of developer feedback:',
        },
        {
          type: 'list',
          items: [
            '**Inline Diff Annotations:** Emits native GitHub Actions workflow commands (`::error file=...,line=...::...`) that place warning and error markers directly inside the GitHub "Files changed" pull request tab.',
            '**Sticky PR Comment with Mermaid Diagrams:** Summarizes scanned files and rules, provides collapsible `<details>` cards with exact code snippets and squiggles, and generates automated Mermaid architecture diagrams illustrating the illegal cross-layer dependency arrows.',
          ],
        },
        {
          type: 'code',
          language: 'mermaid',
          code: `graph TD
  subgraph Presentation Layer
    C["controllers/order_controller.ts"]
  end
  subgraph Domain Layer
    D["domain/order.ts"]
  end
  subgraph Infrastructure Layer
    I["infrastructure/postgres_repo.ts"]
  end

  C --> D
  D -. "❌ ILLEGAL LEAK" .-> I
  style D stroke:#FF4D4D,stroke-width:2px`,
          title: 'Automated PR Mermaid Diagram',
          caption: 'Generated directly in pull request comments to show architects exactly where layers leak.',
        },
      ],
    },
    {
      id: 'sarif-scanning',
      title: 'SARIF 2.1.0 & GitHub Code Scanning Integration',
      description: 'Native security and compliance tracking in GitHub Advanced Security.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Archon outputs native OASIS SARIF 2.1.0 (`Static Analysis Results Interchange Format`). When uploaded to GitHub Code Scanning, architectural boundary breaches appear alongside security vulnerabilities in the repository **Security** tab.',
        },
        {
          type: 'code',
          language: 'bash',
          code: `# Generate SARIF output locally or in any CI runner
$ archon check --format sarif > archon.sarif`,
          title: 'Terminal — SARIF Generation',
        },
      ],
    },
    {
      id: 'baseline-adoption',
      title: 'Gradual Baseline Adoption (`archon.todo.json`)',
      description: 'Adopt compiler-grade governance on 100k+ LOC brownfield repositories on day one.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Legacy codebases often contain hundreds of pre-existing layer breaches. Forcing teams to resolve every historical violation before adopting Archon creates organizational gridlock. Archon solves this through baseline snapshots.',
        },
        {
          type: 'subheading',
          title: 'Step 1: Snapshot Existing Violations',
          id: 'baseline-step-1',
        },
        {
          type: 'code',
          language: 'bash',
          code: `$ archon baseline record
[ARCHON] Scanned 412 files across repository.
[ARCHON] Found 142 legacy boundary violations.
[ARCHON] Recorded SHA-256 fingerprints into archon.todo.json.
[ARCHON] Baseline locked: CI pipelines will now pass!`,
          title: 'Terminal — Recording Baseline',
        },
        {
          type: 'subheading',
          title: 'Step 2: Commit `archon.todo.json` to Repository',
          id: 'baseline-step-2',
        },
        {
          type: 'paragraph',
          text: 'Commit `archon.todo.json` into your git repository alongside `archon.config.json`. CI will now ignore the 142 legacy debt items while strictly blocking any new violations introduced in pull requests.',
        },
        {
          type: 'subheading',
          title: 'Step 3: Continuous Burndown',
          id: 'baseline-step-3',
        },
        {
          type: 'paragraph',
          text: 'Whenever an engineer refactors legacy code and removes an illegal import, Archon detects the resolution. You can re-run `archon baseline record` to burn down the count (e.g. 142 ➔ 110 ➔ 0), ratcheting architectural quality over time.',
        },
      ],
    },
  ],
};
