import { DocArticle } from './types';

export const cliReferenceDoc: DocArticle = {
  id: 'cli-reference',
  title: 'CLI Command Reference',
  category: 'Reference',
  categoryOrder: 4,
  description:
    'Exhaustive command-line interface reference for all Archon commands: check, baseline, impact, graph, init, and lsp.',
  readTime: '7 min read',
  keywords: [
    'cli',
    'reference',
    'commands',
    'flags',
    'options',
    'check',
    'baseline',
    'impact',
    'graph',
    'init',
    'lsp',
    'staged',
    'diff',
    'format',
    'strict',
    'sarif',
    'github-annotations',
  ],
  previous: { id: 'presets', title: 'Architectural Presets' },
  next: { id: 'lsp-setup', title: 'LSP & Editor Setup' },
  sections: [
    {
      id: 'overview',
      title: 'Global CLI Conventions & Exit Codes',
      description: 'Standard invocation syntax, logging flags, and exit code semantics.',
      blocks: [
        {
          type: 'code',
          language: 'bash',
          code: `$ archon [COMMAND] [OPTIONS]
$ archon --help
$ archon --version`,
          title: 'CLI Invocation Syntax',
        },
        {
          type: 'table',
          headers: ['Exit Code', 'Status', 'Meaning'],
          rows: [
            ['0', 'CLEAN', 'All architectural layer boundaries and circular dependency constraints passed.'],
            ['1', 'VIOLATION', 'One or more boundary violations, cyclic import loops, or public API breaches detected.'],
            ['2', 'CONFIG / IO ERROR', 'Invalid configuration syntax, missing files, or filesystem permission failure.'],
          ],
        },
      ],
    },
    {
      id: 'cmd-check',
      title: '`archon check` — Architectural Verification',
      description: 'Parse source files across the workspace, construct the Petgraph IR, and evaluate boundary constraints.',
      blocks: [
        {
          type: 'code',
          language: 'bash',
          code: `# Standard full-workspace verification
$ archon check

# Scan only git staged files (instant <1ms for pre-commit hooks)
$ archon check --staged

# Scan changed files on current feature branch compared to target ref
$ archon check --diff origin/main

# Output machine-readable SARIF 2.1.0 for GitHub Code Scanning
$ archon check --format sarif > results.sarif

# Enforce strict zero-tolerance mode (treat warnings as errors)
$ archon check --strict

# Suppress known legacy violations using baseline snapshot
$ archon check --baseline archon.todo.json

# Emit GitHub Actions workflow command annotations to stdout
$ archon check --github-annotations`,
          title: 'Terminal — archon check Usage Examples',
        },
        {
          type: 'table',
          headers: ['Flag / Option', 'Type', 'Default', 'Description'],
          rows: [
            ['--staged', 'boolean', 'false', 'Scans only staged files in the local git index. Short-circuits in <1ms when no files staged.'],
            ['--diff <ref>', 'string', '—', 'Scans only modified files compared to target git ref (e.g. main, origin/main, HEAD~1).'],
            ['--format <fmt>', 'enum', 'text', 'Output format: "text" (Kinetic Obsidian terminal), "json", "sarif", or "github-pr".'],
            ['--strict', 'boolean', 'false', 'Treats warnings as errors, exiting with code 1 if any warnings are detected.'],
            ['--baseline <path>', 'path', 'archon.todo.json', 'Path to baseline file containing frozen legacy violations.'],
            ['--github-annotations', 'boolean', 'false', 'Outputs inline GitHub Actions workflow commands (::error and ::warning) to stdout.'],
            ['-c, --config <path>', 'path', 'archon.config.json', 'Path to custom configuration file.'],
            ['-p, --path <path>', 'path', '.', 'Workspace root directory to scan.'],
          ],
        },
      ],
    },
    {
      id: 'cmd-baseline',
      title: '`archon baseline` — Technical Debt Freeze',
      description: 'Snapshot and manage pre-existing architectural debt in legacy brownfield repositories.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Brownfield adoption of architectural governance often fails because legacy repositories contain hundreds of pre-existing layer leaks. `archon baseline` freezes current violations so new pull requests cannot introduce new debt.',
        },
        {
          type: 'code',
          language: 'bash',
          code: `# Snapshot all current violations into archon.todo.json
$ archon baseline record

# Clear active baseline file to restore cold zero-suppression evaluation
$ archon baseline clear`,
          title: 'Terminal — archon baseline Usage',
        },
        {
          type: 'table',
          headers: ['Subcommand', 'Description'],
          rows: [
            ['record', 'Scans the workspace and records all active violations into archon.todo.json with SHA-256 fingerprint hashes.'],
            ['clear', 'Removes or resets the archon.todo.json baseline file.'],
          ],
        },
      ],
    },
    {
      id: 'cmd-impact',
      title: '`archon impact <symbol>` — Blast-Radius Analysis',
      description: 'Calculate the transitive downstream reachability matrix of modifying a symbol or file.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Before refactoring an entity or shared interface, run `archon impact` to determine the exact downstream blast radius across monorepo layers.',
        },
        {
          type: 'code',
          language: 'bash',
          code: `# Analyze impact of a specific domain entity
$ archon impact packages/core/domain/user.ts

# Compute transitive call graph across entire monorepo
$ archon impact calculateTax --transitive

# Output structured JSON report for tooling integration
$ archon impact IOrderRepository --transitive --json`,
          title: 'Terminal — archon impact Examples',
        },
        {
          type: 'table',
          headers: ['Flag / Option', 'Type', 'Default', 'Description'],
          rows: [
            ['--transitive', 'boolean', 'true', 'Recursively follows outgoing dependency edges to compute full downstream reachability.'],
            ['--json', 'boolean', 'false', 'Outputs machine-readable JSON detailing affected files, callers, and test suites.'],
          ],
        },
      ],
    },
    {
      id: 'cmd-graph',
      title: '`archon graph` — Architectural Diagram Exporter',
      description: 'Export the Petgraph dependency graph to visual diagrams and graph analysis formats.',
      blocks: [
        {
          type: 'code',
          language: 'bash',
          code: `# Export interactive Mermaid.js diagram to terminal
$ archon graph --format mermaid

# Export top-down Mermaid diagram saved to file
$ archon graph --format mermaid --direction TD -o architecture.mmd

# Export Graphviz DOT format for SVG/PNG rendering
$ archon graph --format dot -o graph.dot

# Export node-link JSON graph for web visualization
$ archon graph --format json -o graph.json`,
          title: 'Terminal — archon graph Examples',
        },
        {
          type: 'table',
          headers: ['Flag / Option', 'Type', 'Default', 'Description'],
          rows: [
            ['--format <fmt>', 'enum', 'mermaid', 'Export format: "mermaid", "dot", or "json".'],
            ['--direction <dir>', 'enum', 'TD', 'Mermaid graph flow direction: "TD" (Top-Down) or "LR" (Left-to-Right).'],
            ['-o, --output <file>', 'path', 'stdout', 'Target output file path.'],
          ],
        },
      ],
    },
    {
      id: 'cmd-init',
      title: '`archon init` — Guided Scaffolding',
      description: 'Generate an archon.config.json file tailored to your architecture.',
      blocks: [
        {
          type: 'table',
          headers: ['Flag', 'Type', 'Description'],
          rows: [
            ['--preset <clean|hexagonal|ddd|fsd>', 'enum', 'Initializes the config pre-populated with chosen architectural template.'],
            ['--force', 'boolean', 'Overwrites existing archon.config.json file without prompting.'],
          ],
        },
      ],
    },
    {
      id: 'cmd-lsp',
      title: '`archon lsp` — Language Server Protocol Daemon',
      description: 'Start the real-time background LSP daemon for editor integration.',
      blocks: [
        {
          type: 'table',
          headers: ['Flag', 'Type', 'Default', 'Description'],
          rows: [
            ['--stdio', 'boolean', 'true', 'Communicates with the editor over standard input/output (standard LSP transport).'],
            ['--socket <addr>', 'string', '—', 'Binds the LSP server to a TCP socket address (e.g. 127.0.0.1:9257).'],
          ],
        },
      ],
    },
  ],
};
