import { DocArticle } from './types';

export const configurationDoc: DocArticle = {
  id: 'configuration',
  title: 'Configuration Reference',
  category: 'Configuration',
  categoryOrder: 2,
  description:
    'Complete schema reference for archon.config.json, including layer glob expressions, directional rules, public API facades, and inline pragma suppressions.',
  readTime: '5 min read',
  keywords: [
    'config',
    'configuration',
    'schema',
    'archon.config.json',
    'layers',
    'rules',
    'globs',
    'allow',
    'deny',
    'public_api',
    'facade',
    'cycles',
    'ignore',
    'pragma',
    'suppression',
  ],
  previous: { id: 'getting-started', title: 'Getting Started' },
  next: { id: 'presets', title: 'Architectural Presets' },
  sections: [
    {
      id: 'schema-overview',
      title: 'Full `archon.config.json` Schema',
      description: 'The root configuration file governing layers, boundary rules, cycle policies, and file ignore sets.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Archon parses `archon.config.json` from the repository root. The configuration uses JSON with JSON Schema validation support, providing instant autocompletion and hover documentation in modern code editors.',
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": 1,
  "layers": [
    {
      "name": "domain",
      "match": "**/domain/**",
      "description": "Core business entities, value objects, and domain events",
      "public_api": "**/domain/index.ts"
    },
    {
      "name": "application",
      "match": "**/application/**",
      "description": "Application use cases, orchestration, and DTOs",
      "public_api": "**/application/index.ts"
    },
    {
      "name": "infrastructure",
      "match": "**/infrastructure/**",
      "description": "Database repositories, external client adapters, and hardware drivers"
    },
    {
      "name": "presentation",
      "match": ["**/ui/**", "**/controllers/**", "**/api/**"],
      "description": "User interfaces, REST endpoints, and CLI presentation"
    }
  ],
  "rules": [
    {
      "from": "domain",
      "deny": ["application", "infrastructure", "presentation"],
      "severity": "error",
      "name": "domain-isolation",
      "message": "Domain entities must be pure and free of external framework dependencies."
    },
    {
      "from": "application",
      "deny": ["infrastructure", "presentation"],
      "severity": "error",
      "name": "application-independence",
      "message": "Application layer cannot depend on concrete infrastructure or presentation details."
    },
    {
      "from": "infrastructure",
      "deny": ["presentation"],
      "severity": "error",
      "name": "infrastructure-presentation-leak",
      "message": "Infrastructure cannot import presentation or UI modules."
    }
  ],
  "cycles": {
    "allow": false,
    "severity": "error"
  },
  "ignore": [
    "**/node_modules/**",
    "**/dist/**",
    "**/target/**",
    "**/.git/**",
    "**/*.test.*",
    "**/*.spec.*"
  ]
}`,
          title: 'archon.config.json — Complete Schema',
          caption: 'All top-level keys supported by Archon compiler v0.8+.',
        },
      ],
    },
    {
      id: 'layer-definitions',
      title: 'Layer Definitions (`layers`)',
      description: 'Mapping directory patterns and file globs to logical architectural layers.',
      blocks: [
        {
          type: 'paragraph',
          text: 'The `layers` array declares the conceptual zones of your software system. Every source file parsed by Archon is tested against these patterns to determine its architectural membership.',
        },
        {
          type: 'table',
          headers: ['Property', 'Type', 'Required', 'Description'],
          rows: [
            ['name', 'string', 'Yes', 'Unique identifier for the layer (e.g. "domain", "application", "infra").'],
            ['match', 'string | string[]', 'Yes', 'Glob pattern or array of globs matching file paths belonging to this layer.'],
            ['description', 'string', 'No', 'Human-readable documentation displayed in LSP hover telemetry and PR reports.'],
            ['public_api', 'string', 'No', 'Glob pattern matching the allowed public facade entry point(s) for this layer.'],
          ],
        },
        {
          type: 'subheading',
          title: 'Glob Pattern Syntax & Resolution Rules',
          id: 'glob-rules',
        },
        {
          type: 'paragraph',
          text: 'Archon normalizes all paths to forward slashes (`/`) across Windows, macOS, and Linux before evaluating globs:',
        },
        {
          type: 'list',
          items: [
            '`**/domain/**` matches any file under a directory named `domain` at any directory depth (e.g., `packages/billing/domain/invoice.ts`).',
            '`src/features/*` matches direct children under `src/features/`.',
            '`src/features/**` matches any file recursively under `src/features/`.',
            'When a file matches multiple layer patterns, the earliest declared layer in the `layers` array takes precedence.',
          ],
        },
      ],
    },
    {
      id: 'directional-rules',
      title: 'Directional Boundary Rules (`rules`)',
      description: 'Enforcing legal and forbidden dependency directions across layers.',
      blocks: [
        {
          type: 'paragraph',
          text: 'The `rules` array defines the allowable flow of imports. You can define rules using either `deny` lists (blacklisting illegal targets) or `allow` lists (whitelisting only permitted targets).',
        },
        {
          type: 'table',
          headers: ['Field', 'Type', 'Default', 'Description'],
          rows: [
            ['from', 'string', '—', 'The source layer initiating the import.'],
            ['deny', 'string[]', '[]', 'List of target layers that the source layer is strictly forbidden from importing.'],
            ['allow', 'string[]', '[]', 'List of target layers that the source layer is permitted to import (all others denied).'],
            ['severity', '"error" | "warning" | "info"', '"error"', 'Diagnostic severity level. Errors exit with code 1; warnings report advice.'],
            ['name', 'string', '—', 'Unique rule identifier used in LSP diagnostic codes and inline ignore directives.'],
            ['message', 'string', '—', 'Custom error explanation displayed in terminal output and PR comment details.'],
          ],
        },
        {
          type: 'callout',
          variant: 'tip',
          title: 'Allow vs. Deny Strategy',
          text: 'Use `deny` when you want a relaxed permissive architecture where everything is allowed except specific forbidden leaks. Use `allow` when enforcing a strict zero-trust boundary where all imports are forbidden unless explicitly whitelisted.',
        },
      ],
    },
    {
      id: 'public-api-facades',
      title: 'Public API & Facade Visibility Enforcement',
      description: 'Prevent encapsulation leaks by restricting cross-layer imports to explicit barrel files.',
      blocks: [
        {
          type: 'paragraph',
          text: 'In complex systems, layer boundaries are often breached not just by importing the wrong layer, but by reaching deep into another layer’s private implementation files. When `public_api` is defined for a layer, external layers are forbidden from importing internal files directly.',
        },
        {
          type: 'code',
          language: 'typescript',
          code: `// ❌ ILLEGAL: Deep private import into domain internals
import { calculateTaxInternal } from '../domain/internal/tax_calculator';

// ✔ LEGAL: Importing through the official domain public facade
import { calculateTax } from '../domain';`,
          title: 'Example: Facade Enforcement',
          caption: 'External layers must consume symbols re-exported by the declared public_api entrypoint.',
        },
        {
          type: 'paragraph',
          text: 'When Archon detects a private facade breach, the Language Server offers a **1-Click Facade Auto-Fix** code action that rewrites the deep path to the public barrel automatically.',
        },
      ],
    },
    {
      id: 'inline-suppressions',
      title: 'Inline Ignore Directives (`// archon-ignore-line`)',
      description: 'Pragmas for documented, scoped temporary exceptions directly in source code.',
      blocks: [
        {
          type: 'paragraph',
          text: 'When a temporary exception is necessary during refactoring, developers can suppress boundary diagnostics on a specific line using an inline comment pragma. Suppressions require a structured format to encourage accountability.',
        },
        {
          type: 'code',
          language: 'typescript',
          code: `// archon-ignore-line [domain-isolation]: Temporary migration for Stripe webhook v1
import { StripeWebhookAdapter } from '../infrastructure/stripe';

// Or in Python files:
# archon-ignore-line [domain-isolation]: Legacy auth token fallback
from services.infrastructure.auth import LegacyAuthToken`,
          title: 'Syntax: Inline Suppressions',
          caption: 'Scoped to specific rule name and line number with mandatory justification.',
        },
        {
          type: 'callout',
          variant: 'important',
          title: 'Scoping & Line Targeting',
          text: 'An inline pragma targets either the line on which it appears, or the immediately following line (`line + 1`). This allows developers to place the pragma cleanly on its own comment line above the offending import statement.',
        },
      ],
    },
  ],
};
