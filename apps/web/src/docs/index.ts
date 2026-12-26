import gettingStartedMd from './getting-started.md?raw';
import installationMd from './installation.md?raw';
import configurationMd from './configuration.md?raw';
import architecturalPresetsMd from './architectural-presets.md?raw';
import cliReferenceMd from './cli-reference.md?raw';
import lspSetupMd from './lsp-setup.md?raw';
import ciBaselineMigrationMd from './ci-baseline-migration.md?raw';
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
 * Strips basic inline markdown formatting from heading text for stable anchor IDs.
 */
export function stripHeadingMarkdown(text: string): string {
  return text.replace(/[*_`]/g, '').trim();
}

/**
 * Creates a deterministic, deduplicated heading-slug generator shared between
 * DocViewer, Table of Contents extraction, and SearchModal.
 */
export function createHeadingSlugger(): (rawText: string) => string {
  const counts = new Map<string, number>();

  return (rawText: string): string => {
    const clean = stripHeadingMarkdown(rawText);
    const base =
      clean
        .toLowerCase()
        .replace(/[^\w\s-]/g, '')
        .replace(/\s+/g, '-') || 'section';

    const count = counts.get(base) || 0;
    counts.set(base, count + 1);
    return count === 0 ? base : `${base}-${count}`;
  };
}

/**
 * Parses markdown headers (## and ###) to generate table of contents items.
 */
export function extractTableOfContents(markdown: string): TocItem[] {
  const lines = markdown.split('\n');
  const items: TocItem[] = [];
  const nextSlug = createHeadingSlugger();
  let inCodeFence = false;

  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith('```')) {
      inCodeFence = !inCodeFence;
      continue;
    }
    if (inCodeFence) continue;

    const match = trimmed.match(/^(#{1,3})\s+(.+)$/);
    if (!match) continue;
    const level = match[1].length;
    const text = stripHeadingMarkdown(match[2]);
    // Always advance slugger for h1-h3 so duplicate counts match DocViewer verbatim
    const id = nextSlug(match[2]);

    if ((level === 2 || level === 3) && text) {
      items.push({ id, text, level });
    }
  }

  return items;
}

export const DOC_ARTICLES: DocArticle[] = [
  {
    slug: 'getting-started',
    title: 'Getting Started with Archon',
    category: 'Getting Started',
    description: 'Local-first architectural governance, quick initialization, and fundamental concepts.',
    readTime: '3 min read',
    markdown: gettingStartedMd,
    tags: ['install', 'cargo', 'quickstart', 'init', 'check', 'setup', 'xxh3', 'cache'],
  },
  {
    slug: 'installation',
    title: 'Installation Guide',
    category: 'Getting Started',
    description: 'Install scripts, building from source, 7-target binary matrix, and SHA256 verification.',
    readTime: '4 min read',
    markdown: installationMd,
    tags: ['install', 'cargo', 'source', 'binaries', 'sha256', 'targets', 'linux', 'macos', 'windows'],
  },
  {
    slug: 'configuration',
    title: 'Configuration Guide',
    category: 'Core Concepts',
    description: 'archon.config.json schema reference, layer patterns, boundary rules, facades, cycles, and ignore pragmas.',
    readTime: '6 min read',
    markdown: configurationMd,
    tags: ['config', 'schema', 'rules', 'deny', 'allow', 'layers', 'patterns', 'facade', 'cycles', 'pragmas', 'ignore'],
  },
  {
    slug: 'architectural-presets',
    title: 'Architectural Presets & Patterns',
    category: 'Core Concepts',
    description: 'Ready-to-copy configurations for Clean Architecture, Hexagonal, DDD Bounded Contexts, and FSD.',
    readTime: '5 min read',
    markdown: architecturalPresetsMd,
    tags: ['clean', 'hexagonal', 'ddd', 'fsd', 'presets', 'ports', 'adapters', 'domain', 'infrastructure'],
  },
  {
    slug: 'cli-reference',
    title: 'CLI Command Reference & Flags',
    category: 'Tooling & CI',
    description: 'Complete reference for check, baseline, impact, graph, init, cache clean, and lsp commands, flags, and exit codes.',
    readTime: '7 min read',
    markdown: cliReferenceMd,
    tags: ['cli', 'check', 'scan', 'baseline', 'impact', 'graph', 'init', 'cache', 'lsp', 'flags', 'exit codes', 'sarif', 'github-pr'],
  },
  {
    slug: 'lsp-setup',
    title: 'Language Server Protocol (LSP) Setup',
    category: 'Tooling & CI',
    description: 'Configuring VS Code, Cursor, Neovim, JetBrains, and Helix for real-time diagnostics and quick-fixes.',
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
    tags: ['ci', 'github actions', 'baseline', 'record', 'prune', 'sarif', 'brownfield', 'todo', 'migration'],
  },
  {
    slug: 'privacy',
    title: 'Privacy & Security Policy',
    category: 'Compliance & Security',
    description: 'Zero data exfiltration, local-first AST parsing, client-side playground simulation, and CSP security posture.',
    readTime: '4 min read',
    markdown: privacyMd,
    tags: ['privacy', 'security', 'zero telemetry', 'exfiltration', 'gdpr', 'ccpa', 'air-gapped', 'audit', 'csp'],
  },
];

export function getDocArticle(slug: string): DocArticle | undefined {
  return DOC_ARTICLES.find((doc) => doc.slug === slug);
}
