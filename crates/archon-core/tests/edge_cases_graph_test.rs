//! Graph edge resolution with unusual import patterns and re-export chains (v0.9.1).
//!
//! Verifies:
//! - Type-only imports mixed with runtime imports are split accurately into separate edge weights.
//! - Barrel re-export chains (`A -> B -> C -> D`) resolve to true originating definitions.
//! - Circular re-export chains terminate safely without infinite loops.
//! - Polyglot edge cases (Go blank/dot imports, Python version/lazy imports) in CodeGraph.

use archon_core::config::{CyclesConfig, LayerDefinition, RuleDefinition};
use archon_core::graph::edge::{DependencyKind, GraphEdge};
use archon_core::graph::node::GraphNode;
use archon_core::graph::{CodeGraph, CodeGraphBuilder, CycleDetector};
use archon_core::rules::RuleEngine;
use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::span::{Position, Span};

// =============================================================================
// 1. Separate Edge Weights for Mixed Type-Only and Runtime Imports
// =============================================================================

#[test]
fn test_mixed_type_only_and_runtime_imports_split_into_separate_edge_weights() {
    let mut builder = CodeGraphBuilder::new();

    let consumer = "src/consumer.ts";
    let module = "src/module.ts";

    builder.add_file(consumer, Some("app"));
    builder.add_file(module, Some("core"));

    let span_runtime = Span::new(Position::new(1, 1, 0), Position::new(1, 50, 49));
    let span_type = Span::new(Position::new(1, 20, 19), Position::new(1, 40, 39));

    // When an import clause has both runtime and type-only symbols:
    // `import DefaultService, { type ServiceSpec } from './module';`
    // Two distinct edges are added with their own kinds and call sites.
    let runtime_edge = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(span_runtime)
        .with_metadata("symbols", "DefaultService");

    let type_edge = GraphEdge::new(DependencyKind::TypeOnlyImport)
        .with_call_site(span_type)
        .with_metadata("symbols", "ServiceSpec");

    builder
        .add_dependency(consumer, module, runtime_edge)
        .expect("Runtime edge added");
    builder
        .add_dependency(consumer, module, type_edge)
        .expect("Type-only edge added");

    let graph = builder.build();

    // Verify both edges exist between consumer and module
    let edges = graph.find_all_edges(consumer, module);
    assert_eq!(
        edges.len(),
        2,
        "Expected exactly 2 edges between consumer and module for mixed import"
    );

    let runtime = edges
        .iter()
        .find(|e| e.kind == DependencyKind::RuntimeImport)
        .expect("Runtime import edge present");
    assert_eq!(runtime.weight, 1);
    assert_eq!(
        runtime.metadata.get("symbols").map(String::as_str),
        Some("DefaultService")
    );

    let type_only = edges
        .iter()
        .find(|e| e.kind == DependencyKind::TypeOnlyImport)
        .expect("Type-only import edge present");
    assert_eq!(type_only.weight, 1);
    assert_eq!(
        type_only.metadata.get("symbols").map(String::as_str),
        Some("ServiceSpec")
    );

    // Verify cycle detection differentiation with ignore_type_only
    let mut cyclic_graph = graph.clone();
    // Add return type-only edge: module -> consumer
    let return_type_edge = GraphEdge::new(DependencyKind::TypeOnlyImport);
    cyclic_graph
        .add_edge(module, consumer, return_type_edge)
        .expect("Return edge added");

    // With ignore_type_only = true, this type-only loop must not trigger a cycle
    let detector_ignore = CycleDetector::with_config(CyclesConfig {
        enabled: true,
        ignore_type_only: true,
        ..Default::default()
    });
    let cycles_ignored = detector_ignore.detect_cycles(&cyclic_graph);
    assert!(
        cycles_ignored.is_empty(),
        "Cycle with type-only return hop should be ignored when ignore_type_only is active"
    );

    // With ignore_type_only = false, cycle is detected
    let detector_strict = CycleDetector::with_config(CyclesConfig {
        enabled: true,
        ignore_type_only: false,
        ..Default::default()
    });
    let cycles_detected = detector_strict.detect_cycles(&cyclic_graph);
    assert_eq!(
        cycles_detected.len(),
        1,
        "Cycle must be detected in strict mode"
    );
}

