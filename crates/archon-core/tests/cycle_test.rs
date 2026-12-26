//! Comprehensive unit and integration test suite for circular dependency detection,
//! Tarjan Strongly Connected Components (SCC) analysis, cycle path extraction, and break-point suggestions.

use std::time::{Duration, Instant};

use archon_core::config::{ArchonConfig, CyclesConfig, LayerDefinition, RuleSeverity};
use archon_core::graph::edge::{DependencyKind, GraphEdge};
use archon_core::graph::node::GraphNode;
use archon_core::graph::{CodeGraph, CycleDetector};
use archon_core::rules::RuleEngine;
use archon_core::types::span::{Position, Span};

fn make_span(line: usize, col: usize, len: usize) -> Span {
    Span::new(
        Position::new(line, col, 100),
        Position::new(line, col + len, 100 + len),
    )
}

// =============================================================================
// 1. Direct 2-Node Cycles (A <-> B)
// =============================================================================

#[test]
fn test_direct_two_node_cycle() {
    let mut graph = CodeGraph::new();

    let node_a = GraphNode::file_node("src/auth/service.ts");
    let node_b = GraphNode::file_node("src/auth/token.ts");
    graph.add_or_get_node(node_a);
    graph.add_or_get_node(node_b);

    // Edge A -> B at line 12, col 1
    let span_a_b = make_span(12, 1, 25);
    let edge_a_b = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(span_a_b)
        .with_weight(3);
    graph
        .add_edge("src/auth/service.ts", "src/auth/token.ts", edge_a_b)
        .unwrap();

    // Edge B -> A at line 45, col 8
    let span_b_a = make_span(45, 8, 20);
    let edge_b_a = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(span_b_a)
        .with_weight(1);
    graph
        .add_edge("src/auth/token.ts", "src/auth/service.ts", edge_b_a)
        .unwrap();

    let detector = CycleDetector::new();
    let cycles = detector.detect_cycles(&graph);

    assert_eq!(cycles.len(), 1, "Expected exactly 1 cycle");
    let cycle = &cycles[0];
    assert_eq!(cycle.length, 2);
    assert_eq!(cycle.files.len(), 2);
    assert!(cycle.files.contains(&"src/auth/service.ts".to_string()));
    assert!(cycle.files.contains(&"src/auth/token.ts".to_string()));
    assert_eq!(cycle.nodes.first(), cycle.nodes.last());
    assert_eq!(cycle.steps.len(), 2);

    // Verify step order and coordinates
    let step0 = &cycle.steps[0];
    let step1 = &cycle.steps[1];
    assert_eq!(step0.from, cycle.nodes[0]);
    assert_eq!(step0.to, cycle.nodes[1]);
    assert_eq!(step1.from, cycle.nodes[1]);
    assert_eq!(step1.to, cycle.nodes[2]);

    // Break point should recommend the edge with the lowest weight (weight: 1 -> token.ts -> service.ts)
    let bp = cycle.break_point.as_ref().expect("break point suggested");
    assert_eq!(bp.from, "src/auth/token.ts");
    assert_eq!(bp.to, "src/auth/service.ts");
    assert_eq!(bp.weight, 1);
    assert!(
        bp.reason.contains("Lowest invocation weight"),
        "Unexpected reason: {}",
        bp.reason
    );

    // Verify diagnostic conversion
    let violation = cycle.to_violation(RuleSeverity::Error);
    assert_eq!(violation.severity, RuleSeverity::Error);
    assert_eq!(violation.cycle.len(), 3);
    assert!(violation.message.contains("Circular dependency detected"));
    let display_str = violation.to_string();
    assert!(display_str.contains("[error]"));
    assert!(display_str.contains("suggested break: src/auth/token.ts -> src/auth/service.ts"));
}

// =============================================================================
// 2. Complex Multi-Node Cycles (A -> B -> C -> D -> A)
// =============================================================================

