use std::sync::atomic::{AtomicUsize, Ordering};

use archon_core::baseline::{
    compare, create_baseline, load_baseline, prune, save_baseline, to_json_string, BaselineStore,
    DEFAULT_BASELINE_PATH,
};
use archon_core::config::{ArchonConfig, LayerDefinition, RuleDefinition, RuleSeverity};
use archon_core::error::ArchonError;
use archon_core::graph::edge::GraphEdge;
use archon_core::graph::node::GraphNode;
use archon_core::graph::CodeGraph;
use archon_core::rules::violation::{
    BoundaryViolation, CycleViolation, PublicApiViolation, SuppressionViolation, Violation,
};
use archon_core::rules::RuleEngine;
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn unique_test_path(prefix: &str) -> std::path::PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
    let tmp = std::env::temp_dir();
    tmp.join(format!(
        "archon_test_{}_{}_{}.todo.json",
        prefix,
        std::process::id(),
        id
    ))
}

fn sample_boundary_violation(
    rule_name: &str,
    from_file: &str,
    to_file: &str,
    symbol: &str,
    line: usize,
) -> Violation {
    let span = Span::new(
        Position::new(line, 1, (line - 1) * 40),
        Position::new(line, 25, (line - 1) * 40 + 24),
    );
    BoundaryViolation::new(
        "domain",
        "infrastructure",
        from_file,
        RuleSeverity::Error,
        format!("Illegal dependency from {} to {}", from_file, to_file),
    )
    .with_rule_name(rule_name)
    .with_to_file(to_file)
    .with_target_symbol(symbol)
    .with_span(span)
    .into()
}

fn sample_public_api_violation(
    from_file: &str,
    to_file: &str,
    symbol: &str,
    line: usize,
) -> Violation {
    PublicApiViolation::new(
        from_file,
        RuleSeverity::Error,
        format!("Deep import of internal symbol '{}'", symbol),
    )
    .with_to_file(to_file)
    .with_target_symbol(symbol)
    .with_coordinates(line, 5)
    .into()
}

fn sample_suppression_violation(file: &str, line: usize) -> Violation {
    SuppressionViolation::new(
        file,
        line,
        "archon-ignore-line",
        "Missing mandatory justification reason",
    )
    .with_column(1)
    .into()
}

#[test]
fn test_baseline_creation_deterministic_and_sorted() {
    let v1 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/user.rs",
        "src/infra/db.rs",
        "DbPool",
        45,
    );
    let v2 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/account.rs",
        "src/infra/cache.rs",
        "RedisClient",
        10,
    );
    let v3 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/account.rs",
        "src/infra/db.rs",
        "Query",
        5,
    );

    // Provide violations in non-alphabetical / non-sorted order
    let violations = vec![v1, v2, v3];
    let store = create_baseline(&violations);

    assert_eq!(store.version, 1);
    assert_eq!(store.len(), 3);
    assert_eq!(store.metadata.total_violations, 3);
    assert_eq!(
        store.metadata.tool_version.as_deref(),
        Some(env!("CARGO_PKG_VERSION"))
    );

    // Verify sorted order: src/domain/account.rs:5, src/domain/account.rs:10, src/domain/user.rs:45
    assert_eq!(store.violations[0].source_file, "src/domain/account.rs");
    assert_eq!(store.violations[0].line, Some(5));
    assert_eq!(store.violations[1].source_file, "src/domain/account.rs");
    assert_eq!(store.violations[1].line, Some(10));
    assert_eq!(store.violations[2].source_file, "src/domain/user.rs");
    assert_eq!(store.violations[2].line, Some(45));

    // Verify determinism: re-serializing multiple times yields identical JSON
    let json1 = to_json_string(&store).expect("serializes to json");
    let json2 = to_json_string(&store).expect("serializes to json");
    assert_eq!(json1, json2);

    // Verify JSON contains expected root keys and fields
    assert!(json1.contains("\"version\": 1"));
    assert!(json1.contains("\"total_violations\": 3"));
    assert!(json1.contains("\"fingerprint\":"));
    assert!(json1.contains("\"source_file\": \"src/domain/account.rs\""));
}

