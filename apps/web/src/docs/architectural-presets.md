# Architectural Presets & Design Patterns

Archon ships with built-in presets for industry-standard architectural paradigms. Use these presets to kickstart new projects or standardize boundaries across polyglot microservices.

---

## Clean Architecture Preset

Clean Architecture (also known as Onion or Hexagonal-Clean) isolates high-level business policies from low-level delivery mechanisms and persistence drivers.

### Layer Hierarchy
Dependencies must point inward toward the core domain:
```
Presentation / UI ───► Application ───► Domain ◄─── Infrastructure
```

### Directory Structure
```
src/
├── domain/            # Entities, value objects, domain interfaces
├── application/       # Use-cases, command handlers, DTOs
├── infrastructure/    # DB repositories, external clients, Kafka
└── presentation/      # REST API, GraphQL, Web UI controllers
```

### Ready-to-Copy Configuration
```json
{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": "1.0",
  "layers": [
    { "name": "domain", "match": "**/domain/**" },
    { "name": "application", "match": "**/application/**" },
    { "name": "infrastructure", "match": "**/infrastructure/**" },
    { "name": "presentation", "match": ["**/presentation/**", "**/controllers/**", "**/ui/**"] }
  ],
  "rules": [
    { "from": "domain", "deny": ["application", "infrastructure", "presentation"] },
    { "from": "application", "deny": ["infrastructure", "presentation"] },
    { "from": "infrastructure", "deny": ["presentation"] }
  ]
}
```

---

## 2. Hexagonal Architecture (Ports & Adapters)

Alistair Cockburn's Hexagonal pattern decouples the core domain application from external technologies via explicit Inbound (Driving) and Outbound (Driven) Ports.

### Layer Hierarchy
```
Adapters (Driving) ──► Ports (Inbound) ──► Domain Core ◄── Ports (Outbound) ◄── Adapters (Driven)
```

### Directory Structure
```
src/
├── core/
│   ├── domain/        # Pure domain entities and aggregates
│   └── ports/         # Primary (inbound) and secondary (outbound) interfaces
└── adapters/
    ├── driving/       # HTTP controllers, CLI commands, queue consumers
    └── driven/        # SQL adapters, Stripe client, AWS S3 buckets
```

### Ready-to-Copy Configuration
```json
{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": "1.0",
  "layers": [
    { "name": "domain", "match": "**/core/domain/**" },
    { "name": "ports", "match": "**/core/ports/**" },
    { "name": "driving-adapters", "match": "**/adapters/driving/**" },
    { "name": "driven-adapters", "match": "**/adapters/driven/**" }
  ],
  "rules": [
    { "from": "domain", "deny": ["ports", "driving-adapters", "driven-adapters"] },
    { "from": "ports", "deny": ["driving-adapters", "driven-adapters"] },
    { "from": "driven-adapters", "deny": ["driving-adapters"] }
  ]
}
```

---

## 3. Domain-Driven Design (DDD) Bounded Contexts

Large enterprise systems divide domains into explicit Bounded Contexts. Cross-context communication is guarded by a Shared Kernel or Anti-Corruption Layer (ACL).

### Boundary Principles
- Distinct contexts (e.g. `orders`, `billing`, `inventory`) cannot import each other's internal entities directly.
- Common models reside in `shared-kernel`.
- Cross-context workflows must route through public facade services or events.

### Directory Structure
```
src/
├── contexts/
│   ├── orders/        # Orders bounded context
│   ├── billing/       # Billing bounded context
│   └── inventory/     # Inventory bounded context
└── shared/
    └── kernel/        # Shared value objects, events, primitives
```

### Ready-to-Copy Configuration
```json
{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": "1.0",
  "layers": [
    { "name": "shared-kernel", "match": "**/shared/kernel/**" },
    { "name": "orders-context", "match": "**/contexts/orders/**", "facade": "**/contexts/orders/index.ts" },
    { "name": "billing-context", "match": "**/contexts/billing/**", "facade": "**/contexts/billing/index.ts" },
    { "name": "inventory-context", "match": "**/contexts/inventory/**", "facade": "**/contexts/inventory/index.ts" }
  ],
  "rules": [
    { "from": "shared-kernel", "deny": ["orders-context", "billing-context", "inventory-context"] },
    { "from": "billing-context", "deny": ["orders-context", "inventory-context"] },
    { "from": "inventory-context", "deny": ["orders-context", "billing-context"] }
  ]
}
```

---

## 4. Feature-Sliced Design (FSD)

Feature-Sliced Design is an architectural methodology tailored for scalable frontend and web applications. It structures projects into strict hierarchical layers where higher layers may only import from lower layers.

### Layer Hierarchy (Top to Bottom)
1. **app:** Routing, global providers, and app shell.
2. **pages:** Full page views composed of widgets.
3. **widgets:** Complex standalone UI assemblies (e.g. Navigation Header, Post Feed).
4. **features:** User interactions that bring business value (e.g. `auth-by-email`, `like-post`).
5. **entities:** Business entities with state (e.g. `user`, `product`, `order`).
6. **shared:** Reusable UI components, utilities, and API client adapters.

### Ready-to-Copy Configuration
```json
{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": "1.0",
  "layers": [
    { "name": "app", "match": "src/app/**" },
    { "name": "pages", "match": "src/pages/**" },
    { "name": "widgets", "match": "src/widgets/**" },
    { "name": "features", "match": "src/features/**" },
    { "name": "entities", "match": "src/entities/**" },
    { "name": "shared", "match": "src/shared/**" }
  ],
  "rules": [
    { "from": "pages", "deny": ["app"] },
    { "from": "widgets", "deny": ["app", "pages"] },
    { "from": "features", "deny": ["app", "pages", "widgets"] },
    { "from": "entities", "deny": ["app", "pages", "widgets", "features"] },
    { "from": "shared", "deny": ["app", "pages", "widgets", "features", "entities"] }
  ]
}
```

> [!TIP]
> You can test each of these presets interactively in the **In-Browser WASM Playground** with real-time graph visualization and 1-click remediation.