#[test]
fn test_complex_multi_node_cycle() {
    let mut graph = CodeGraph::new();

    let files = ["src/a.ts", "src/b.ts", "src/c.ts", "src/d.ts"];
    for f in &files {
        graph.add_or_get_node(GraphNode::file_node(*f));
    }

    // Weights: A->B: 10, B->C: 2, C->D: 8, D->A: 5
    let edge_a_b = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(make_span(5, 1, 20))
        .with_weight(10);
    let edge_b_c = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(make_span(15, 1, 20))
        .with_weight(2);
    let edge_c_d = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(make_span(25, 1, 20))
        .with_weight(8);
    let edge_d_a = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(make_span(35, 1, 20))
        .with_weight(5);

    graph.add_edge("src/a.ts", "src/b.ts", edge_a_b).unwrap();
    graph.add_edge("src/b.ts", "src/c.ts", edge_b_c).unwrap();
    graph.add_edge("src/c.ts", "src/d.ts", edge_c_d).unwrap();
    graph.add_edge("src/d.ts", "src/a.ts", edge_d_a).unwrap();

    let detector = CycleDetector::new();
    let cycles = detector.detect_cycles(&graph);

    assert_eq!(cycles.len(), 1);
    let cycle = &cycles[0];
    assert_eq!(cycle.length, 4);
    assert_eq!(cycle.files.len(), 4);
    assert_eq!(
        cycle.nodes,
        vec![
            "src/a.ts".to_string(),
            "src/b.ts".to_string(),
            "src/c.ts".to_string(),
            "src/d.ts".to_string(),
            "src/a.ts".to_string(),
        ]
    );

    // Verify break point recommends B -> C (lowest weight: 2)
    let bp = cycle.break_point.as_ref().expect("break point suggested");
    assert_eq!(bp.from, "src/b.ts");
    assert_eq!(bp.to, "src/c.ts");
    assert_eq!(bp.weight, 2);
    assert_eq!(bp.line, Some(15));
}

// =============================================================================
// 3. Self-Referential Loops (A -> A)
// =============================================================================

#[test]
fn test_self_referential_loop() {
    let mut graph = CodeGraph::new();

    let node = GraphNode::file_node("src/recursive.ts");
    graph.add_or_get_node(node);

    let edge = GraphEdge::new(DependencyKind::RuntimeImport)
        .with_call_site(make_span(100, 4, 30))
        .with_weight(1);
    graph
        .add_edge("src/recursive.ts", "src/recursive.ts", edge)
        .unwrap();

    let detector = CycleDetector::new();
    let cycles = detector.detect_cycles(&graph);

    assert_eq!(cycles.len(), 1);
    let cycle = &cycles[0];
    assert_eq!(cycle.length, 1);
    assert_eq!(
        cycle.nodes,
        vec![
            "src/recursive.ts".to_string(),
            "src/recursive.ts".to_string()
        ]
    );
    assert_eq!(cycle.steps.len(), 1);
    assert_eq!(cycle.steps[0].line, Some(100));
    assert_eq!(cycle.steps[0].column, Some(4));

    let bp = cycle.break_point.as_ref().expect("break point suggested");
    assert_eq!(bp.from, "src/recursive.ts");
    assert_eq!(bp.to, "src/recursive.ts");
    assert!(bp.reason.contains("Self-referential"));
}

// =============================================================================
// 4. Multiple Disconnected Cycles
// =============================================================================

