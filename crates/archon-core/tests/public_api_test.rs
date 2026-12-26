//! Comprehensive test suite for Public API & Facade Visibility Enforcement (v0.2.3).
//!
//! Verifies:
//! - TypeScript barrel files (`index.ts`, `internal/`).
//! - Python `__all__` export lists, `__init__.py` layouts, and private modules (`_*.py`).
//! - Go unexported identifiers and conventional `internal/` package boundaries.
//! - Rust `lib.rs` facades and visibility modifiers (`Visibility::Private`, `Visibility::Internal`, `Visibility::Public`).
//! - Global entry points (`public_api.entry_points`) in monorepos.
//! - RuleEngine combined evaluation, severity levels (`Error`, `Warn`, `Info`, `Off`), and summary statistics.

use archon_core::config::{
    ArchonConfig, LayerDefinition, PublicApiConfig, RuleDefinition, RuleSeverity,
};
use archon_core::graph::edge::GraphEdge;
use archon_core::graph::node::{GraphNode, GraphNodeKind};
use archon_core::graph::CodeGraph;
use archon_core::rules::{PublicApiChecker, RuleEngine};
use archon_core::types::entity::Visibility;
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

// =============================================================================
// 1. TypeScript Barrel Files & Layer Facade Enforcement
// =============================================================================

