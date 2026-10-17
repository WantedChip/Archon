import { DocArticle } from './types';

export const gettingStartedDoc: DocArticle = {
  id: 'getting-started',
  title: 'Getting Started',
  category: 'Overview',
  categoryOrder: 1,
  description:
    'Install Archon, initialize architectural guardrails for your repository, and run your first sub-150ms verification scan in under two minutes.',
  readTime: '3 min read',
  keywords: [
    'install',
    'installation',
    'cargo',
    'homebrew',
    'brew',
    'npm',
    'npx',
    'init',
    'quickstart',
    'check',
    'setup',
    'cli',
  ],
  previous: undefined,
  next: { id: 'configuration', title: 'Configuration Reference' },
  sections: [
    {
      id: 'installation',
      title: 'Installation Options',
      description: 'Choose your preferred package manager to install the Archon CLI binary.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Archon is distributed as a standalone, zero-runtime native binary compiled for Linux, macOS (Apple Silicon & Intel), and Windows. You can install it via Cargo, Homebrew, npm/npx, or download direct binaries from GitHub Releases.',
        },
        {
          type: 'subheading',
          title: 'Option 1: Cargo (Recommended for Rust & Systems Developers)',
          id: 'install-cargo',
        },
        {
          type: 'code',
          language: 'bash',
          code: '$ cargo install archon-cli',
          title: 'Terminal — Rust Toolchain',
          caption: 'Compiles and links the optimized native binary with Rayon parallelism and mimalloc support.',
        },
        {
          type: 'subheading',
          title: 'Option 2: Homebrew (macOS & Linux)',
          id: 'install-homebrew',
        },
        {
          type: 'code',
          language: 'bash',
          code: `$ brew tap wantedchip/tap
$ brew install archon`,
          title: 'Terminal — Homebrew',
          caption: 'Installs pre-compiled, code-signed Mach-O universal binaries for ARM64 and x86_64.',
        },
        {
          type: 'subheading',
          title: 'Option 3: npm / npx (Node.js & Frontend Projects)',
          id: 'install-npm',
        },
        {
          type: 'code',
          language: 'bash',
          code: `# Run ephemerally without installing
$ npx archon-cli check

# Or install globally into your PATH
$ npm install -g archon-cli`,
          title: 'Terminal — Node.js Package Manager',
          caption: 'The npm wrapper automatically downloads the matching native binary for your OS and architecture.',
        },
        {
          type: 'callout',
          variant: 'tip',
          title: 'Binary Verification',
          text: 'After installation, verify that the Archon compiler is on your PATH by running `archon --version`. You should see `archon 0.8.x` with native SIMD and Rayon acceleration enabled.',
        },
      ],
    },
    {
      id: 'workspace-init',
      title: 'Initializing Architectural Governance (`archon init`)',
      description: 'Bootstrap an architectural configuration file tailored to your codebase patterns.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Archon governs architectural integrity using a declarative `archon.config.json` configuration file stored in your repository root. Use `archon init` to launch an interactive wizard or specify an architectural preset directly.',
        },
        {
          type: 'code',
          language: 'bash',
          code: `# Launch interactive configuration setup
$ archon init

# Or bootstrap directly from an architectural blueprint
$ archon init --preset clean      # Uncle Bob Clean Architecture
$ archon init --preset hexagonal  # Ports & Adapters
$ archon init --preset ddd        # Domain-Driven Bounded Contexts
$ archon init --preset fsd        # Feature-Sliced Design (Frontend)`,
          title: 'Terminal — Workspace Scaffolding',
        },
        {
          type: 'paragraph',
          text: 'For example, choosing the Clean Architecture preset generates the following production-ready configuration in `archon.config.json`:',
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": 1,
  "layers": [
    { "name": "domain", "match": "**/domain/**", "description": "Core domain entities and business rules" },
    { "name": "application", "match": "**/application/**", "description": "Use cases, commands, and orchestration" },
    { "name": "infrastructure", "match": "**/infrastructure/**", "description": "Database adapters, external APIs, and file I/O" },
    { "name": "presentation", "match": "**/presentation/**", "description": "Controllers, CLI handlers, and UI components" }
  ],
  "rules": [
    { "from": "domain", "deny": ["application", "infrastructure", "presentation"], "severity": "error" },
    { "from": "application", "deny": ["infrastructure", "presentation"], "severity": "error" },
    { "from": "infrastructure", "deny": ["presentation"], "severity": "error" }
  ],
  "cycles": { "allow": false, "severity": "error" }
}`,
          title: 'archon.config.json',
          caption: 'Declarative configuration mapping layer globs to strict inward dependency rules.',
        },
      ],
    },
    {
      id: 'first-verification',
      title: 'Running Your First Verification (`archon check`)',
      description: 'Execute instant multi-language AST parsing, graph allocation, and boundary evaluation.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Run `archon check` from anywhere inside your repository. Archon automatically indexes source files across TypeScript, JavaScript, Python, Go, and Rust, builds a Petgraph directed dependency graph in memory, and evaluates all declared boundary rules.',
        },
        {
          type: 'code',
          language: 'bash',
          code: `$ archon check
[ARCHON] Initializing polyglot AST scanner (TypeScript, Python, Go, Rust)...
[ARCHON] Content-hashed incremental cache: 412 / 412 files indexed (0.002s)
[ARCHON] Building Petgraph directed dependency graph: 1,842 nodes, 4,912 edges (0.003s)
[ARCHON] Evaluating layer boundaries (Clean Architecture v1)...
✔ packages/core/domain/user.ts: allowed
✔ packages/core/application/user_service.ts: allowed
✔ packages/core/infrastructure/postgres_repo.ts: allowed

ARCHON SENTINEL STATUS: CLEAN (0 violations detected)
Scanned: 412 files | Duration: 12.4ms | Peak Memory: 18.2 MB`,
          title: 'Terminal — Verification Output',
          caption: 'Archon executes sub-15ms cold evaluations on multi-thousand file repositories.',
        },
        {
          type: 'callout',
          variant: 'important',
          title: 'Exit Codes for CI/CD',
          text: '`archon check` exits with status `0` when zero boundary violations or circular import loops are detected. If illegal cross-layer imports exist, Archon outputs precise file:line:col coordinates and exits with code `1`, immediately blocking broken pull requests.',
        },
      ],
    },
    {
      id: 'next-steps',
      title: 'Next Steps & Recommended Workflows',
      description: 'Supercharge your development lifecycle with real-time feedback loops.',
      blocks: [
        {
          type: 'list',
          items: [
            '**Editor Integration:** Start the Archon Language Server (`archon lsp --stdio`) in VS Code, Cursor, Neovim, or IntelliJ to receive real-time red squiggles and 1-click AST facade auto-fixes directly in your editor.',
            '**Pre-Commit Hook:** Add `archon check --staged` to your pre-commit config for instant (<1ms) git staged file validation prior to committing.',
            '**GitHub Actions Automation:** Configure the official `WantedChip/archon@v1` composite action to post sticky pull request comments and upload SARIF 2.1.0 security scanning reports.',
            '**Legacy Brownfield Adoption:** Run `archon baseline record` to snapshot existing legacy debt into `archon.todo.json` so you can enforce clean rules on all new code without breaking legacy features.',
          ],
        },
      ],
    },
  ],
};
