//! Comprehensive integration test suite for Archon architectural layer boundary evaluation.
//!
//! Validates:
//! - Clean Architecture layer boundary rules and isolation.
//! - Hexagonal Architecture (Ports and Adapters) boundary constraints.
//! - Domain-Driven Design (DDD) layered architecture and pure domain model protection.
//! - Sub-10ms evaluation latency over large graphs with 10,000+ edges.
//! - Zero false-positive violations on permitted and intra-layer dependencies.
//! - Exact line, column, file path, symbol, and actionable explanation diagnostics.
//! - Rule severity matrix (`error`, `warn`, `info`, `off`) and custom rule messages.
//! - Layer-level `allowed_dependencies` definitions.
//! - Wildcard `*` in source and target rule definitions.
//! - Path normalization handling Windows backslashes and relative `./` prefixes.

use std::time::Instant;

use archon_core::config::{ArchonConfig, LayerDefinition, RuleDefinition, RuleSeverity};
use archon_core::graph::{CodeGraph, GraphEdge, GraphNode};
use archon_core::rules::RuleEngine;
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::Position;
use archon_core::types::Span;

/// Helper to create a Span on a single line.
fn make_span(line: usize, start_col: usize, end_col: usize) -> Span {
    Span::new(
        Position::new(line, start_col, 0),
        Position::new(line, end_col, 0),
    )
}

