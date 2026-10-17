import { DocArticle } from './types';

export const presetsDoc: DocArticle = {
  id: 'presets',
  title: 'Architectural Presets',
  category: 'Architecture',
  categoryOrder: 3,
  description:
    'Production-ready architectural blueprints for Clean Architecture, Hexagonal / Ports & Adapters, Domain-Driven Bounded Contexts, and Feature-Sliced Design.',
  readTime: '6 min read',
  keywords: [
    'presets',
    'architectural presets',
    'clean architecture',
    'hexagonal',
    'ports and adapters',
    'ddd',
    'bounded contexts',
    'feature-sliced design',
    'fsd',
    'onion',
    'blueprints',
    'templates',
  ],
  previous: { id: 'configuration', title: 'Configuration Reference' },
  next: { id: 'cli-reference', title: 'CLI Command Reference' },
  sections: [
    {
      id: 'clean-architecture',
      title: 'Preset 1: Clean Architecture (Uncle Bob)',
      description: 'The canonical concentric architecture where dependencies point strictly inward toward business domain rules.',
      blocks: [
        {
          type: 'paragraph',
          text: 'In Clean Architecture, business entities and enterprise rules remain completely decoupled from database mechanics, UI frameworks, or HTTP servers. Outer circles encapsulate implementation details; inner circles encapsulate abstract policies.',
        },
        {
          type: 'list',
          items: [
            '**Domain (`**/domain/**`):** Pure enterprise entities, business invariants, and domain events. Zero external dependencies.',
            '**Application (`**/application/**`):** Use cases, service orchestrators, input/output boundary interfaces, and DTOs. Can only import from Domain.',
            '**Infrastructure (`**/infrastructure/**`):** Database repositories, external third-party SDKs, file storage, and message queues. Implements interfaces defined in Domain/Application.',
            '**Presentation / UI (`**/presentation/**`):** Web controllers, GraphQL resolvers, CLI commands, and React/Vue user interfaces.',
          ],
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": 1,
  "layers": [
    { "name": "domain", "match": "**/domain/**", "description": "Core entities and business rules" },
    { "name": "application", "match": "**/application/**", "description": "Application use cases and DTOs" },
    { "name": "infrastructure", "match": "**/infrastructure/**", "description": "Persistence and external adapters" },
    { "name": "presentation", "match": "**/presentation/**", "description": "UI, REST controllers, and CLI views" }
  ],
  "rules": [
    { "from": "domain", "deny": ["application", "infrastructure", "presentation"], "severity": "error" },
    { "from": "application", "deny": ["infrastructure", "presentation"], "severity": "error" },
    { "from": "infrastructure", "deny": ["presentation"], "severity": "error" }
  ],
  "cycles": { "allow": false, "severity": "error" }
}`,
          title: 'archon.config.json — Clean Architecture',
          caption: 'Ready-to-copy Clean Architecture preset enforcing inward dependency flow.',
        },
      ],
    },
    {
      id: 'hexagonal-architecture',
      title: 'Preset 2: Hexagonal / Ports & Adapters (Alistair Cockburn)',
      description: 'Isolate core business logic behind inbound (driving) and outbound (driven) ports.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Hexagonal Architecture decouples the application core from external technology. Inside the hexagon sits pure application logic and interfaces (ports). Outside the hexagon sit adapters that translate external protocols (HTTP, gRPC, CLI) into port invocations, or translate outbound port calls into database queries or message queue dispatches.',
        },
        {
          type: 'list',
          items: [
            '**Core Domain (`**/core/**`):** Contains pure entities, services, and port interfaces. Cannot depend on any adapters or driver code.',
            '**Driving Ports / Inbound Adapters (`**/adapters/inbound/**`):** Controllers, consumers, webhooks, and CLI triggers that invoke the core domain.',
            '**Driven Ports / Outbound Adapters (`**/adapters/outbound/**`):** SQL repositories, Redis caches, and third-party API clients implementing core domain port interfaces.',
          ],
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": 1,
  "layers": [
    { "name": "core", "match": "**/core/**", "description": "Application domain core and port definitions" },
    { "name": "inbound", "match": "**/adapters/inbound/**", "description": "Driving adapters (HTTP, CLI, WebSockets)" },
    { "name": "outbound", "match": "**/adapters/outbound/**", "description": "Driven adapters (Postgres, S3, Stripe)" }
  ],
  "rules": [
    { "from": "core", "deny": ["inbound", "outbound"], "severity": "error", "message": "Hexagonal core cannot depend on adapter implementations." },
    { "from": "outbound", "deny": ["inbound"], "severity": "error", "message": "Outbound persistence adapters cannot depend on inbound controllers." }
  ],
  "cycles": { "allow": false, "severity": "error" }
}`,
          title: 'archon.config.json — Hexagonal Architecture',
          caption: 'Ready-to-copy Hexagonal preset enforcing isolation of the core hexagon.',
        },
      ],
    },
    {
      id: 'ddd-bounded-contexts',
      title: 'Preset 3: Domain-Driven Design (DDD) Bounded Contexts',
      description: 'Strict horizontal isolation between autonomous business subdomains with shared kernel contracts.',
      blocks: [
        {
          type: 'paragraph',
          text: 'In large polyglot monorepos and modular monoliths, modules often erode because developers cross bounded contexts directly without going through published language contracts. This preset enforces strict horizontal boundaries between business contexts (e.g. `billing`, `identity`, `catalog`).',
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": 1,
  "layers": [
    { "name": "shared-kernel", "match": "**/packages/shared-kernel/**", "description": "Shared value objects, events, and utilities" },
    { "name": "billing-context", "match": "**/contexts/billing/**", "public_api": "**/contexts/billing/api.ts" },
    { "name": "identity-context", "match": "**/contexts/identity/**", "public_api": "**/contexts/identity/api.ts" },
    { "name": "catalog-context", "match": "**/contexts/catalog/**", "public_api": "**/contexts/catalog/api.ts" }
  ],
  "rules": [
    { "from": "shared-kernel", "deny": ["billing-context", "identity-context", "catalog-context"], "severity": "error" },
    { "from": "billing-context", "deny": ["identity-context", "catalog-context"], "severity": "error", "message": "Cross-context direct imports are forbidden; use public events or shared-kernel." },
    { "from": "identity-context", "deny": ["billing-context", "catalog-context"], "severity": "error" },
    { "from": "catalog-context", "deny": ["billing-context", "identity-context"], "severity": "error" }
  ],
  "cycles": { "allow": false, "severity": "error" }
}`,
          title: 'archon.config.json — DDD Bounded Contexts',
          caption: 'Ready-to-copy DDD Bounded Contexts preset enforcing complete context autonomy.',
        },
      ],
    },
    {
      id: 'feature-sliced-design',
      title: 'Preset 4: Feature-Sliced Design (FSD)',
      description: 'The premier architectural methodology for modern frontend web applications and monorepos.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Feature-Sliced Design organizes frontend codebases into hierarchical slices with standardized responsibilities. An upper layer can import from any lower layer, but lower layers can NEVER import from upper layers, and sibling slices on the same level cannot import each other without shared facades.',
        },
        {
          type: 'list',
          items: [
            '**app:** App setup, routing providers, global stylesheets.',
            '**pages:** Complete routable views (Landing, Dashboard, Settings).',
            '**widgets:** Composite UI blocks combining features and entities (Sidebar, Feed, Navbar).',
            '**features:** User interactions that bring business value (AuthByEmail, SendMoney, FilterProducts).',
            '**entities:** Business entities (User, Product, Order) with their state and UI cards.',
            '**shared:** Reusable UI components, API clients, helpers, and design tokens.',
          ],
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "$schema": "https://archon.dev/schema.v1.json",
  "version": 1,
  "layers": [
    { "name": "app", "match": "src/app/**" },
    { "name": "pages", "match": "src/pages/**" },
    { "name": "widgets", "match": "src/widgets/**" },
    { "name": "features", "match": "src/features/**" },
    { "name": "entities", "match": "src/entities/**" },
    { "name": "shared", "match": "src/shared/**" }
  ],
  "rules": [
    { "from": "shared", "deny": ["entities", "features", "widgets", "pages", "app"], "severity": "error" },
    { "from": "entities", "deny": ["features", "widgets", "pages", "app"], "severity": "error" },
    { "from": "features", "deny": ["widgets", "pages", "app"], "severity": "error" },
    { "from": "widgets", "deny": ["pages", "app"], "severity": "error" },
    { "from": "pages", "deny": ["app"], "severity": "error" }
  ],
  "cycles": { "allow": false, "severity": "error" }
}`,
          title: 'archon.config.json — Feature-Sliced Design',
          caption: 'Ready-to-copy Feature-Sliced Design configuration enforcing strict downward dependencies.',
        },
      ],
    },
  ],
};