#[test]
fn test_typescript_barrel_and_facade_enforcement() {
    let layers = vec![
        LayerDefinition::new("core", vec!["packages/core/**".to_string()])
            .with_facade("packages/core/src/index.ts"),
        LayerDefinition::new("app", vec!["packages/app/**".to_string()]),
    ];

    let rules = vec![RuleDefinition::allow("app", vec!["core".to_string()])];

    let config = ArchonConfig {
        layers,
        rules,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");
    let mut graph = CodeGraph::new();

    // Register nodes
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/index.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/internal/crypto.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/service.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/app/src/main.ts"));

    // Case 1a: Intra-layer call (core/service.ts -> core/internal/crypto.ts) -> MUST BE PERMITTED
    graph
        .add_edge(
            "packages/core/src/service.ts",
            "packages/core/src/internal/crypto.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Case 1b: External call via public facade (app/main.ts -> core/src/index.ts) -> MUST BE PERMITTED
    graph
        .add_edge(
            "packages/app/src/main.ts",
            "packages/core/src/index.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert!(
        violations.is_empty(),
        "Valid facade import and intra-layer calls must produce zero violations, found: {:?}",
        violations
    );

    // Case 1c: Illegal deep import from external layer (app/main.ts -> core/internal/crypto.ts)
    let call_span = Span::new(Position::new(12, 1, 240), Position::new(12, 55, 294));
    let bad_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(call_span);
    graph
        .add_edge(
            "packages/app/src/main.ts",
            "packages/core/src/internal/crypto.ts",
            bad_edge,
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 1);

    let v = &violations[0];
    assert_eq!(v.severity(), RuleSeverity::Error);
    assert_eq!(v.file_path(), "packages/app/src/main.ts");
    assert_eq!(v.line(), Some(12));
    assert_eq!(v.column(), Some(1));

    let api_violation = v.as_public_api().expect("Must be a PublicApiViolation");
    assert_eq!(
        api_violation.to_file.as_deref(),
        Some("packages/core/src/internal/crypto.ts")
    );
    assert_eq!(api_violation.from_package.as_deref(), Some("app"));
    assert_eq!(api_violation.to_package.as_deref(), Some("core"));
    assert_eq!(
        api_violation.expected_facade.as_deref(),
        Some("packages/core/src/index.ts")
    );
    assert!(api_violation
        .message
        .contains("violates layer facade policy"));
}

// =============================================================================
// 2. Python __all__ Export List & Private Module Conventions
// =============================================================================

#[test]
fn test_python_init_and_all_export_enforcement() {
    let layers = vec![
        LayerDefinition::new("auth", vec!["services/auth/**".to_string()])
            .with_facade("services/auth/__init__.py"),
        LayerDefinition::new("api", vec!["services/api/**".to_string()]),
    ];

    let rules = vec![RuleDefinition::allow("api", vec!["auth".to_string()])];

    let config = ArchonConfig {
        layers,
        rules,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        ..Default::default()
    };

    let mut engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");

    // Register explicit export list for services/auth/__init__.py (mimicking __all__)
    engine
        .checker_mut()
        .register_exported_symbols("services/auth/__init__.py", vec!["login", "User"]);

    let mut graph = CodeGraph::new();

    // Register file nodes
    graph.add_or_get_node(GraphNode::file_node("services/auth/__init__.py"));
    graph.add_or_get_node(GraphNode::file_node("services/auth/_internal_hasher.py"));
    graph.add_or_get_node(GraphNode::file_node("services/auth/models.py"));
    graph.add_or_get_node(GraphNode::file_node("services/api/routes.py"));

    // Register symbol nodes
    let login_sym = GraphNode::new(
        "services/auth/__init__.py::login",
        GraphNodeKind::Function,
        "login",
    )
    .with_file_path("services/auth/__init__.py")
    .with_visibility(Visibility::Public);
    graph.add_or_get_node(login_sym);

    let raw_hasher_sym = GraphNode::new(
        "services/auth/__init__.py::_raw_token",
        GraphNodeKind::Function,
        "_raw_token",
    )
    .with_file_path("services/auth/__init__.py")
    .with_visibility(Visibility::Internal);
    graph.add_or_get_node(raw_hasher_sym);

    // Intra-package access (models.py -> _internal_hasher.py) -> PERMITTED
    graph
        .add_edge(
            "services/auth/models.py",
            "services/auth/_internal_hasher.py",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // External access through public facade (routes.py -> services/auth/__init__.py) -> PERMITTED
    graph
        .add_edge(
            "services/api/routes.py",
            "services/auth/__init__.py",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // External access to exported symbol (routes.py -> login) -> PERMITTED
    graph
        .add_edge(
            "services/api/routes.py",
            "services/auth/__init__.py::login",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let clean_violations = engine.evaluate(&graph);
    assert!(
        clean_violations.is_empty(),
        "Intra-package and exported symbol imports must be clean, found: {:?}",
        clean_violations
    );

    // Violation 2a: External caller directly imports private module `_internal_hasher.py`
    let call_span = Span::new(Position::new(5, 1, 100), Position::new(5, 45, 144));
    graph
        .add_edge(
            "services/api/routes.py",
            "services/auth/_internal_hasher.py",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(call_span),
        )
        .unwrap();

    // Violation 2b: External caller imports unexported symbol `_raw_token` (not in __all__)
    let sym_call_span = Span::new(Position::new(8, 1, 180), Position::new(8, 35, 214));
    graph
        .add_edge(
            "services/api/routes.py",
            "services/auth/__init__.py::_raw_token",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(sym_call_span),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 2);

    let v_mod = violations
        .iter()
        .find(|v| v.message().contains("facade policy") || v.message().contains("private Python"))
        .expect("Private module violation must be caught");
    assert_eq!(v_mod.line(), Some(5));

    let v_sym = violations
        .iter()
        .find(|v| v.message().contains("_raw_token") || v.message().contains("export list"))
        .expect("Unexported symbol violation must be caught");
    assert_eq!(v_sym.line(), Some(8));
}

// =============================================================================
// 3. Go Internal Packages & Unexported Identifiers
// =============================================================================

#[test]
fn test_go_internal_package_and_unexported_identifier() {
    let config = ArchonConfig {
        public_api: PublicApiConfig::default().with_enabled(true),
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");
    let mut graph = CodeGraph::new();

    // Files
    graph.add_or_get_node(GraphNode::file_node("pkg/auth/token.go"));
    graph.add_or_get_node(GraphNode::file_node("pkg/auth/session.go"));
    graph.add_or_get_node(GraphNode::file_node("pkg/auth/internal/secret.go"));
    graph.add_or_get_node(GraphNode::file_node("pkg/billing/invoice.go"));

    // Symbols
    let exported_fn = GraphNode::new(
        "pkg/auth/token.go::CreateToken",
        GraphNodeKind::Function,
        "CreateToken",
    )
    .with_file_path("pkg/auth/token.go");
    graph.add_or_get_node(exported_fn);

    let unexported_fn = GraphNode::new(
        "pkg/auth/token.go::generateKey",
        GraphNodeKind::Function,
        "generateKey",
    )
    .with_file_path("pkg/auth/token.go");
    graph.add_or_get_node(unexported_fn);

    // Allowed 3a: Intra-package import of internal package (pkg/auth/session.go -> pkg/auth/internal/secret.go)
    graph
        .add_edge(
            "pkg/auth/session.go",
            "pkg/auth/internal/secret.go",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Allowed 3b: External package accessing exported Go function (pkg/billing/invoice.go -> CreateToken)
    graph
        .add_edge(
            "pkg/billing/invoice.go",
            "pkg/auth/token.go::CreateToken",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let clean_violations = engine.evaluate(&graph);
    assert!(
        clean_violations.is_empty(),
        "Intra-package internal import and exported Go function call must be clean, found: {:?}",
        clean_violations
    );

    // Violation 3c: External package directly imports internal package (pkg/billing/invoice.go -> pkg/auth/internal/secret.go)
    let call_span = Span::new(Position::new(7, 2, 85), Position::new(7, 40, 123));
    graph
        .add_edge(
            "pkg/billing/invoice.go",
            "pkg/auth/internal/secret.go",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(call_span),
        )
        .unwrap();

    // Violation 3d: External package accesses unexported Go identifier `generateKey`
    let fn_call_span = Span::new(Position::new(15, 5, 230), Position::new(15, 25, 250));
    graph
        .add_edge(
            "pkg/billing/invoice.go",
            "pkg/auth/token.go::generateKey",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(fn_call_span),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 2);

    let v_internal = violations
        .iter()
        .find(|v| v.message().contains("internal module"))
        .expect("Go internal directory violation must be caught");
    assert_eq!(v_internal.line(), Some(7));
    assert!(v_internal.message().contains("pkg/auth"));

    let v_unexported = violations
        .iter()
        .find(|v| v.message().contains("unexported Go identifier"))
        .expect("Go unexported identifier violation must be caught");
    assert_eq!(v_unexported.line(), Some(15));
    assert!(v_unexported.message().contains("generateKey"));
}

// =============================================================================
// 4. Rust lib.rs Facade & Visibility Modifiers
// =============================================================================

#[test]
fn test_rust_lib_rs_facade_and_visibility_tiers() {
    let layers = vec![
        LayerDefinition::new("storage", vec!["crates/storage/**".to_string()])
            .with_facade("crates/storage/src/lib.rs"),
        LayerDefinition::new("server", vec!["crates/server/**".to_string()]),
    ];

    let rules = vec![RuleDefinition::allow("server", vec!["storage".to_string()])];

    let config = ArchonConfig {
        layers,
        rules,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");
    let mut graph = CodeGraph::new();

    // Files
    graph.add_or_get_node(GraphNode::file_node("crates/storage/src/lib.rs"));
    graph.add_or_get_node(GraphNode::file_node(
        "crates/storage/src/engine/raw_block.rs",
    ));
    graph.add_or_get_node(GraphNode::file_node("crates/storage/src/repo.rs"));
    graph.add_or_get_node(GraphNode::file_node("crates/server/src/main.rs"));

    // Entities with visibility tiers
    let pub_sym = GraphNode::new(
        "crates/storage/src/lib.rs::StorageEngine",
        GraphNodeKind::Type,
        "StorageEngine",
    )
    .with_file_path("crates/storage/src/lib.rs")
    .with_visibility(Visibility::Public);
    graph.add_or_get_node(pub_sym);

    let internal_sym = GraphNode::new(
        "crates/storage/src/lib.rs::BufferPool",
        GraphNodeKind::Type,
        "BufferPool",
    )
    .with_file_path("crates/storage/src/lib.rs")
    .with_visibility(Visibility::Internal);
    graph.add_or_get_node(internal_sym);

    let private_sym = GraphNode::new(
        "crates/storage/src/lib.rs::internal_lock",
        GraphNodeKind::Function,
        "internal_lock",
    )
    .with_file_path("crates/storage/src/lib.rs")
    .with_visibility(Visibility::Private);
    graph.add_or_get_node(private_sym);

    // Permitted 4a: Intra-crate import (repo.rs -> raw_block.rs)
    graph
        .add_edge(
            "crates/storage/src/repo.rs",
            "crates/storage/src/engine/raw_block.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Permitted 4b: External crate calls public facade file (main.rs -> lib.rs)
    graph
        .add_edge(
            "crates/server/src/main.rs",
            "crates/storage/src/lib.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Permitted 4c: External crate calls public symbol (main.rs -> StorageEngine)
    graph
        .add_edge(
            "crates/server/src/main.rs",
            "crates/storage/src/lib.rs::StorageEngine",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let clean = engine.evaluate(&graph);
    assert!(
        clean.is_empty(),
        "Permitted facade and intra-crate calls must produce 0 violations, found: {:?}",
        clean
    );

    // Violation 4d: External crate bypasses lib.rs facade by deep-importing internal module raw_block.rs
    let deep_call_span = Span::new(Position::new(10, 5, 200), Position::new(10, 48, 243));
    graph
        .add_edge(
            "crates/server/src/main.rs",
            "crates/storage/src/engine/raw_block.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(deep_call_span),
        )
        .unwrap();

    // Violation 4e: External crate calls Visibility::Internal (pub(crate)) symbol
    let internal_call_span = Span::new(Position::new(14, 5, 280), Position::new(14, 35, 310));
    graph
        .add_edge(
            "crates/server/src/main.rs",
            "crates/storage/src/lib.rs::BufferPool",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(internal_call_span),
        )
        .unwrap();

    // Violation 4f: External crate calls Visibility::Private symbol
    let private_call_span = Span::new(Position::new(18, 5, 360), Position::new(18, 35, 390));
    graph
        .add_edge(
            "crates/server/src/main.rs",
            "crates/storage/src/lib.rs::internal_lock",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(private_call_span),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 3);

    let v_facade = violations
        .iter()
        .find(|v| v.message().contains("layer facade policy"))
        .expect("Facade violation must be reported");
    assert_eq!(v_facade.line(), Some(10));

    let v_internal = violations
        .iter()
        .find(|v| v.message().contains("internal visibility"))
        .expect("Internal visibility violation must be reported");
    assert_eq!(v_internal.line(), Some(14));

    let v_private = violations
        .iter()
        .find(|v| v.message().contains("private visibility"))
        .expect("Private visibility violation must be reported");
    assert_eq!(v_private.line(), Some(18));
}

// =============================================================================
// 5. Global Entry Points in Multi-Package Monorepo
// =============================================================================

#[test]
fn test_global_entry_points_monorepo() {
    let config = ArchonConfig {
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_entry_points(vec!["packages/*/src/index.ts".to_string()]),
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");
    let mut graph = CodeGraph::new();

    // Packages
    graph.add_or_get_node(GraphNode::file_node("packages/pkg-a/src/index.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/pkg-a/src/internal/util.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/pkg-b/src/index.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/pkg-b/src/app.ts"));

    // Case 5a: Intra-package import (pkg-a/src/index.ts -> pkg-a/src/internal/util.ts) -> PERMITTED
    graph
        .add_edge(
            "packages/pkg-a/src/index.ts",
            "packages/pkg-a/src/internal/util.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Case 5b: Inter-package entry point import (pkg-b/src/app.ts -> pkg-a/src/index.ts) -> PERMITTED
    graph
        .add_edge(
            "packages/pkg-b/src/app.ts",
            "packages/pkg-a/src/index.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let clean = engine.evaluate(&graph);
    assert!(clean.is_empty(), "Entry point imports must be clean");

    // Case 5c: Inter-package deep import (pkg-b/src/app.ts -> pkg-a/src/internal/util.ts) -> VIOLATION
    let call_span = Span::new(Position::new(20, 1, 400), Position::new(20, 50, 449));
    graph
        .add_edge(
            "packages/pkg-b/src/app.ts",
            "packages/pkg-a/src/internal/util.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(call_span),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].file_path(), "packages/pkg-b/src/app.ts");
    assert_eq!(violations[0].line(), Some(20));
    assert!(
        violations[0]
            .message()
            .contains("via designated public entry point")
            || violations[0].message().contains("internal module")
    );
}

// =============================================================================
// 6. RuleEngine Combined Evaluation & Severity Configuration
// =============================================================================

#[test]
fn test_rule_engine_combined_evaluation_and_severity() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()])
            .with_facade("src/domain/index.ts"),
        LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
    ];

    // Deny domain -> infra
    let rules = vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
        .with_name("Domain Isolation")
        .with_severity(RuleSeverity::Error)];

    let config = ArchonConfig {
        layers,
        rules,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_severity(RuleSeverity::Warn)
            .with_enforce_layer_facades(true),
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/domain/index.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/internal.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/repo.rs"));

    // Boundary violation: domain/index.ts -> infra/repo.rs
    let b_span = Span::new(Position::new(10, 1, 150), Position::new(10, 30, 179));
    graph
        .add_edge(
            "src/domain/index.ts",
            "src/infra/repo.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(b_span),
        )
        .unwrap();

    // Public API violation: infra/repo.rs -> src/domain/internal.ts (bypasses domain/index.ts facade)
    let api_span = Span::new(Position::new(25, 1, 400), Position::new(25, 35, 434));
    graph
        .add_edge(
            "src/infra/repo.rs",
            "src/domain/internal.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(api_span),
        )
        .unwrap();

    // Evaluate both together
    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 2);

    let boundary_v = violations
        .iter()
        .find(|v| v.as_boundary().is_some())
        .expect("Boundary violation present");
    assert_eq!(boundary_v.severity(), RuleSeverity::Error);
    assert_eq!(boundary_v.line(), Some(10));

    let public_api_v = violations
        .iter()
        .find(|v| v.as_public_api().is_some())
        .expect("Public API violation present");
    assert_eq!(public_api_v.severity(), RuleSeverity::Warn);
    assert_eq!(public_api_v.line(), Some(25));

    // Summary statistics
    let summary = engine.summary(&violations);
    assert_eq!(summary.errors, 1);
    assert_eq!(summary.warnings, 1);
    assert_eq!(summary.total, 2);
    assert!(!summary.is_clean());

    // Separate checker queries
    let boundaries_only = engine.check_boundaries(&graph);
    assert_eq!(boundaries_only.len(), 1);

    let public_api_only = engine.check_public_api(&graph);
    assert_eq!(public_api_only.len(), 1);

    // Test RuleSeverity::Off disables public API check
    let mut off_config = engine.config().clone();
    off_config.public_api.severity = RuleSeverity::Off;
    let off_engine = RuleEngine::new(off_config).unwrap();
    let off_violations = off_engine.evaluate(&graph);
    assert_eq!(off_violations.len(), 1);
    assert!(off_violations[0].as_boundary().is_some());
}

// =============================================================================
// 7. Deduplication & Call Site Coordinate Tracking
// =============================================================================

#[test]
fn test_call_site_coordinates_and_deduplication() {
    let layers = vec![
        LayerDefinition::new("auth", vec!["src/auth/**".to_string()])
            .with_facade("src/auth/index.ts"),
        LayerDefinition::new("web", vec!["src/web/**".to_string()]),
    ];

    let config = ArchonConfig {
        layers,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("RuleEngine initializes cleanly");
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/auth/index.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/auth/internal_jwt.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/web/handler.ts"));

    // Multiple call sites in the same edge
    let span1 = Span::new(Position::new(10, 5, 120), Position::new(10, 35, 150));
    let span2 = Span::new(Position::new(22, 5, 300), Position::new(22, 35, 330));
    let edge = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(span1)
        .with_call_site(span2)
        .with_call_site(span1); // Duplicate call site should be deduplicated

    graph
        .add_edge("src/web/handler.ts", "src/auth/internal_jwt.ts", edge)
        .unwrap();

    let violations = engine.check_public_api(&graph);
    assert_eq!(
        violations.len(),
        2,
        "Duplicate call site span must be deduplicated"
    );

    let lines: Vec<usize> = violations.iter().filter_map(|v| v.line).collect();
    assert!(lines.contains(&10));
    assert!(lines.contains(&22));
}

// =============================================================================
// 8. Custom Programmatic Facade & Export Registration
// =============================================================================

#[test]
fn test_custom_programmatic_facade_and_export_registration() {
    let mut checker = PublicApiChecker::new(&ArchonConfig {
        public_api: PublicApiConfig::default().with_enabled(true),
        ..Default::default()
    })
    .unwrap();

    // Register a facade file
    checker.register_facade_file("lib/public_api.ts");
    assert!(checker.is_entry_point("lib/public_api.ts"));
    assert!(!checker.is_entry_point("lib/internal.ts"));

    // Register exported symbols
    checker.register_exported_symbols("lib/public_api.ts", vec!["ExportedType", "publicFn"]);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("lib/public_api.ts"));
    graph.add_or_get_node(GraphNode::file_node("app/main.ts"));

    let exp_sym = GraphNode::new(
        "lib/public_api.ts::ExportedType",
        GraphNodeKind::Type,
        "ExportedType",
    )
    .with_file_path("lib/public_api.ts");
    graph.add_or_get_node(exp_sym);

    let unexp_sym = GraphNode::new(
        "lib/public_api.ts::SecretImpl",
        GraphNodeKind::Type,
        "SecretImpl",
    )
    .with_file_path("lib/public_api.ts");
    graph.add_or_get_node(unexp_sym);

    // Calling ExportedType -> CLEAN
    graph
        .add_edge(
            "app/main.ts",
            "lib/public_api.ts::ExportedType",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let matcher = archon_core::rules::LayerMatcher::new(&[]).unwrap();
    let v_clean = checker.check_public_api(&graph, &matcher);
    assert!(v_clean.is_empty());

    // Calling SecretImpl -> VIOLATION
    graph
        .add_edge(
            "app/main.ts",
            "lib/public_api.ts::SecretImpl",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let v_dirty = checker.check_public_api(&graph, &matcher);
    assert_eq!(v_dirty.len(), 1);
    assert!(v_dirty[0].message.contains("SecretImpl"));
    assert!(v_dirty[0].message.contains("not in the public export list"));
}

#[test]
fn test_register_layer_facade_overrides_config_and_honors_enforce_flag() {
    let layers = vec![
        LayerDefinition::new("core", vec!["packages/core/**".to_string()])
            .with_facade("packages/core/src/old_index.ts"),
        LayerDefinition::new("app", vec!["packages/app/**".to_string()]),
    ];

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/old_index.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/new_index.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/internal.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/app/src/main.ts"));
    graph
        .add_edge(
            "packages/app/src/main.ts",
            "packages/core/src/new_index.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // When enforce_layer_facades is false, importing non-facade file does not trigger facade error
    let cfg_disabled = ArchonConfig {
        layers: layers.clone(),
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(false),
        ..Default::default()
    };
    let engine_disabled = RuleEngine::new(cfg_disabled).unwrap();
    assert!(engine_disabled.check_public_api(&graph).is_empty());

    // When enforce_layer_facades is true, old_index.ts facade initially rejects new_index.ts
    let cfg_enabled = ArchonConfig {
        layers,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        ..Default::default()
    };
    let mut engine = RuleEngine::new(cfg_enabled).unwrap();
    assert_eq!(engine.check_public_api(&graph).len(), 1);

    // Overriding facade via register_layer_facade must update lookup and clear the violation
    engine
        .checker_mut()
        .register_layer_facade("core", "packages/core/src/new_index.ts")
        .unwrap();
    assert!(engine.check_public_api(&graph).is_empty());
}