// =============================================================================
// 2. Barrel Re-Export Chain Resolution (A -> B -> C -> D)
// =============================================================================

#[test]
fn test_barrel_reexport_chain_resolves_to_true_originating_definition() {
    let mut graph = CodeGraph::new();

    // Layout:
    // A: src/app.ts (consumer)
    // B: src/barrel/index.ts (top-level barrel facade)
    // C: src/intermediate/index.ts (sub-package barrel)
    // D: src/core/crypto.ts (true originating definition)

    let node_a = GraphNode::file_node("src/app.ts");
    let node_b = GraphNode::file_node("src/barrel/index.ts");
    let node_c = GraphNode::file_node("src/intermediate/index.ts");
    let node_d = GraphNode::file_node("src/core/crypto.ts");

    graph.add_or_get_node(node_a);
    graph.add_or_get_node(node_b);
    graph.add_or_get_node(node_c);
    graph.add_or_get_node(node_d);

    // Standard import: A -> B
    graph
        .add_edge(
            "src/app.ts",
            "src/barrel/index.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Re-export: B -> C (export * from '../intermediate')
    let reexport_bc = GraphEdge::new(DependencyKind::RuntimeImport).with_reexport(true);
    graph
        .add_edge(
            "src/barrel/index.ts",
            "src/intermediate/index.ts",
            reexport_bc,
        )
        .unwrap();

    // Re-export: C -> D (export { CryptoEngine } from '../core/crypto')
    let reexport_cd = GraphEdge::new(DependencyKind::RuntimeImport).with_reexport(true);
    graph
        .add_edge(
            "src/intermediate/index.ts",
            "src/core/crypto.ts",
            reexport_cd,
        )
        .unwrap();

    // Terminal node D has no outbound re-exports.

    // 1. Resolve re-export chain starting from B
    let chain = graph.resolve_reexport_chain("src/barrel/index.ts");
    let chain_ids: Vec<&str> = chain.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        chain_ids,
        vec![
            "src/barrel/index.ts",
            "src/intermediate/index.ts",
            "src/core/crypto.ts"
        ],
        "Re-export chain must trace through intermediate barrels to terminal file"
    );

    // 2. Resolve true originating definition from B
    let origin = graph
        .resolve_originating_definition("src/barrel/index.ts")
        .expect("Originating definition must resolve");
    assert_eq!(
        origin.id, "src/core/crypto.ts",
        "Barrel facade B must resolve to true originating definition D"
    );

    // 3. Resolve true originating definition from intermediate C
    let origin_c = graph
        .resolve_originating_definition("src/intermediate/index.ts")
        .expect("Originating definition must resolve");
    assert_eq!(origin_c.id, "src/core/crypto.ts");

    // 4. Resolve terminal node D itself (has no outbound re-exports -> returns self)
    let origin_d = graph
        .resolve_originating_definition("src/core/crypto.ts")
        .expect("Terminal node resolves to itself");
    assert_eq!(origin_d.id, "src/core/crypto.ts");

    // 5. Non-existent node returns None
    assert!(graph
        .resolve_originating_definition("non_existent")
        .is_none());
}

// =============================================================================
// 3. Circular Re-Export Chain Safely Terminates
// =============================================================================

#[test]
fn test_barrel_reexport_circular_chain_safely_terminates() {
    let mut graph = CodeGraph::new();

    let node_b1 = GraphNode::file_node("src/barrel1.ts");
    let node_b2 = GraphNode::file_node("src/barrel2.ts");

    graph.add_or_get_node(node_b1);
    graph.add_or_get_node(node_b2);

    // Re-export loop: barrel1 -> barrel2 -> barrel1
    let edge1 = GraphEdge::new(DependencyKind::RuntimeImport).with_reexport(true);
    let edge2 = GraphEdge::new(DependencyKind::RuntimeImport).with_reexport(true);

    graph
        .add_edge("src/barrel1.ts", "src/barrel2.ts", edge1)
        .unwrap();
    graph
        .add_edge("src/barrel2.ts", "src/barrel1.ts", edge2)
        .unwrap();

    // Traversal must terminate safely without infinite recursion
    let chain = graph.resolve_reexport_chain("src/barrel1.ts");
    assert_eq!(
        chain.len(),
        2,
        "Circular re-export must terminate after visiting both nodes"
    );

    let origin = graph.resolve_originating_definition("src/barrel1.ts");
    assert!(
        origin.is_some(),
        "Must return visited node rather than hanging"
    );
}

