# Architectural Presets & Design Patterns

Copy any of these valid `archon.config.json` configurations (matching `archon-core::config::schema`) directly into your repository root.

---

## Clean Architecture Preset

Isolates high-level domain policies from application orchestration, infrastructure adapters, and presentation/UI layers.

### Layer Hierarchy
```text
Presentation / UI ───► Application ───► Domain ◄─── Infrastructure
```

### Ready-to-Copy Configuration
```json
{
  "version": "1",
  "layers": [
    { "name": "domain", "patterns": ["**/domain/**", "domain/**"] },
    { "name": "application", "patterns": ["**/application/**", "application/**"] },
    { "name": "infrastructure", "patterns": ["**/infrastructure/**", "infrastructure/**"] },
    { "name": "ui", "patterns": ["**/ui/**", "ui/**"] }
  ],
  "rules": [
    {
      "name": "domain-isolation",
      "from": "domain",
      "deny": ["application", "infrastructure", "ui"],
      "severity": "error",
      "message": "Domain layer must not depend on application, infrastructure, or UI layers"
    },
    {
      "name": "application-isolation",
      "from": "application",
      "deny": ["infrastructure", "ui"],
      "severity": "error",
      "message": "Application layer must not depend directly on concrete infrastructure or UI"
    },
    {
      "name": "infrastructure-boundaries",
      "from": "infrastructure",
      "deny": ["ui"],
      "severity": "warn",
      "message": "Infrastructure should not depend on UI layer"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "max_depth": 10,
    "ignore_type_only": false
  }
}
```

---

## 2. Hexagonal Architecture (Ports & Adapters)

Decouples the core domain and port interfaces from concrete driving and driven adapters.

### Layer Hierarchy
```text
Adapters ──► Ports ──► Core Domain
```

### Ready-to-Copy Configuration
```json
{
  "version": "1",
  "layers": [
    { "name": "core", "patterns": ["**/core/**", "core/**"] },
    { "name": "ports", "patterns": ["**/ports/**", "ports/**"] },
    { "name": "adapters", "patterns": ["**/adapters/**", "adapters/**"] }
  ],
  "rules": [
    {
      "name": "core-isolation",
      "from": "core",
      "deny": ["adapters"],
      "severity": "error",
      "message": "Hexagonal core domain logic cannot import infrastructure adapters"
    },
    {
      "name": "ports-isolation",
      "from": "ports",
      "deny": ["adapters"],
      "severity": "error",
      "message": "Ports interfaces must remain decoupled from concrete driver/driven adapters"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "max_depth": 10,
    "ignore_type_only": false
  }
}
```

---

## 3. Domain-Driven Design (DDD) Bounded Contexts

Prevents direct cross-context imports between bounded contexts while allowing shared primitives in `shared`.

### Ready-to-Copy Configuration
```json
{
  "version": "1",
  "layers": [
    { "name": "shared", "patterns": ["**/shared/**", "shared/**"] },
    { "name": "billing", "patterns": ["**/billing/**", "billing/**"] },
    { "name": "orders", "patterns": ["**/orders/**", "orders/**"] }
  ],
  "rules": [
    {
      "name": "billing-context-boundary",
      "from": "billing",
      "deny": ["orders"],
      "severity": "error",
      "message": "Billing bounded context must not directly import internals from Orders context"
    },
    {
      "name": "orders-context-boundary",
      "from": "orders",
      "deny": ["billing"],
      "severity": "warn",
      "message": "Orders bounded context should integrate with Billing via events or shared kernel"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "max_depth": 10,
    "ignore_type_only": false
  }
}
```

---

## 4. Feature-Sliced Design (FSD)

Structures frontend applications into strict hierarchical layers where lower layers cannot import from higher layers.

### Layer Hierarchy (Top to Bottom)
1. **app**
2. **pages**
3. **widgets**
4. **features**
5. **entities**
6. **shared**

### Ready-to-Copy Configuration
```json
{
  "version": "1",
  "layers": [
    { "name": "app", "patterns": ["src/app/**"] },
    { "name": "pages", "patterns": ["src/pages/**"] },
    { "name": "widgets", "patterns": ["src/widgets/**"] },
    { "name": "features", "patterns": ["src/features/**"] },
    { "name": "entities", "patterns": ["src/entities/**"] },
    { "name": "shared", "patterns": ["src/shared/**"] }
  ],
  "rules": [
    { "name": "pages-boundary", "from": "pages", "deny": ["app"], "severity": "error" },
    { "name": "widgets-boundary", "from": "widgets", "deny": ["app", "pages"], "severity": "error" },
    { "name": "features-boundary", "from": "features", "deny": ["app", "pages", "widgets"], "severity": "error" },
    { "name": "entities-boundary", "from": "entities", "deny": ["app", "pages", "widgets", "features"], "severity": "error" },
    { "name": "shared-boundary", "from": "shared", "deny": ["app", "pages", "widgets", "features", "entities"], "severity": "error" }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "ignore_type_only": false
  }
}
```

> [!TIP]
> Experiment with these presets in the interactive browser Playground (powered by a client-side TypeScript simulation engine).
