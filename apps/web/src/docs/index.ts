import gettingStartedMd from './getting-started.md?raw';
import configurationMd from './configuration.md?raw';
import architecturalPresetsMd from './architectural-presets.md?raw';
import cliReferenceMd from './cli-reference.md?raw';
import lspSetupMd from './lsp-setup.md?raw';
import ciBaselineMigrationMd from './ci-baseline-migration.md?raw';
import installationMd from './installation.md?raw';
import privacyMd from './privacy.md?raw';

export { installationMd, privacyMd };

export interface TocItem {
  id: string;
  text: string;
  level: number;
}

export interface DocArticle {
  slug: string;
  title: string;
  category: 'Getting Started' | 'Core Concepts' | 'Tooling & CI' | 'Compliance & Security';
  description: string;
  readTime: string;
  markdown: string;
  tags: string[];
}

/**
 * Parses markdown headers (## and ###) to generate table of contents items.
 */
export function extractTableOfContents(markdown: string): TocItem[] {
  const lines = markdown.split('\n');
  const items: TocItem[] = [];
  const idCounts = new Map<string, number>();

  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith('## ') || trimmed.startsWith('### ')) {
      const level = trimmed.startsWith('## ') ? 2 : 3;
      const text = trimmed.replace(/^#{2,3}\s+/, '').replace(/[*_`]/g, '').trim();
      let id = text
        .toLowerCase()
        .replace(/[^\w\s-]/g, '')
        .replace(/\s+/g, '-');

      if (id && text) {
        const count = idCounts.get(id) || 0;
        idCounts.set(id, count + 1);
        if (count > 0) {
          id = `${id}-${count}`;
        }
        items.push({ id, text, level });
      }
    }
  }

  return items;
}

export const DOC_ARTICLES: DocArticle[] = [
  {
    slug: 'getting-started',
    title: 'Getting Started with Archon',
    category: 'Getting Started',
    description: 'Zero-overhead architectural governance, installation options, quick initialization, and fundamental concepts.',
    readTime: '3 min read',
    markdown: gettingStartedMd,
    tags: ['install', 'cargo', 'brew', 'npm', 'quickstart', 'init', 'check', 'setup'],
  },
  {
    slug: 'configuration',
    title: 'Configuration Guide',
    category: 'Core Concepts',
    description: 'archon.config.json schema reference, layer globs, boundary rules, facade enforcement, and ignore pragmas.',
    readTime: '6 min read',
    markdown: configurationMd,
    tags: ['config', 'schema', 'rules', 'deny', 'allow', 'layers', 'globs', 'facade', 'pragmas', 'ignore'],
  },
  {
    slug: 'architectural-presets',
    title: 'Architectural Presets & Patterns',
    category: 'Core Concepts',
    description: 'Production-ready configurations for Clean Architecture, Hexagonal (Ports & Adapters), DDD Bounded Contexts, and FSD.',
    readTime: '5 min read',
    markdown: architecturalPresetsMd,
    tags: ['clean', 'hexagonal', 'ddd', 'fsd', 'presets', 'ports', 'adapters', 'domain', 'infrastructure'],
  },
  {
    slug: 'cli-reference',
    title: 'CLI Command Reference & Flags',
    category: 'Tooling & CI',
    description: 'Detailed documentation for check, baseline, impact, graph, init, and lsp commands, flags, and exit codes.',
    readTime: '7 min read',
    markdown: cliReferenceMd,
    tags: ['cli', 'check', 'baseline', 'impact', 'graph', 'init', 'lsp', 'flags', 'exit codes', 'sarif'],
  },
  {
    slug: 'lsp-setup',
    title: 'Language Server Protocol (LSP) Setup',
    category: 'Tooling & CI',
    description: 'Configuring VS Code, Cursor, Neovim, and IntelliJ for real-time diagnostics, hover telemetry, and quick-fixes.',
    readTime: '4 min read',
    markdown: lspSetupMd,
    tags: ['lsp', 'vscode', 'cursor', 'neovim', 'intellij', 'helix', 'diagnostics', 'hover', 'quick-fix'],
  },
  {
    slug: 'ci-baseline-migration',
    title: 'CI/CD & Baseline Migration',
    category: 'Tooling & CI',
    description: 'Automating boundary checks with GitHub Actions, SARIF upload, and gradual adoption via archon.todo.json.',
    readTime: '5 min read',
    markdown: ciBaselineMigrationMd,
    tags: ['ci', 'github actions', 'baseline', 'sarif', 'brownfield', 'todo', 'migration', 'ratchet'],
  },
  {
    slug: 'privacy',
    title: 'Privacy & Security Policy',
    category: 'Compliance & Security',
    description: 'Zero data exfiltration, local-first AST parsing, absence of tracking cookies or telemetries, and edge hosting security.',
    readTime: '4 min read',
    markdown: privacyMd,
    tags: ['privacy', 'security', 'zero telemetry', 'exfiltration', 'gdpr', 'ccpa', 'air-gapped', 'audit', 'csp'],
  },
];

export function getDocArticle(slug: string): DocArticle | undefined {
  return DOC_ARTICLES.find((doc) => doc.slug === slug);
}