#[test]
fn test_multiple_disconnected_cycles() {
    let mut graph = CodeGraph::new();

    // Disconnected cycle 1: pkg1/a.rs <-> pkg1/b.rs
    graph.add_or_get_node(GraphNode::file_node("pkg1/a.rs"));
    graph.add_or_get_node(GraphNode::file_node("pkg1/b.rs"));
    graph
        .add_edge(
            "pkg1/a.rs",
            "pkg1/b.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "pkg1/b.rs",
            "pkg1/a.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Disconnected cycle 2: pkg2/x.rs -> pkg2/y.rs -> pkg2/z.rs -> pkg2/x.rs
    graph.add_or_get_node(GraphNode::file_node("pkg2/x.rs"));
    graph.add_or_get_node(GraphNode::file_node("pkg2/y.rs"));
    graph.add_or_get_node(GraphNode::file_node("pkg2/z.rs"));
    graph
        .add_edge(
            "pkg2/x.rs",
            "pkg2/y.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "pkg2/y.rs",
            "pkg2/z.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "pkg2/z.rs",
            "pkg2/x.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // Acyclic component: isolated_1.rs -> isolated_2.rs
    graph.add_or_get_node(GraphNode::file_node("isolated_1.rs"));
    graph.add_or_get_node(GraphNode::file_node("isolated_2.rs"));
    graph
        .add_edge(
            "isolated_1.rs",
            "isolated_2.rs",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let detector = CycleDetector::new();
    let cycles = detector.detect_cycles(&graph);

    assert_eq!(cycles.len(), 2, "Expected 2 independent cycles");

    let lengths: Vec<usize> = cycles.iter().map(|c| c.length).collect();
    assert!(lengths.contains(&2));
    assert!(lengths.contains(&3));
}

// =============================================================================
// 5. Overlapping Cycles
// =============================================================================

#[test]
fn test_overlapping_cycles() {
    let mut graph = CodeGraph::new();

    // Cycle 1: A -> B -> C -> A
    // Cycle 2: B -> D -> B
    // Node B participates in both overlapping cycles
    let files = ["src/a.ts", "src/b.ts", "src/c.ts", "src/d.ts"];
    for f in &files {
        graph.add_or_get_node(GraphNode::file_node(*f));
    }

    graph
        .add_edge(
            "src/a.ts",
            "src/b.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/b.ts",
            "src/c.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/c.ts",
            "src/a.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    graph
        .add_edge(
            "src/b.ts",
            "src/d.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/d.ts",
            "src/b.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let detector = CycleDetector::new();
    let cycles = detector.detect_cycles(&graph);

    assert_eq!(
        cycles.len(),
        2,
        "Expected both overlapping cycles to be detected"
    );

    let has_b_d = cycles.iter().any(|c| {
        c.files.len() == 2
            && c.files.contains(&"src/b.ts".to_string())
            && c.files.contains(&"src/d.ts".to_string())
    });
    let has_a_b_c = cycles.iter().any(|c| {
        c.files.len() == 3
            && c.files.contains(&"src/a.ts".to_string())
            && c.files.contains(&"src/b.ts".to_string())
            && c.files.contains(&"src/c.ts".to_string())
    });

    assert!(has_b_d, "Overlapping 2-node cycle B <-> D not found");
    assert!(has_a_b_c, "Overlapping 3-node cycle A -> B -> C not found");
}

// =============================================================================
// 6. Type-Only vs Runtime Cycle Filtering
// =============================================================================

#[test]
fn test_type_only_vs_runtime_filtering() {
    let mut graph = CodeGraph::new();

    // Cycle 1: Purely type-only cycle (type_a.ts <-> type_b.ts)
    graph.add_or_get_node(GraphNode::file_node("types/user.ts"));
    graph.add_or_get_node(GraphNode::file_node("types/profile.ts"));
    graph
        .add_edge(
            "types/user.ts",
            "types/profile.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport).with_weight(1),
        )
        .unwrap();
    graph
        .add_edge(
            "types/profile.ts",
            "types/user.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport).with_weight(1),
        )
        .unwrap();

    // Cycle 2: Mixed runtime + type-only cycle (order.ts -> payment.ts [runtime], payment.ts -> order.ts [type-only])
    graph.add_or_get_node(GraphNode::file_node("domain/order.ts"));
    graph.add_or_get_node(GraphNode::file_node("domain/payment.ts"));
    graph
        .add_edge(
            "domain/order.ts",
            "domain/payment.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_weight(10),
        )
        .unwrap();
    graph
        .add_edge(
            "domain/payment.ts",
            "domain/order.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport).with_weight(1),
        )
        .unwrap();

    // Mode A: ignore_type_only = false (default) -> Both cycles are detected
    let config_all = CyclesConfig::default().with_ignore_type_only(false);
    let detector_all = CycleDetector::with_config(config_all);
    let cycles_all = detector_all.detect_cycles(&graph);
    assert_eq!(
        cycles_all.len(),
        2,
        "When ignore_type_only = false, all cycles must be reported"
    );

    // Mode B: ignore_type_only = true -> Pure type-only cycle is suppressed, mixed runtime cycle is kept
    let config_ignore = CyclesConfig::default().with_ignore_type_only(true);
    let detector_ignore = CycleDetector::with_config(config_ignore);
    let cycles_filtered = detector_ignore.detect_cycles(&graph);

    assert_eq!(
        cycles_filtered.len(),
        1,
        "When ignore_type_only = true, pure type-only cycle must be ignored"
    );
    let retained = &cycles_filtered[0];
    assert!(retained.files.contains(&"domain/order.ts".to_string()));
    assert!(retained.files.contains(&"domain/payment.ts".to_string()));
    assert!(
        !retained.is_type_only,
        "Retained cycle must be flagged as runtime cycle"
    );

    // Break point should suggest the type-only edge in the mixed cycle
    let bp = retained
        .break_point
        .as_ref()
        .expect("break point suggested");
    assert_eq!(bp.from, "domain/payment.ts");
    assert_eq!(bp.to, "domain/order.ts");
    assert_eq!(bp.kind, DependencyKind::TypeOnlyImport);
    assert!(bp.reason.contains("Type-only import candidate"));
}

// =============================================================================
// 7. Cycle Depth Limits (max_depth)
// =============================================================================

#[test]
fn test_cycle_max_depth_limit() {
    let mut graph = CodeGraph::new();

    // 2-node cycle: A <-> B (length 2)
    graph.add_or_get_node(GraphNode::file_node("src/a.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/b.ts"));
    graph
        .add_edge(
            "src/a.ts",
            "src/b.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/b.ts",
            "src/a.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // 4-node cycle: K -> L -> M -> N -> K (length 4)
    let files = ["src/k.ts", "src/l.ts", "src/m.ts", "src/n.ts"];
    for f in &files {
        graph.add_or_get_node(GraphNode::file_node(*f));
    }
    graph
        .add_edge(
            "src/k.ts",
            "src/l.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/l.ts",
            "src/m.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/m.ts",
            "src/n.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/n.ts",
            "src/k.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // max_depth = Some(2): Only 2-node cycle should be detected
    let detector_depth_2 =
        CycleDetector::with_config(CyclesConfig::default().with_max_depth(Some(2)));
    let cycles_2 = detector_depth_2.detect_cycles(&graph);
    assert_eq!(cycles_2.len(), 1);
    assert_eq!(cycles_2[0].length, 2);

    // max_depth = Some(4): Both cycles should be detected
    let detector_depth_4 =
        CycleDetector::with_config(CyclesConfig::default().with_max_depth(Some(4)));
    let cycles_4 = detector_depth_4.detect_cycles(&graph);
    assert_eq!(cycles_4.len(), 2);
}

// =============================================================================
// 8. Performance Verification: Sub-20ms on 50,000-Edge Graph
// =============================================================================

#[test]
fn test_performance_50000_edge_graph() {
    let mut graph = CodeGraph::new();

    // Construct 10,000 nodes across 5 layers (2,000 nodes per layer)
    const NODE_COUNT: usize = 10_000;
    for i in 0..NODE_COUNT {
        let id = format!("file_{:05}.rs", i);
        graph.add_or_get_node(GraphNode::file_node(&id));
    }

    // Add 49,990 forward edges in an acyclic layered DAG structure
    let edge_runtime = GraphEdge::new(DependencyKind::RuntimeImport);
    for i in 0..49_990 {
        let src_idx = i % 8000;
        let dst_idx = 8000 + (i % 2000);
        let src = format!("file_{:05}.rs", src_idx);
        let dst = format!("file_{:05}.rs", dst_idx);
        graph.add_edge(&src, &dst, edge_runtime.clone()).unwrap();
    }

    // Add 10 specific back-edges creating exactly 10 distinct 2-node circular dependencies
    for k in 0..10 {
        let src = format!("file_{:05}.rs", 8000 + k);
        let dst = format!("file_{:05}.rs", k);
        let span = make_span(k + 1, 1, 15);
        let illegal_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span);
        graph.add_edge(&src, &dst, illegal_edge).unwrap();
    }

    assert_eq!(graph.edge_count(), 50_000);

    let detector = CycleDetector::new();

    // Warm-up iteration
    let _ = detector.detect_cycles(&graph);

    // Benchmark execution time
    let start = Instant::now();
    let cycles = detector.detect_cycles(&graph);
    let elapsed = start.elapsed();

    // Assert sub-20ms requirement (allow 60ms in unoptimized debug build under concurrent test runner)
    let threshold = if cfg!(debug_assertions) {
        Duration::from_millis(60)
    } else {
        Duration::from_millis(20)
    };
    assert!(
        elapsed < threshold,
        "Cycle detection took {:?}, exceeding threshold on 50,000-edge graph!",
        elapsed
    );

    // Verify all 10 cycles were found
    assert_eq!(
        cycles.len(),
        10,
        "Expected exactly 10 cycles, found {}",
        cycles.len()
    );
}

// =============================================================================
// 9. RuleEngine Integration and Inline/File Suppression
// =============================================================================

#[test]
fn test_rule_engine_cycle_detection_and_suppression() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("application", vec!["src/application/**".to_string()]),
    ];

    let config = ArchonConfig {
        layers,
        cycles: CyclesConfig::default().with_severity(RuleSeverity::Error),
        ..Default::default()
    };

    let mut engine = RuleEngine::new(config).unwrap();
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("src/application/service.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/entity.ts"));

    // Circular dependency: service -> entity -> service
    let span_a = make_span(10, 1, 30);
    let span_b = make_span(25, 1, 30);

    graph
        .add_edge(
            "src/application/service.ts",
            "src/domain/entity.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_a),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/entity.ts",
            "src/application/service.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span_b),
        )
        .unwrap();

    // 1. Without suppression: violation flagged
    let violations = engine.check_cycles(&graph);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].severity, RuleSeverity::Error);
    assert_eq!(violations[0].from_file(), "src/application/service.ts");

    let generic_violations = engine.check_cycle_violations(&graph);
    assert_eq!(generic_violations.len(), 1);
    assert!(generic_violations[0].is_cycle());

    let summary = engine.summary(&generic_violations);
    assert_eq!(summary.errors, 1);
    assert_eq!(summary.total, 1);
    assert!(!summary.is_clean());

    // 2. Add file suppression pragma to src/application/service.ts
    engine.parse_file_suppressions(
        "src/application/service.ts",
        "// archon-ignore-file: cycles\nimport { entity } from '../domain/entity';\n",
    );

    let suppressed_cycles = engine.check_cycles(&graph);
    assert!(
        suppressed_cycles.is_empty(),
        "Cycle violation should be suppressed by file-level pragma"
    );

    // 3. Test line suppression
    engine.clear_suppressions();
    engine.parse_file_suppressions(
        "src/application/service.ts",
        "// archon-ignore-line: cycles\nimport { entity } from '../domain/entity';\n",
    );

    // If line 1 is suppressed but call site is line 10, should still be active
    let unsuppressed_line = engine.check_cycles(&graph);
    assert_eq!(unsuppressed_line.len(), 1);

    // When line matches call site (line 10), it should be suppressed
    engine.clear_suppressions();
    engine.parse_file_suppressions(
        "src/application/service.ts",
        "// Line 1\n// Line 2\n// Line 3\n// Line 4\n// Line 5\n// Line 6\n// Line 7\n// Line 8\n// Line 9\nimport { entity } from '../domain/entity'; // archon-ignore-line: cycles\n",
    );
    let suppressed_line = engine.check_cycles(&graph);
    assert!(
        suppressed_line.is_empty(),
        "Cycle violation should be suppressed by matching line directive"
    );
}

// =============================================================================
// 10. Exact Call-Site Spans and Diagnostic Formatting
// =============================================================================

#[test]
fn test_exact_call_site_locations_and_break_point_metadata() {
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::file_node("pkg/alpha.ts"));
    graph.add_or_get_node(GraphNode::file_node("pkg/beta.ts"));

    let span_a = make_span(7, 3, 18);
    let span_b = make_span(88, 12, 14);

    graph
        .add_edge(
            "pkg/alpha.ts",
            "pkg/beta.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(span_a)
                .with_weight(5),
        )
        .unwrap();

    graph
        .add_edge(
            "pkg/beta.ts",
            "pkg/alpha.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport)
                .with_call_site(span_b)
                .with_weight(1),
        )
        .unwrap();

    let detector = CycleDetector::new();
    let violations = detector.check_cycles(&graph);

    assert_eq!(violations.len(), 1);
    let v = &violations[0];

    assert_eq!(v.from_file(), "pkg/alpha.ts");
    assert_eq!(v.line(), Some(7));
    assert_eq!(v.column(), Some(3));
    assert_eq!(v.span(), Some(&span_a));

    let bp = v.break_point().expect("break point exists");
    assert_eq!(bp.from, "pkg/beta.ts");
    assert_eq!(bp.to, "pkg/alpha.ts");
    assert_eq!(bp.line, Some(88));
    assert_eq!(bp.column, Some(12));
    assert_eq!(bp.span, Some(span_b));

    // Verify top-level Violation wrapper methods
    let generic = archon_core::rules::Violation::from(v.clone());
    assert!(generic.is_cycle());
    assert!(!generic.is_suppression());
    assert_eq!(generic.file_path(), "pkg/alpha.ts");
    assert_eq!(generic.line(), Some(7));
    assert_eq!(generic.column(), Some(3));
    assert_eq!(generic.rule_name(), Some("cycles"));

    let as_c = generic.as_cycle().expect("as_cycle succeeds");
    assert_eq!(as_c.files.len(), 2);
}