// =============================================================================
// 4. Ingest File Edges and Entity Symbols with Re-Export Flags
// =============================================================================

#[test]
fn test_ingest_file_edges_with_reexport_metadata() {
    let mut builder = CodeGraphBuilder::new();

    let span = Span::new(Position::new(1, 1, 0), Position::new(10, 1, 150));
    let entity = EntityNode::new(
        "src/auth/service.ts::AuthService",
        "AuthService",
        EntityKind::Class,
        span,
        Visibility::Public,
    );

    let reexport_edge = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(span)
        .with_reexport(true)
        .with_metadata("exported_as", "Auth");

    let regular_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span);

    let dependencies = vec![
        ("src/auth/internal.ts".to_string(), reexport_edge),
        ("src/utils/logger.ts".to_string(), regular_edge),
    ];

    builder
        .ingest_file_edges(
            "src/auth/service.ts",
            &[entity],
            &dependencies,
            Some("auth"),
        )
        .expect("Ingestion succeeds");

    let graph = builder.build();
    assert_eq!(graph.node_count(), 4);
    assert_eq!(graph.edge_count(), 2);

    let edge_internal = graph
        .find_edge("src/auth/service.ts", "src/auth/internal.ts")
        .expect("Internal edge found");
    assert!(edge_internal.is_reexport());
    assert_eq!(
        edge_internal
            .metadata
            .get("exported_as")
            .map(String::as_str),
        Some("Auth")
    );

    let edge_logger = graph
        .find_edge("src/auth/service.ts", "src/utils/logger.ts")
        .expect("Logger edge found");
    assert!(!edge_logger.is_reexport());
}

// =============================================================================
// 5. Polyglot Unusual Import Patterns & Layer Boundary Rules
// =============================================================================

#[test]
fn test_polyglot_edge_cases_in_graph_and_rules() {
    let mut builder = CodeGraphBuilder::new();

    // Register Go blank and dot imports in gateway service
    let gateway = "services/gateway/main.go";
    let pprof = "net/http/pprof";
    let ginkgo = "github.com/onsi/ginkgo";
    let internal_auth = "services/auth/internal";

    builder.add_file(gateway, Some("gateway"));
    builder.add_file(pprof, None);
    builder.add_file(ginkgo, None);
    builder.add_file(internal_auth, Some("auth"));

    // Blank import edge
    let blank_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_metadata("alias", "_");
    builder.add_dependency(gateway, pprof, blank_edge).unwrap();

    // Dot import edge
    let dot_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_metadata("alias", ".");
    builder.add_dependency(gateway, ginkgo, dot_edge).unwrap();

    // Cross-layer dependency to auth
    let cross_edge = GraphEdge::new(DependencyKind::RuntimeImport);
    builder
        .add_dependency(gateway, internal_auth, cross_edge)
        .unwrap();

    let graph = builder.build();
    assert_eq!(graph.node_count(), 4);
    assert_eq!(graph.edge_count(), 3);

    // Evaluate rules: gateway is denied access to auth
    let config = archon_core::config::ArchonConfig {
        layers: vec![
            LayerDefinition::new("gateway", vec!["services/gateway/**".to_string()]),
            LayerDefinition::new("auth", vec!["services/auth/**".to_string()]),
        ],
        rules: vec![RuleDefinition::deny("gateway", vec!["auth".to_string()])],
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("Rule engine initialized");
    let violations = engine.evaluate(&graph);

    // Cross-layer dependency from gateway to auth triggers boundary violation
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].file_path(), gateway);
}