#[test]
fn test_subsequent_identical_violations_100_percent_baselined() {
    let v1 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbPool",
        15,
    );
    let v2 = sample_public_api_violation(
        "src/app/checkout.rs",
        "src/core/internal/crypto.rs",
        "sha256",
        28,
    );
    let violations = vec![v1.clone(), v2.clone()];

    let store = BaselineStore::from_violations(&violations);
    let comparison = store.compare(&violations);

    assert_eq!(comparison.baselined_count(), 2);
    assert_eq!(comparison.net_new_count(), 0);
    assert_eq!(comparison.stale_count(), 0);
    assert!(comparison.is_clean());
    assert!(!comparison.has_net_new());
    assert!(!comparison.has_stale());
    assert_eq!(comparison.total_active(), 2);

    let display = comparison.to_string();
    assert!(display.contains("2 baselined"));
    assert!(display.contains("0 net-new"));
    assert!(display.contains("0 stale"));
}

#[test]
fn test_net_new_violation_detection() {
    let legacy_v1 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbPool",
        15,
    );
    let store = BaselineStore::from_violations(std::slice::from_ref(&legacy_v1));

    // Developer introduces a new forbidden dependency
    let new_v2 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/payment.rs",
        "src/infra/stripe.rs",
        "StripeClient",
        42,
    );

    let active_violations = vec![legacy_v1, new_v2.clone()];
    let comparison = compare(&store, &active_violations);

    assert_eq!(comparison.baselined_count(), 1);
    assert_eq!(comparison.net_new_count(), 1);
    assert_eq!(comparison.stale_count(), 0);
    assert!(!comparison.is_clean());
    assert!(comparison.has_net_new());

    assert_eq!(comparison.net_new[0].file_path(), "src/domain/payment.rs");
    assert_eq!(comparison.net_new[0].line(), Some(42));
}

#[test]
fn test_stale_violation_detection() {
    let v1 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbPool",
        15,
    );
    let v2 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/invoice.rs",
        "src/infra/pdf.rs",
        "PdfRenderer",
        30,
    );

    let store = BaselineStore::from_violations(&[v1.clone(), v2]);

    // Developer refactored and fixed invoice.rs, leaving only order.rs active
    let active_violations = vec![v1];
    let comparison = compare(&store, &active_violations);

    assert_eq!(comparison.baselined_count(), 1);
    assert_eq!(comparison.net_new_count(), 0);
    assert_eq!(comparison.stale_count(), 1);
    assert!(comparison.is_clean());
    assert!(comparison.has_stale());

    assert_eq!(comparison.stale[0].source_file, "src/domain/invoice.rs");
    assert_eq!(comparison.stale[0].line, Some(30));
}

#[test]
fn test_line_shift_tolerance() {
    let original_v = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbConnection",
        12,
    );
    let store = BaselineStore::from_violations(&[original_v]);

    // 15 lines of comments or header imports were inserted above the violation in code
    let shifted_v = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbConnection",
        27,
    );

    let comparison = compare(&store, &[shifted_v]);

    // Line shifted by 15 lines, but fingerprint matches identically
    assert_eq!(comparison.baselined_count(), 1);
    assert_eq!(comparison.net_new_count(), 0);
    assert_eq!(comparison.stale_count(), 0);
    assert!(comparison.is_clean());
}

#[test]
fn test_line_shift_multiple_violations_closest_match() {
    // Two identical violations in the same file at different lines
    let v_line10 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbConnection",
        10,
    );
    let v_line50 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbConnection",
        50,
    );

    let store = BaselineStore::from_violations(&[v_line10, v_line50]);

    // Code edit: line 10 shifted to line 12. Line 50 was deleted/fixed.
    let active_line12 = sample_boundary_violation(
        "Domain Isolation",
        "src/domain/order.rs",
        "src/infra/db.rs",
        "DbConnection",
        12,
    );

    let comparison = compare(&store, &[active_line12]);

    assert_eq!(comparison.baselined_count(), 1);
    assert_eq!(comparison.net_new_count(), 0);
    assert_eq!(comparison.stale_count(), 1);

    // Stale violation should be the one from line 50
    assert_eq!(comparison.stale[0].line, Some(50));
}