#[test]
fn test_ignore_type_only_does_not_mask_runtime_cycles_or_self_loops() {
    // 1. Short pure type-only cycle A <-> B must NOT mask longer runtime cycle A -> B -> C -> A
    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/a.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/b.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/c.ts"));

    graph
        .add_edge(
            "src/a.ts",
            "src/b.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();
    // Short type-only return edge B -> A
    graph
        .add_edge(
            "src/b.ts",
            "src/a.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();
    // Longer runtime path B -> C -> A (mixed cycle A -> B -> C -> A)
    graph
        .add_edge(
            "src/b.ts",
            "src/c.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/c.ts",
            "src/a.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let detector = CycleDetector::with_config(CyclesConfig::default().with_ignore_type_only(true));
    let cycles = detector.detect_cycles(&graph);
    assert_eq!(
        cycles.len(),
        1,
        "Longer runtime/mixed cycle must not be masked by shorter type-only cycle"
    );
    assert_eq!(cycles[0].length, 3);
    assert!(!cycles[0].is_type_only);

    // 2. Parallel self-loop edges (TypeOnlyImport + RuntimeImport): runtime self-loop must still be detected
    let mut self_graph = CodeGraph::new();
    self_graph.add_or_get_node(GraphNode::file_node("src/self.ts"));
    self_graph
        .add_edge(
            "src/self.ts",
            "src/self.ts",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();
    self_graph
        .add_edge(
            "src/self.ts",
            "src/self.ts",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let self_cycles = detector.detect_cycles(&self_graph);
    assert_eq!(self_cycles.len(), 1, "Runtime self-loop must be detected");
    assert_eq!(self_cycles[0].length, 1);
    assert!(!self_cycles[0].is_type_only);
}
