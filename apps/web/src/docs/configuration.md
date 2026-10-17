# Configuration Guide

Archon uses a declarative JSON schema defined in `archon.config.json` at your repository root. This guide provides an exhaustive reference for configuring layer match patterns, directional rules, public API facades, and inline bypass directives.

---

## Schema Overview

Add `$schema` to your configuration file to enable real-time validation and autocompletion in VS Code, Cursor, and JetBrains editors:

```json
{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": "1.0",
  "layers": [
    {
      "name": "domain",
      "match": "src/domain/**",
      "description": "Core business entities and domain logic"
    },
    {
      "name": "application",
      "match": ["src/application/**", "src/use-cases/**"],
      "description": "Orchestration, commands, queries, and ports"
    },
    {
      "name": "infrastructure",
      "match": "src/infrastructure/**",
      "facade": "src/infrastructure/index.ts",
      "description": "Database adapters, external APIs, and persistence"
    },
    {
      "name": "presentation",
      "match": ["src/presentation/**", "src/controllers/**"],
      "description": "HTTP handlers, GraphQL resolvers, and UI components"
    }
  ],
  "rules": [
    {
      "from": "domain",
      "deny": ["application", "infrastructure", "presentation"],
      "description": "Domain entities must remain pure and free from outward dependencies"
    },
    {
      "from": "application",
      "deny": ["infrastructure", "presentation"],
      "description": "Application services depend only on domain interfaces"
    },
    {
      "from": "infrastructure",
      "deny": ["presentation"],
      "description": "Infrastructure must never depend on UI or presentation controllers"
    }
  ],
  "ignore": [
    "**/node_modules/**",
    "**/dist/**",
    "**/*.test.ts",
    "**/*.spec.ts",
    "**/__mocks__/**"
  ],
  "baseline": "archon.todo.json",
  "settings": {
    "allow_cycles": false,
    "strict": true,
    "incremental_cache": true
  }
}
```

---

## Layer Definitions (`layers`)

The `layers` array establishes the structural boundaries of your project. Each layer entry supports the following properties:

| Property | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `name` | `string` | **Yes** | Unique identifier for the layer (e.g. `domain`, `infra`). |
| `match` | `string \| string[]` | **Yes** | Glob pattern or array of globs matching source files. |
| `facade` | `string` | No | Optional public entrypoint file (e.g. `index.ts`). External layers can only import from this facade. |
| `description` | `string` | No | Human-readable explanation displayed in diagnostics and diagrams. |

### Glob Pattern Rules

1. **Deterministic Precedence:** If a file matches multiple layer globs, it is assigned to the **first** layer declared in the `layers` array.
2. **Recursive Matching (`**`):** `src/domain/**` matches any file under `src/domain/` at any nesting depth.
3. **Negation (`!`):** Prefix a glob with `!` to exclude specific paths from a layer:
   ```json
   {
     "name": "domain",
     "match": ["src/domain/**", "!src/domain/**/*.mock.ts"]
   }
   ```

---

## Boundary Rules (`rules`)

The `rules` array enforces architectural directional flow. Each rule defines constraints originating from a `from` layer:

### Deny Rules
Specifies target layers that the source layer is forbidden from importing:
```json
{
  "from": "domain",
  "deny": ["infrastructure", "presentation"]
}
```
If a file in `domain` imports any module belonging to `infrastructure` or `presentation`, Archon reports a boundary violation:
```
[ERROR] ArchonBoundaryViolation: Layer 'domain' is forbidden from importing layer 'infrastructure'
  --> src/domain/user.ts:4:1
   |
 4 | import { PostgresConnection } from '../infrastructure/db';
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

### Allow (Whitelist) Rules
When `allow` is provided instead of `deny`, Archon treats the layer as strictly whitelist-only. Imports into any layer not explicitly listed in `allow` are treated as violations:
```json
{
  "from": "presentation",
  "allow": ["application", "domain"]
}
```

> [!IMPORTANT]
> A rule cannot contain both `deny` and `allow` for the same `from` declaration. Choose either a blacklist or whitelist model for each layer.

---

## Public API & Facade Enforcement

To prevent encapsulation leaks, Archon allows designating a `facade` for any layer:

```json
{
  "name": "infrastructure",
  "match": "src/infrastructure/**",
  "facade": "src/infrastructure/index.ts"
}
```

When an external layer imports from `infrastructure`, it is permitted to import only from `src/infrastructure/index.ts`. Deep imports into internal files (e.g. `import { db } from '../infrastructure/internal/pool.ts'`) trigger a `FacadeViolation`.

---

## Inline Directives & Scoped Pragmas

For legitimate exceptions or pragmatic legacy migration, Archon provides inline pragma comments.

### 1. Layer Ignore Pragma
Bypass a boundary violation for the immediately following import statement:

```typescript
// archon:ignore infrastructure
import { LegacyDatabaseAdapter } from '../infrastructure/legacyDb';
```

### 2. Cycle Bypass Pragma
Acknowledge and bypass a circular dependency on an intentional mutual coupling:

```typescript
// archon:allow-cycle
import { CircularReference } from './parent';
```

### 3. Multi-Line Scoped Block
Bypass all architectural checks across a block of imports:

```typescript
/* archon:ignore-start */
import { DeepAdapterA } from '../infrastructure/adapterA';
import { DeepAdapterB } from '../infrastructure/adapterB';
/* archon:ignore-end */
```

> [!TIP]
> All inline bypass directives are recorded in SARIF 2.1.0 output as `suppressedRules`, giving engineering leads clear visibility into architectural exemptions during code review.