#[test]
fn test_pruning_removes_stale_entries() {
    let v1 = sample_boundary_violation("Rule1", "src/a.rs", "src/b.rs", "Foo", 10);
    let v2 = sample_boundary_violation("Rule2", "src/c.rs", "src/d.rs", "Bar", 20);
    let v3 = sample_boundary_violation("Rule3", "src/e.rs", "src/f.rs", "Baz", 30);

    let mut store = BaselineStore::from_violations(&[v1.clone(), v2.clone(), v3]);
    assert_eq!(store.len(), 3);

    // v3 was resolved in code; only v1 and v2 remain
    let active = vec![v1, v2];
    let pruned = prune(&mut store, &active);

    assert_eq!(pruned.len(), 1);
    assert_eq!(pruned[0].source_file, "src/e.rs");
    assert_eq!(pruned[0].line, Some(30));

    // Store is updated in place
    assert_eq!(store.len(), 2);
    assert_eq!(store.metadata.total_violations, 2);

    // Subsequent comparison against updated store has zero stale and 100% baselined
    let comparison = compare(&store, &active);
    assert_eq!(comparison.baselined_count(), 2);
    assert_eq!(comparison.net_new_count(), 0);
    assert_eq!(comparison.stale_count(), 0);
}

#[test]
fn test_roundtrip_json_serialization() {
    let v1 = sample_boundary_violation("Rule1", "src/a.rs", "src/b.rs", "SymbolA", 10);
    let v2 = sample_public_api_violation("src/c.rs", "src/d.rs", "SymbolB", 25);
    let v3 = sample_suppression_violation("src/e.rs", 40);

    let cycle = CycleViolation::new(
        vec!["src/mod1.rs".into(), "src/mod2.rs".into()],
        Vec::new(),
        RuleSeverity::Error,
        "Circular dependency between mod1 and mod2",
    );
    let v4: Violation = cycle.into();

    let mut store = BaselineStore::from_violations(&[v1, v2, v3, v4]);
    store.metadata.timestamp = Some("2026-10-15T18:00:00Z".to_string());

    let json = store.to_json_string().expect("serializes to json");
    let deserialized = BaselineStore::from_json_str(&json).expect("deserializes from json");

    assert_eq!(store.version, deserialized.version);
    assert_eq!(store.metadata, deserialized.metadata);
    assert_eq!(store.violations, deserialized.violations);
    assert_eq!(store, deserialized);
}

#[test]
fn test_disk_file_loading_and_saving() {
    let tmp_path = unique_test_path("roundtrip");

    let v1 = sample_boundary_violation("RuleA", "src/foo.rs", "src/bar.rs", "A", 1);
    let v2 = sample_boundary_violation("RuleB", "src/baz.rs", "src/qux.rs", "B", 2);
    let original = BaselineStore::from_violations(&[v1, v2]);

    // Save baseline to disk
    save_baseline(&original, &tmp_path).expect("saves to disk");
    assert!(tmp_path.exists());

    // Load baseline from disk
    let loaded = load_baseline(&tmp_path).expect("loads from disk");
    assert_eq!(original, loaded);

    // Save with method on BaselineStore
    let tmp_path2 = unique_test_path("method_save");
    original
        .save_to_file(&tmp_path2)
        .expect("save_to_file works");
    let loaded2 = BaselineStore::from_file(&tmp_path2).expect("from_file works");
    assert_eq!(original, loaded2);

    // Cleanup
    let _ = std::fs::remove_file(&tmp_path);
    let _ = std::fs::remove_file(&tmp_path2);
}

