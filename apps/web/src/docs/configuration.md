# Configuration Guide

Archon reads a declarative configuration file (`archon.config.json`, `archon.config.yaml`, or `archon.config.yml`) matching the `ArchonConfig` schema defined in `crates/archon-core/src/config/schema.rs`.

---

## Complete Schema Example

```json
{
  "version": "1",
  "root": ".",
  "ignore": [
    "**/node_modules/**",
    "**/target/**",
    "**/dist/**",
    "**/.git/**",
    "**/vendor/**",
    "**/__pycache__/**",
    "**/.venv/**"
  ],
  "layers": [
    {
      "name": "domain",
      "patterns": ["src/domain/**"],
      "description": "Core business entities and domain logic"
    },
    {
      "name": "application",
      "patterns": ["src/application/**", "src/use-cases/**"],
      "description": "Orchestration, commands, queries, and ports",
      "allowed_dependencies": ["domain"]
    },
    {
      "name": "infrastructure",
      "patterns": ["src/infrastructure/**"],
      "facade": "src/infrastructure/index.ts",
      "description": "Database adapters, external APIs, and persistence"
    },
    {
      "name": "presentation",
      "patterns": ["src/presentation/**", "src/controllers/**"],
      "description": "HTTP handlers, resolvers, and UI components"
    }
  ],
  "rules": [
    {
      "name": "domain-isolation",
      "from": "domain",
      "deny": ["application", "infrastructure", "presentation"],
      "severity": "error",
      "message": "Domain entities must remain free from outward dependencies"
    },
    {
      "name": "application-isolation",
      "from": "application",
      "deny": ["infrastructure", "presentation"],
      "severity": "error",
      "message": "Application services depend only on domain interfaces"
    },
    {
      "name": "infrastructure-boundaries",
      "from": "infrastructure",
      "deny": ["presentation"],
      "severity": "warn",
      "message": "Infrastructure should not depend on UI or presentation controllers"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "max_depth": null,
    "ignore_type_only": false
  },
  "public_api": {
    "enabled": false,
    "severity": "error",
    "entry_points": [],
    "enforce_layer_facades": false
  },
  "baseline": {
    "enabled": false,
    "path": "archon.todo.json",
    "fail_on_untracked": true
  },
  "require_ignore_reason": false
}
```

---

## Root Configuration Fields

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `$schema` | `string` | omitted | Optional JSON Schema URI for editor validation. |
| `version` | `string` | `"1"` | Schema specification version. |
| `root` | `string` | `"."` | Root directory for path resolution. |
| `ignore` | `string[]` | common build/dep globs | Glob patterns excluded during scanning. |
| `layers` | `LayerDefinition[]` | `[]` | Architectural layer definitions. |
| `rules` | `RuleDefinition[]` | `[]` | Directional dependency boundary rules. |
| `cycles` | `CyclesConfig` | `{ enabled: true, severity: "error", ... }` | Circular dependency detection settings. |
| `public_api` | `PublicApiConfig` | `{ enabled: false, ... }` | Public API and facade enforcement settings. |
| `baseline` | `BaselineConfig` | `{ enabled: false, path: "archon.todo.json", fail_on_untracked: true }` | Legacy violation baseline tracking. |
| `require_ignore_reason` | `boolean` | `false` | Require an explicit justification on inline ignore pragmas. |

---

## Layer Definitions (`layers`)

| Property | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `name` | `string` | **Yes** | Unique identifier for the layer (e.g. `domain`, `infrastructure`). |
| `patterns` | `string[]` | No (default `[]`) | Glob patterns matching source files belonging to this layer. |
| `description` | `string` | No | Optional human-readable description. |
| `facade` | `string` | No | Optional explicit facade entry point (e.g. `src/domain/index.ts`). |
| `allowed_dependencies` | `string[]` | No | Optional whitelist of layers this layer may import. |
| `parent` | `string` | No | Optional parent layer for hierarchical architectures. |

---

## Boundary Rules (`rules`)

| Property | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `name` | `string` | No | Optional rule identifier shown in diagnostics and SARIF. |
| `from` | `string` | **Yes** | Source layer originating the dependency. |
| `allow` | `string[]` | No | Target layers explicitly permitted for `from`. |
| `deny` | `string[]` | No | Target layers explicitly forbidden for `from`. |
| `to` | `string` | No | Single target layer (paired with `mode`). |
| `mode` | `"allow" \| "deny"` | No | Enforcement mode when `to` is specified. |
| `severity` | `"error" \| "warn" \| "info" \| "off"` | No (`"error"`) | Diagnostic severity level. |
| `message` | `string` | No | Optional custom diagnostic message. |

### Deny Example
```json
{
  "name": "domain-no-infra",
  "from": "domain",
  "deny": ["infrastructure", "presentation"],
  "severity": "error",
  "message": "Domain must not import infrastructure or presentation"
}
```

### Allow (Whitelist) Example
```json
{
  "name": "presentation-allowlist",
  "from": "presentation",
  "allow": ["application", "domain"],
  "severity": "error"
}
```

---

## Circular Dependencies (`cycles`)

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | `boolean` | `true` | Enable or disable circular dependency detection. |
| `severity` | `"error" \| "warn" \| "info" \| "off"` | `"error"` | Diagnostic severity for detected cycles. |
| `max_depth` | `number \| null` | `null` | Maximum cycle search depth (`null` means unbounded). |
| `ignore_type_only` | `boolean` | `false` | Ignore cycles formed solely by type-only imports. |

---

## Public API & Facade Enforcement (`public_api`)

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | `boolean` | `false` | Enable public API visibility enforcement. |
| `severity` | `"error" \| "warn" \| "info" \| "off"` | `"error"` | Diagnostic severity for visibility violations. |
| `entry_points` | `string[]` | `[]` | Public surface entry point paths. |
| `enforce_layer_facades` | `boolean` | `false` | Enforce cross-layer imports through designated `facade` entry points. |

---

## Baseline Tracking (`baseline`)

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | `boolean` | `false` | Enable baseline violation tracking. |
| `path` | `string` | `"archon.todo.json"` | Path to the baseline snapshot JSON file. |
| `fail_on_untracked` | `boolean` | `true` | Fail checks when new untracked violations appear. |

---

## Inline Suppression Pragmas

Archon supports scoped comment directives in source files (both hyphenated `archon-ignore-*` and underscore `archon_ignore_*` forms):

- **`archon-ignore-line`** (or `archon-ignore`): Suppresses matching violations on the **same line**.
- **`archon-ignore-next-line`**: Suppresses matching violations on the **immediately following line**.
- **`archon-ignore-file`**: Suppresses matching violations across the **entire file**.

### Examples

```typescript
// archon-ignore-next-line domain-isolation: legacy adapter migration (#412)
import { LegacyDatabaseAdapter } from '../infrastructure/legacyDb';

import { OtherLegacy } from '../infrastructure/other'; // archon-ignore-line domain-isolation -- temporary bridge
```

File-level suppression scoped to a single rule:

```typescript
// archon-ignore-file cycles: intentional mutual registry
```

> [!TIP]
> Set `"require_ignore_reason": true` in `archon.config.json` to reject inline pragmas that omit an explicit justification reason.