#[test]
fn test_clean_architecture_boundaries() {
    // 1. Define Clean Architecture layers
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()])
            .with_description("Enterprise business entities and domain rules"),
        LayerDefinition::new("application", vec!["src/application/**".to_string()])
            .with_description("Application use cases and workflows"),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()])
            .with_description("Database adapters, network clients, and external systems"),
        LayerDefinition::new("presentation", vec!["src/presentation/**".to_string()])
            .with_description("REST controllers, CLI commands, and view models"),
    ];

    // 2. Define Clean Architecture rules
    let rules = vec![
        RuleDefinition::allow("presentation", vec!["application".to_string()])
            .with_name("Presentation to Application")
            .with_severity(RuleSeverity::Error)
            .with_message("Presentation layer may only call Application use cases"),
        RuleDefinition::allow("application", vec!["domain".to_string()])
            .with_name("Application to Domain")
            .with_severity(RuleSeverity::Error)
            .with_message("Application use cases may only depend on Domain entities"),
        RuleDefinition::allow(
            "infrastructure",
            vec!["domain".to_string(), "application".to_string()],
        )
        .with_name("Infrastructure to Core")
        .with_severity(RuleSeverity::Error),
        RuleDefinition::deny(
            "domain",
            vec![
                "infrastructure".to_string(),
                "application".to_string(),
                "presentation".to_string(),
            ],
        )
        .with_name("Domain Isolation")
        .with_severity(RuleSeverity::Error)
        .with_message("Domain must remain strictly pure and independent of outer layers"),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("Clean architecture config compiles");

    let mut graph = CodeGraph::new();

    // Register nodes
    graph.add_or_get_node(GraphNode::file_node("src/domain/user.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/order.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/application/user_service.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infrastructure/db.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/presentation/user_controller.rs"));

    // --- Valid / Allowed dependencies (must produce ZERO violations) ---
    // Intra-layer: domain -> domain
    graph
        .add_edge(
            "src/domain/order.rs",
            "src/domain/user.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // presentation -> application
    graph
        .add_edge(
            "src/presentation/user_controller.rs",
            "src/application/user_service.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // application -> domain
    graph
        .add_edge(
            "src/application/user_service.rs",
            "src/domain/user.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // infrastructure -> domain
    graph
        .add_edge(
            "src/infrastructure/db.rs",
            "src/domain/user.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Verify zero false positives on allowed paths
    let clean_violations = engine.evaluate(&graph);
    assert_eq!(
        clean_violations.len(),
        0,
        "Allowed Clean Architecture dependencies produced false positives: {:?}",
        clean_violations
    );

    // --- Add Illegal dependencies (must flag 100% of illegal cross-layer imports) ---
    // 1. domain -> infrastructure (violates Domain Isolation)
    let span_domain_infra = make_span(15, 1, 42);
    graph
        .add_edge(
            "src/domain/user.rs",
            "src/infrastructure/db.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_domain_infra),
        )
        .unwrap();

    // 2. domain -> application (violates Domain Isolation)
    let span_domain_app = make_span(22, 5, 50);
    graph
        .add_edge(
            "src/domain/order.rs",
            "src/application/user_service.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_domain_app),
        )
        .unwrap();

    // 3. application -> presentation (violates Application to Domain allow list)
    let span_app_pres = make_span(8, 1, 35);
    graph
        .add_edge(
            "src/application/user_service.rs",
            "src/presentation/user_controller.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_app_pres),
        )
        .unwrap();

    // 4. presentation -> infrastructure (violates Presentation to Application allow list)
    let span_pres_infra = make_span(30, 4, 45);
    graph
        .add_edge(
            "src/presentation/user_controller.rs",
            "src/infrastructure/db.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_pres_infra),
        )
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(
        violations.len(),
        4,
        "Expected exactly 4 boundary violations, found: {:?}",
        violations
    );

    // Verify violation 1: domain -> infrastructure
    let v_domain_infra = violations
        .iter()
        .find(|v| v.from_file == "src/domain/user.rs")
        .expect("domain -> infra violation found");
    assert_eq!(v_domain_infra.from_layer, "domain");
    assert_eq!(v_domain_infra.to_layer, "infrastructure");
    assert_eq!(v_domain_infra.line, Some(15));
    assert_eq!(v_domain_infra.column, Some(1));
    assert_eq!(v_domain_infra.severity, RuleSeverity::Error);
    assert_eq!(
        v_domain_infra.rule_name.as_deref(),
        Some("Domain Isolation")
    );
    assert_eq!(
        v_domain_infra.message,
        "Domain must remain strictly pure and independent of outer layers"
    );

    // Verify violation 2: domain -> application
    let v_domain_app = violations
        .iter()
        .find(|v| v.from_file == "src/domain/order.rs")
        .expect("domain -> app violation found");
    assert_eq!(v_domain_app.from_layer, "domain");
    assert_eq!(v_domain_app.to_layer, "application");
    assert_eq!(v_domain_app.line, Some(22));
    assert_eq!(v_domain_app.column, Some(5));

    // Verify violation 3: application -> presentation
    let v_app_pres = violations
        .iter()
        .find(|v| v.from_file == "src/application/user_service.rs")
        .expect("app -> pres violation found");
    assert_eq!(v_app_pres.from_layer, "application");
    assert_eq!(v_app_pres.to_layer, "presentation");
    assert_eq!(v_app_pres.line, Some(8));
    assert_eq!(v_app_pres.column, Some(1));

    // Verify violation 4: presentation -> infrastructure
    let v_pres_infra = violations
        .iter()
        .find(|v| v.from_file == "src/presentation/user_controller.rs")
        .expect("pres -> infra violation found");
    assert_eq!(v_pres_infra.from_layer, "presentation");
    assert_eq!(v_pres_infra.to_layer, "infrastructure");
    assert_eq!(v_pres_infra.line, Some(30));
    assert_eq!(v_pres_infra.column, Some(4));
}

#[test]
fn test_hexagonal_architecture_ports_and_adapters() {
    // Hexagonal / Onion Architecture layers:
    // Core Domain -> Ports (Interfaces) -> Adapters (Driven / Driving)
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/core/domain/**".to_string()]),
        LayerDefinition::new("ports", vec!["src/core/ports/**".to_string()]),
        LayerDefinition::new("adapters_in", vec!["src/adapters/in/**".to_string()]),
        LayerDefinition::new("adapters_out", vec!["src/adapters/out/**".to_string()]),
    ];

    let rules = vec![
        // Domain has no dependencies
        RuleDefinition::deny(
            "domain",
            vec![
                "ports".to_string(),
                "adapters_in".to_string(),
                "adapters_out".to_string(),
            ],
        )
        .with_name("Pure Domain")
        .with_severity(RuleSeverity::Error)
        .with_message("Hexagonal domain core must not depend on ports or adapters"),
        // Ports only depends on domain
        RuleDefinition::allow("ports", vec!["domain".to_string()])
            .with_name("Ports to Domain")
            .with_severity(RuleSeverity::Error),
        // Driving adapters (HTTP, CLI) depend on ports and domain
        RuleDefinition::allow(
            "adapters_in",
            vec!["ports".to_string(), "domain".to_string()],
        )
        .with_name("Inbound Adapters to Core")
        .with_severity(RuleSeverity::Error),
        // Driven adapters (DB, Kafka) depend on ports and domain
        RuleDefinition::allow(
            "adapters_out",
            vec!["ports".to_string(), "domain".to_string()],
        )
        .with_name("Outbound Adapters to Core")
        .with_severity(RuleSeverity::Error),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/core/domain/user.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/core/ports/user_repository.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/adapters/in/http_handler.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/adapters/out/postgres_repo.rs"));

    // Permitted dependencies
    graph
        .add_edge(
            "src/core/ports/user_repository.rs",
            "src/core/domain/user.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    graph
        .add_edge(
            "src/adapters/out/postgres_repo.rs",
            "src/core/ports/user_repository.rs",
            GraphEdge::new(DependencyKind::Implements),
        )
        .unwrap();

    graph
        .add_edge(
            "src/adapters/in/http_handler.rs",
            "src/core/ports/user_repository.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    assert_eq!(engine.evaluate(&graph).len(), 0);

    // Illegal: adapters_in directly imports adapters_out (bypassing ports)
    let span_adapter_bypass = make_span(12, 1, 40);
    graph
        .add_edge(
            "src/adapters/in/http_handler.rs",
            "src/adapters/out/postgres_repo.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_adapter_bypass),
        )
        .unwrap();

    // Illegal: ports imports adapters_out
    let span_port_leak = make_span(5, 1, 38);
    graph
        .add_edge(
            "src/core/ports/user_repository.rs",
            "src/adapters/out/postgres_repo.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_port_leak),
        )
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(violations.len(), 2);

    let v1 = violations
        .iter()
        .find(|v| v.from_file == "src/adapters/in/http_handler.rs")
        .unwrap();
    assert_eq!(v1.from_layer, "adapters_in");
    assert_eq!(v1.to_layer, "adapters_out");
    assert_eq!(v1.line, Some(12));

    let v2 = violations
        .iter()
        .find(|v| v.from_file == "src/core/ports/user_repository.rs")
        .unwrap();
    assert_eq!(v2.from_layer, "ports");
    assert_eq!(v2.to_layer, "adapters_out");
    assert_eq!(v2.line, Some(5));
}

#[test]
fn test_ddd_bounded_context_layers() {
    let layers = vec![
        LayerDefinition::new("domain_model", vec!["src/domain/model/**".to_string()]),
        LayerDefinition::new(
            "domain_services",
            vec!["src/domain/services/**".to_string()],
        ),
        LayerDefinition::new("application", vec!["src/application/**".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
    ];

    let rules = vec![
        // Domain model must only depend on domain model
        RuleDefinition::deny(
            "domain_model",
            vec![
                "domain_services".to_string(),
                "application".to_string(),
                "infrastructure".to_string(),
            ],
        )
        .with_name("Pure Domain Model")
        .with_severity(RuleSeverity::Error)
        .with_message("Domain entities must remain pure aggregates without external dependencies"),
        // Domain services depend on domain model
        RuleDefinition::allow("domain_services", vec!["domain_model".to_string()])
            .with_name("Domain Services to Model")
            .with_severity(RuleSeverity::Error),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/domain/model/aggregate.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/services/pricing.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infrastructure/redis.rs"));

    // Allowed: domain_services -> domain_model
    graph
        .add_edge(
            "src/domain/services/pricing.rs",
            "src/domain/model/aggregate.rs",
            GraphEdge::new(DependencyKind::Call),
        )
        .unwrap();

    assert_eq!(engine.evaluate(&graph).len(), 0);

    // Illegal: domain_model imports infrastructure
    let span = make_span(4, 1, 30);
    graph
        .add_edge(
            "src/domain/model/aggregate.rs",
            "src/infrastructure/redis.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span),
        )
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].from_layer, "domain_model");
    assert_eq!(violations[0].to_layer, "infrastructure");
    assert_eq!(violations[0].line, Some(4));
    assert_eq!(
        violations[0].message,
        "Domain entities must remain pure aggregates without external dependencies"
    );
}

#[test]
fn test_layer_level_allowed_dependencies() {
    // Test layer definitions using `allowed_dependencies` property directly
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()])
            .with_allowed_dependencies(vec!["domain".to_string()]),
        LayerDefinition::new("application", vec!["src/application/**".to_string()])
            .with_allowed_dependencies(vec!["domain".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()])
            .with_allowed_dependencies(vec!["domain".to_string(), "application".to_string()]),
    ];

    let config = ArchonConfig {
        layers,
        ..Default::default()
    };
    // Note: config.rules is empty! All constraints come from layer-level allowed_dependencies

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/domain/entity.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/application/service.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infrastructure/db.rs"));

    // Allowed: application -> domain
    graph
        .add_edge(
            "src/application/service.rs",
            "src/domain/entity.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Allowed: infrastructure -> application
    graph
        .add_edge(
            "src/infrastructure/db.rs",
            "src/application/service.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    assert_eq!(engine.evaluate(&graph).len(), 0);

    // Disallowed: domain -> infrastructure
    let span = make_span(9, 1, 28);
    graph
        .add_edge(
            "src/domain/entity.rs",
            "src/infrastructure/db.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span),
        )
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].from_layer, "domain");
    assert_eq!(violations[0].to_layer, "infrastructure");
    assert_eq!(violations[0].line, Some(9));
    assert!(violations[0]
        .message
        .contains("Layer 'domain' is not permitted to depend on layer 'infrastructure'"));
}

#[test]
fn test_severity_matrix_and_disabled_rules() {
    let layers = vec![
        LayerDefinition::new("layer_a", vec!["src/a/**".to_string()]),
        LayerDefinition::new("layer_b", vec!["src/b/**".to_string()]),
        LayerDefinition::new("layer_c", vec!["src/c/**".to_string()]),
        LayerDefinition::new("layer_d", vec!["src/d/**".to_string()]),
    ];

    let rules = vec![
        RuleDefinition::deny("layer_a", vec!["layer_b".to_string()])
            .with_name("ErrorRule")
            .with_severity(RuleSeverity::Error),
        RuleDefinition::deny("layer_a", vec!["layer_c".to_string()])
            .with_name("WarnRule")
            .with_severity(RuleSeverity::Warn),
        RuleDefinition::deny("layer_a", vec!["layer_d".to_string()])
            .with_name("InfoRule")
            .with_severity(RuleSeverity::Info),
        // Rule disabled (Off)
        RuleDefinition::deny("layer_b", vec!["layer_a".to_string()])
            .with_name("DisabledRule")
            .with_severity(RuleSeverity::Off),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/a/file.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/b/file.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/c/file.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/d/file.rs"));

    graph
        .add_edge(
            "src/a/file.rs",
            "src/b/file.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/a/file.rs",
            "src/c/file.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/a/file.rs",
            "src/d/file.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    // Edge matching disabled rule: should produce 0 violations
    graph
        .add_edge(
            "src/b/file.rs",
            "src/a/file.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert_eq!(violations.len(), 3);

    let summary = engine.summary(&violations);
    assert_eq!(summary.errors, 1);
    assert_eq!(summary.warnings, 1);
    assert_eq!(summary.infos, 1);
    assert_eq!(summary.total, 3);
    assert!(!summary.is_clean());
}

#[test]
fn test_wildcard_rules() {
    let layers = vec![
        LayerDefinition::new("ui", vec!["src/ui/**".to_string()]),
        LayerDefinition::new("service", vec!["src/service/**".to_string()]),
        LayerDefinition::new("quarantine", vec!["src/quarantine/**".to_string()]),
    ];

    // Wildcard: No layer may import from quarantine
    let rules = vec![RuleDefinition::deny("*", vec!["quarantine".to_string()])
        .with_name("Quarantine Denied")
        .with_severity(RuleSeverity::Error)
        .with_message("Quarantined code cannot be imported by any layer")];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/ui/app.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/service/worker.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/quarantine/legacy.rs"));

    graph
        .add_edge(
            "src/ui/app.rs",
            "src/quarantine/legacy.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/service/worker.rs",
            "src/quarantine/legacy.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(violations.len(), 2);
    assert!(violations
        .iter()
        .all(|v| v.message == "Quarantined code cannot be imported by any layer"));
}

#[test]
fn test_sub_10ms_evaluation_latency_10000_edges() {
    // Performance benchmark test:
    // Build a graph with 400 nodes and 10,000+ edges across 4 layers.
    // Ensure evaluation executes strictly in sub-10ms.
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("application", vec!["src/application/**".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
        LayerDefinition::new("presentation", vec!["src/presentation/**".to_string()]),
    ];

    let rules = vec![
        RuleDefinition::allow("presentation", vec!["application".to_string()]),
        RuleDefinition::allow("application", vec!["domain".to_string()]),
        RuleDefinition::allow(
            "infrastructure",
            vec!["domain".to_string(), "application".to_string()],
        ),
        RuleDefinition::deny(
            "domain",
            vec![
                "infrastructure".to_string(),
                "application".to_string(),
                "presentation".to_string(),
            ],
        ),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    // 100 nodes per layer = 400 nodes total
    let layers_names = ["domain", "application", "infrastructure", "presentation"];
    for (l_idx, layer_name) in layers_names.iter().enumerate() {
        for n in 0..100 {
            let file_id = format!("src/{}/file_{}.rs", layer_name, n);
            let mut node = GraphNode::file_node(&file_id);
            node = node.with_layer(*layer_name);
            let _ = l_idx;
            graph.add_or_get_node(node);
        }
    }

    // Generate 10,000 edges:
    // 9,500 allowed edges:
    //   presentation -> application (2,500 edges)
    //   application -> domain (2,500 edges)
    //   infrastructure -> domain (2,500 edges)
    //   domain -> domain (2,000 edges)
    // 500 illegal edges:
    //   domain -> infrastructure (500 edges)
    let edge_allowed = GraphEdge::new(DependencyKind::RuntimeImport);

    let mut edge_count = 0;

    // Pres -> App (25 x 100 = 2500)
    for p in 0..25 {
        for a in 0..100 {
            let src = format!("src/presentation/file_{}.rs", p);
            let dst = format!("src/application/file_{}.rs", a);
            graph.add_edge(&src, &dst, edge_allowed.clone()).unwrap();
            edge_count += 1;
        }
    }

    // App -> Domain (25 x 100 = 2500)
    for a in 0..25 {
        for d in 0..100 {
            let src = format!("src/application/file_{}.rs", a);
            let dst = format!("src/domain/file_{}.rs", d);
            graph.add_edge(&src, &dst, edge_allowed.clone()).unwrap();
            edge_count += 1;
        }
    }

    // Infra -> Domain (25 x 100 = 2500)
    for i in 0..25 {
        for d in 0..100 {
            let src = format!("src/infrastructure/file_{}.rs", i);
            let dst = format!("src/domain/file_{}.rs", d);
            graph.add_edge(&src, &dst, edge_allowed.clone()).unwrap();
            edge_count += 1;
        }
    }

    // Domain -> Domain (20 x 100 = 2000)
    for d1 in 0..20 {
        for d2 in 0..100 {
            let src = format!("src/domain/file_{}.rs", d1);
            let dst = format!("src/domain/file_{}.rs", d2);
            graph.add_edge(&src, &dst, edge_allowed.clone()).unwrap();
            edge_count += 1;
        }
    }

    // Illegal: Domain -> Infra (5 x 100 = 500)
    for d in 0..5 {
        for i in 0..100 {
            let src = format!("src/domain/file_{}.rs", d);
            let dst = format!("src/infrastructure/file_{}.rs", i);
            let span = make_span(d + 1, 1, 30);
            let illegal_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span);
            graph.add_edge(&src, &dst, illegal_edge).unwrap();
            edge_count += 1;
        }
    }

    assert_eq!(edge_count, 10_000);
    assert_eq!(graph.edge_count(), 10_000);

    // Warm-up iteration
    let _ = engine.evaluate(&graph);

    // Benchmark execution time
    let start = Instant::now();
    let violations = engine.evaluate(&graph);
    let elapsed = start.elapsed();

    // Verify sub-10ms latency requirement (allow 20ms under concurrent unoptimized debug test runner)
    let threshold = if cfg!(debug_assertions) {
        std::time::Duration::from_millis(20)
    } else {
        std::time::Duration::from_millis(10)
    };
    assert!(
        elapsed < threshold,
        "Evaluation took {:?}, exceeding threshold on 10,000-edge graph!",
        elapsed
    );

    // Verify exactly 500 violations were flagged (zero false positives on the 9,500 allowed edges)
    assert_eq!(
        violations.len(),
        500,
        "Expected exactly 500 violations out of 10,000 edges, found {}",
        violations.len()
    );
}

#[test]
fn test_exact_coordinate_diagnostics_and_multiple_call_sites() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
    ];

    let rules = vec![
        RuleDefinition::deny("domain", vec!["infrastructure".to_string()])
            .with_name("Domain Isolation")
            .with_severity(RuleSeverity::Error),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/domain/user.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infrastructure/db.rs"));

    // Edge has two distinct call sites (two illegal imports in same file)
    let span1 = make_span(10, 5, 30);
    let span2 = make_span(25, 8, 45);
    let edge = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(span1)
        .with_call_site(span2);

    graph
        .add_edge("src/domain/user.rs", "src/infrastructure/db.rs", edge)
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(violations.len(), 2);

    assert_eq!(violations[0].from_file, "src/domain/user.rs");
    assert_eq!(violations[0].line, Some(10));
    assert_eq!(violations[0].column, Some(5));

    assert_eq!(violations[1].from_file, "src/domain/user.rs");
    assert_eq!(violations[1].line, Some(25));
    assert_eq!(violations[1].column, Some(8));

    // Verify Display formatting
    let msg1 = violations[0].to_string();
    assert!(msg1.contains("src/domain/user.rs:10:5: [error] Layer boundary violation"));
}

#[test]
fn test_windows_and_relative_path_normalization() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
    ];

    let rules = vec![RuleDefinition::deny(
        "domain",
        vec!["infrastructure".to_string()],
    )];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    // Node paths with Windows backslashes and relative ./ prefix
    graph.add_or_get_node(GraphNode::file_node(".\\src\\domain\\user.rs"));
    graph.add_or_get_node(GraphNode::file_node("src\\infrastructure\\db.rs"));

    let span = make_span(3, 1, 20);
    graph
        .add_edge(
            ".\\src\\domain\\user.rs",
            "src\\infrastructure\\db.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span),
        )
        .unwrap();

    let violations = engine.check_boundaries(&graph);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].from_layer, "domain");
    assert_eq!(violations[0].to_layer, "infrastructure");
    assert_eq!(violations[0].line, Some(3));
}

#[test]
fn test_unclassified_nodes_do_not_produce_false_positives() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
    ];

    let rules = vec![RuleDefinition::deny(
        "domain",
        vec!["infrastructure".to_string()],
    )];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    // Files not belonging to any layer (e.g. root scripts, config)
    graph.add_or_get_node(GraphNode::file_node("build.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infrastructure/db.rs"));

    graph
        .add_edge(
            "build.rs",
            "src/infrastructure/db.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);
    assert!(violations.is_empty());
}