#[test]
fn test_rule_engine_evaluate_with_baseline() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("infrastructure", vec!["src/infra/**".to_string()]),
    ];
    let rules = vec![
        RuleDefinition::deny("domain", vec!["infrastructure".to_string()])
            .with_name("Domain Isolation"),
    ];

    let config = ArchonConfig {
        layers,
        rules,
        ..Default::default()
    };

    let engine = RuleEngine::new(config).expect("creates rule engine");

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/order.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.rs"));

    let span = Span::new(Position::new(10, 1, 100), Position::new(10, 20, 119));
    let bad_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span);
    graph
        .add_edge("src/domain/order.rs", "src/infra/db.rs", bad_edge)
        .unwrap();

    // Raw evaluation yields 1 violation
    let raw_violations = engine.evaluate(&graph);
    assert_eq!(raw_violations.len(), 1);

    // Create baseline from this active violation snapshot
    let baseline = BaselineStore::from_violations(&raw_violations);

    // Evaluate with baseline suppresses the existing violation
    let comparison = engine.evaluate_with_baseline(&graph, &baseline);
    assert_eq!(comparison.baselined_count(), 1);
    assert_eq!(comparison.net_new_count(), 0);
    assert_eq!(comparison.stale_count(), 0);
    assert!(comparison.is_clean());

    let filtered = engine.evaluate_filtered_by_baseline(&graph, &baseline);
    assert!(filtered.is_empty());

    // Introduce a new violation into the graph
    graph.add_or_get_node(GraphNode::file_node("src/infra/cache.rs"));
    let span2 = Span::new(Position::new(15, 1, 200), Position::new(15, 25, 224));
    let bad_edge2 = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span2);
    graph
        .add_edge("src/domain/order.rs", "src/infra/cache.rs", bad_edge2)
        .unwrap();

    let comparison2 = engine.evaluate_with_baseline(&graph, &baseline);
    assert_eq!(comparison2.baselined_count(), 1);
    assert_eq!(comparison2.net_new_count(), 1);
    assert_eq!(comparison2.stale_count(), 0);
    assert!(!comparison2.is_clean());

    let filtered2 = engine.evaluate_filtered_by_baseline(&graph, &baseline);
    assert_eq!(filtered2.len(), 1);
    assert_eq!(filtered2[0].line(), Some(15));
}

#[test]
fn test_empty_baseline_and_empty_violations() {
    let empty_store = BaselineStore::new();
    assert!(empty_store.is_empty());
    assert_eq!(empty_store.len(), 0);
    assert_eq!(DEFAULT_BASELINE_PATH, "archon.todo.json");

    // Both empty -> clean
    let comp1 = compare(&empty_store, &[]);
    assert!(comp1.is_clean());
    assert_eq!(comp1.total_active(), 0);

    // Non-empty active vs empty baseline -> all net_new
    let v = sample_boundary_violation("R", "a.rs", "b.rs", "S", 1);
    let comp2 = compare(&empty_store, std::slice::from_ref(&v));
    assert_eq!(comp2.baselined_count(), 0);
    assert_eq!(comp2.net_new_count(), 1);
    assert_eq!(comp2.stale_count(), 0);
    assert!(!comp2.is_clean());

    // Non-empty baseline vs empty active -> all stale
    let store_with_v = BaselineStore::from_violations(&[v]);
    let comp3 = compare(&store_with_v, &[]);
    assert_eq!(comp3.baselined_count(), 0);
    assert_eq!(comp3.net_new_count(), 0);
    assert_eq!(comp3.stale_count(), 1);
    assert!(comp3.is_clean());
}

#[test]
fn test_malformed_json_error_handling() {
    let bad_json = "{ version: 1, invalid_json }";
    let err = BaselineStore::from_json_str(bad_json).expect_err("should fail parsing");
    match err {
        ArchonError::BaselineError(msg) => {
            assert!(msg.contains("Failed to parse baseline JSON"));
        }
        _ => panic!("Expected BaselineError, got: {:?}", err),
    }
}
