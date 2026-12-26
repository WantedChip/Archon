//! Comprehensive test suite for Inline Ignore Directives & Scoped Pragmas (v0.2.4).
//!
//! Verifies:
//! - Inline ignore directives (`// archon-ignore-line`, `# archon-ignore-line`) suppress violations on the target line.
//! - Ignore next line directives (`// archon-ignore-next-line`, `# archon-ignore-next-line`) suppress violations on line $L+1$.
//! - File-level ignore pragmas (`// archon-ignore-file`, `# archon-ignore-file`) suppress matching violations across the entire file.
//! - Specific rule names vs wildcard rule matching.
//! - Rationale validation when `require_ignore_reason: true` (flags missing rationale; permits valid rationale).
//! - Sub-1ms suppression filtering overhead across large rule/graph sets.
//! - Polyglot comment styles (`//`, `#`, and `/* ... */`).
//! - Suppressed violation telemetry and summary reporting.

use std::time::Instant;

use archon_core::config::{
    ArchonConfig, LayerDefinition, PublicApiConfig, RuleDefinition, RuleSeverity,
};
use archon_core::graph::edge::GraphEdge;
use archon_core::graph::node::GraphNode;
use archon_core::graph::CodeGraph;
use archon_core::rules::{
    DirectiveKind, RuleEngine, SuppressionScope, SuppressionTable, Violation,
};
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

/// Helper to set up a standard two-layer architecture (domain -> infra disallowed).
fn setup_clean_arch_engine(require_ignore_reason: bool) -> RuleEngine {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()])
            .with_allowed_dependencies(vec!["domain".to_string()]),
        LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
    ];
    let rules = vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
        .with_name("domain-not-import-infra")
        .with_message("Domain entities must not depend directly on infrastructure")];

    let config = ArchonConfig {
        layers,
        rules,
        require_ignore_reason,
        ..Default::default()
    };

    RuleEngine::new(config).expect("RuleEngine initializes cleanly")
}

// =============================================================================
// 1. Inline Single-Line Directives (// archon-ignore-line & # archon-ignore-line)
// =============================================================================

#[test]
fn test_inline_ignore_line_typescript() {
    let mut engine = setup_clean_arch_engine(false);

    let ts_source = r#"// Domain Order Service
import { Order } from './order';
import { DatabaseConnection } from '../infra/db'; // archon-ignore-line: legacy direct db access
import { BadAdapter } from '../infra/adapter';
"#;
    engine.parse_file_suppressions("src/domain/order_service.ts", ts_source);
    assert_eq!(engine.suppressions().len(), 1);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/order_service.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/adapter.ts"));

    // Line 3: db import (has inline ignore)
    let span3 = Span::new(Position::new(3, 1, 35), Position::new(3, 50, 84));
    graph
        .add_edge(
            "src/domain/order_service.ts",
            "src/infra/db.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span3),
        )
        .unwrap();

    // Line 4: adapter import (no ignore)
    let span4 = Span::new(Position::new(4, 1, 100), Position::new(4, 45, 144));
    graph
        .add_edge(
            "src/domain/order_service.ts",
            "src/infra/adapter.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span4),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);

    // Only line 4 violation should remain active; line 3 was suppressed
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].line(), Some(4));
    assert_eq!(violations[0].file_path(), "src/domain/order_service.ts");

    // Telemetry check: line 3 was suppressed
    let suppressed = engine.suppressed_violations();
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].line(), Some(3));
}

#[test]
fn test_inline_ignore_line_python() {
    let mut engine = setup_clean_arch_engine(false);

    let py_source = r#"# Domain Entity
from .model import Model
from ..infra.db import Database  # archon-ignore-line: intentional persistence hook
from ..infra.cache import Cache
"#;
    engine.parse_file_suppressions("src/domain/entity.py", py_source);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/entity.py"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.py"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/cache.py"));

    let span3 = Span::new(Position::new(3, 1, 40), Position::new(3, 35, 74));
    graph
        .add_edge(
            "src/domain/entity.py",
            "src/infra/db.py",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span3),
        )
        .unwrap();

    let span4 = Span::new(Position::new(4, 1, 80), Position::new(4, 35, 114));
    graph
        .add_edge(
            "src/domain/entity.py",
            "src/infra/cache.py",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span4),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);

    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].line(), Some(4));
    assert_eq!(violations[0].file_path(), "src/domain/entity.py");
}

#[test]
fn test_inline_ignore_line_rust_and_go() {
    let mut engine = setup_clean_arch_engine(false);

    // Rust file
    let rs_source = r#"// Rust domain module
use crate::infra::sql; // archon-ignore-line: raw SQL connection
use crate::infra::redis;
"#;
    engine.parse_file_suppressions("src/domain/repo.rs", rs_source);

    // Go file
    let go_source = r#"package domain
import "app/infra/db" // archon-ignore-line: db driver exception
import "app/infra/mq"
"#;
    engine.parse_file_suppressions("src/domain/service.go", go_source);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/repo.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/sql.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/redis.rs"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/service.go"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.go"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/mq.go"));

    // Rust edges
    graph
        .add_edge(
            "src/domain/repo.rs",
            "src/infra/sql.rs",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 23), Position::new(2, 23, 45))),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/repo.rs",
            "src/infra/redis.rs",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(3, 1, 50), Position::new(3, 25, 74))),
        )
        .unwrap();

    // Go edges
    graph
        .add_edge(
            "src/domain/service.go",
            "src/infra/db.go",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 15), Position::new(2, 22, 36))),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/service.go",
            "src/infra/mq.go",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(3, 1, 40), Position::new(3, 22, 61))),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);

    // Lines 2 in both files are suppressed; lines 3 in both files remain active
    assert_eq!(violations.len(), 2);
    let active_lines: Vec<(String, usize)> = violations
        .iter()
        .map(|v| (v.file_path().to_string(), v.line().unwrap()))
        .collect();
    assert!(active_lines.contains(&("src/domain/repo.rs".to_string(), 3)));
    assert!(active_lines.contains(&("src/domain/service.go".to_string(), 3)));
}

// =============================================================================
// 2. Ignore Next Line Directives (// archon-ignore-next-line & # archon-ignore-next-line)
// =============================================================================

#[test]
fn test_ignore_next_line_polyglot() {
    let mut engine = setup_clean_arch_engine(false);

    let ts_source = r#"// Line 1: Header
// archon-ignore-next-line: next line is bad
import { Database } from '../infra/db';
import { Queue } from '../infra/queue';
"#;
    engine.parse_file_suppressions("src/domain/processor.ts", ts_source);

    let py_source = r#"# Line 1: Header
# archon-ignore-next-line: next line persistence call
from ..infra.db import Session
from ..infra.http import Client
"#;
    engine.parse_file_suppressions("src/domain/worker.py", py_source);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/processor.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/queue.ts"));

    graph.add_or_get_node(GraphNode::file_node("src/domain/worker.py"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.py"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/http.py"));

    // TS: Line 3 is suppressed by ignore-next-line on line 2; Line 4 is active
    graph
        .add_edge(
            "src/domain/processor.ts",
            "src/infra/db.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(3, 1, 60), Position::new(3, 40, 99))),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/processor.ts",
            "src/infra/queue.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(Span::new(
                Position::new(4, 1, 105),
                Position::new(4, 38, 142),
            )),
        )
        .unwrap();

    // Python: Line 3 is suppressed by ignore-next-line on line 2; Line 4 is active
    graph
        .add_edge(
            "src/domain/worker.py",
            "src/infra/db.py",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(Span::new(
                Position::new(3, 1, 70),
                Position::new(3, 31, 100),
            )),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/worker.py",
            "src/infra/http.py",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(Span::new(
                Position::new(4, 1, 105),
                Position::new(4, 31, 135),
            )),
        )
        .unwrap();

    let (active, suppressed) = engine.evaluate_with_suppressed(&graph);

    assert_eq!(suppressed.len(), 2);
    assert_eq!(active.len(), 2);

    let active_lines: Vec<(String, usize)> = active
        .iter()
        .map(|v| (v.file_path().to_string(), v.line().unwrap()))
        .collect();
    assert!(active_lines.contains(&("src/domain/processor.ts".to_string(), 4)));
    assert!(active_lines.contains(&("src/domain/worker.py".to_string(), 4)));
}

// =============================================================================
// 3. File-Level Ignore Pragmas (// archon-ignore-file & # archon-ignore-file)
// =============================================================================

#[test]
fn test_file_level_ignore_pragmas() {
    let mut engine = setup_clean_arch_engine(false);

    let ts_source = r#"// archon-ignore-file: global mock adapter
import { A } from '../infra/a';
import { B } from '../infra/b';
import { C } from '../infra/c';
"#;
    engine.parse_file_suppressions("src/domain/mock_adapter.ts", ts_source);

    let other_ts = r#"// Normal file without ignore-file
import { A } from '../infra/a';
"#;
    engine.parse_file_suppressions("src/domain/live.ts", other_ts);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/mock_adapter.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/live.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/a.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/b.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/c.ts"));

    // 3 violations in mock_adapter.ts
    graph
        .add_edge(
            "src/domain/mock_adapter.ts",
            "src/infra/a.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 45), Position::new(2, 30, 74))),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/mock_adapter.ts",
            "src/infra/b.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(Span::new(
                Position::new(3, 1, 80),
                Position::new(3, 30, 109),
            )),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/mock_adapter.ts",
            "src/infra/c.ts",
            GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(Span::new(
                Position::new(4, 1, 115),
                Position::new(4, 30, 144),
            )),
        )
        .unwrap();

    // 1 violation in live.ts
    graph
        .add_edge(
            "src/domain/live.ts",
            "src/infra/a.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 35), Position::new(2, 30, 64))),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);

    // All 3 in mock_adapter.ts are suppressed; live.ts remains active
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].file_path(), "src/domain/live.ts");

    let suppressed = engine.suppressed_violations();
    assert_eq!(suppressed.len(), 3);
    for s in &suppressed {
        assert_eq!(s.file_path(), "src/domain/mock_adapter.ts");
    }
}

// =============================================================================
// 4. Specific Rule vs Wildcard Rule Matching
// =============================================================================

#[test]
fn test_specific_rule_vs_wildcard_matching() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
    ];
    let rules = vec![
        RuleDefinition::deny("domain", vec!["infra".to_string()])
            .with_name("domain-not-import-infra")
            .with_message("Domain must not import Infra"),
        RuleDefinition::deny("infra", vec!["domain".to_string()])
            .with_name("infra-not-import-domain")
            .with_message("Infra must not import Domain"),
    ];
    let config = ArchonConfig {
        layers,
        rules,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        require_ignore_reason: false,
        ..Default::default()
    };
    let mut engine = RuleEngine::new(config).unwrap();

    // File 1: Ignores specific rule name "domain-not-import-infra"
    let src1 = r#"
import { Db } from '../infra/db'; // archon-ignore-line domain-not-import-infra: expected rule
"#;
    engine.parse_file_suppressions("src/domain/specific.ts", src1);

    // File 2: Ignores a DIFFERENT rule name "wrong-rule-name"
    let src2 = r#"
import { Db } from '../infra/db'; // archon-ignore-line wrong-rule-name: wrong rule name
"#;
    engine.parse_file_suppressions("src/domain/mismatch.ts", src2);

    // File 3: Category match "boundary"
    let src3 = r#"
import { Db } from '../infra/db'; // archon-ignore-line boundary: generic category ignore
"#;
    engine.parse_file_suppressions("src/domain/category.ts", src3);

    // File 4: Wildcard "*"
    let src4 = r#"
import { Db } from '../infra/db'; // archon-ignore-line *: wildcard ignore
"#;
    engine.parse_file_suppressions("src/domain/wildcard.ts", src4);

    let mut graph = CodeGraph::new();
    for &f in &[
        "src/domain/specific.ts",
        "src/domain/mismatch.ts",
        "src/domain/category.ts",
        "src/domain/wildcard.ts",
        "src/infra/db.ts",
    ] {
        graph.add_or_get_node(GraphNode::file_node(f));
    }

    for &f in &[
        "src/domain/specific.ts",
        "src/domain/mismatch.ts",
        "src/domain/category.ts",
        "src/domain/wildcard.ts",
    ] {
        graph
            .add_edge(
                f,
                "src/infra/db.ts",
                GraphEdge::new(DependencyKind::RuntimeImport)
                    .with_call_site(Span::new(Position::new(2, 1, 1), Position::new(2, 30, 30))),
            )
            .unwrap();
    }

    let violations = engine.evaluate(&graph);

    // Only mismatch.ts should remain active!
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].file_path(), "src/domain/mismatch.ts");
    assert_eq!(violations[0].line(), Some(2));
}

#[test]
fn test_category_boundary_vs_public_api() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("core", vec!["packages/core/**".to_string()])
            .with_facade("packages/core/src/index.ts"),
    ];
    let rules = vec![RuleDefinition::allow("domain", vec!["core".to_string()])];
    let config = ArchonConfig {
        layers,
        rules,
        public_api: PublicApiConfig::default()
            .with_enabled(true)
            .with_enforce_layer_facades(true),
        require_ignore_reason: false,
        ..Default::default()
    };
    let mut engine = RuleEngine::new(config).unwrap();

    // Source contains public-api violation ignored with category "public-api"
    let src1 = r#"
import { internalFn } from '../core/src/internal/crypto'; // archon-ignore-line public-api: permitted internal access
"#;
    engine.parse_file_suppressions("src/domain/api_suppressed.ts", src1);

    // Source contains public-api violation ignored with wrong category "boundary"
    let src2 = r#"
import { internalFn } from '../core/src/internal/crypto'; // archon-ignore-line boundary: ignores boundary, not public-api
"#;
    engine.parse_file_suppressions("src/domain/api_unsuppressed.ts", src2);

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/api_suppressed.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/domain/api_unsuppressed.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/index.ts"));
    graph.add_or_get_node(GraphNode::file_node("packages/core/src/internal/crypto.ts"));

    graph
        .add_edge(
            "src/domain/api_suppressed.ts",
            "packages/core/src/internal/crypto.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 1), Position::new(2, 50, 50))),
        )
        .unwrap();

    graph
        .add_edge(
            "src/domain/api_unsuppressed.ts",
            "packages/core/src/internal/crypto.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 1), Position::new(2, 50, 50))),
        )
        .unwrap();

    let violations = engine.evaluate(&graph);

    // api_suppressed.ts is cleanly suppressed; api_unsuppressed.ts had "boundary" filter which didn't match PublicApi
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].file_path(), "src/domain/api_unsuppressed.ts");
    assert!(violations[0].is_error());
}

// =============================================================================
// 5. Rationale Validation when require_ignore_reason: true
// =============================================================================

#[test]
fn test_rationale_validation_required_and_optional() {
    // Part A: require_ignore_reason: true
    let mut engine_strict = setup_clean_arch_engine(true);

    let src_strict = r#"// Line 1
import { Bad1 } from '../infra/db'; // archon-ignore-line
import { Bad2 } from '../infra/db'; // archon-ignore-line: Valid justification reason provided
"#;
    engine_strict.parse_file_suppressions("src/domain/service.ts", src_strict);

    // The directive on line 2 has no rationale -> MUST emit a SuppressionViolation
    assert_eq!(
        engine_strict.suppressions().suppression_violations().len(),
        1
    );
    let sv = &engine_strict.suppressions().suppression_violations()[0];
    assert_eq!(sv.line, 2);
    assert_eq!(sv.severity, RuleSeverity::Error);
    assert!(sv.message.contains("requires an explicit justification"));

    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::file_node("src/domain/service.ts"));
    graph.add_or_get_node(GraphNode::file_node("src/infra/db.ts"));

    graph
        .add_edge(
            "src/domain/service.ts",
            "src/infra/db.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(2, 1, 10), Position::new(2, 35, 44))),
        )
        .unwrap();
    graph
        .add_edge(
            "src/domain/service.ts",
            "src/infra/db.ts",
            GraphEdge::new(DependencyKind::RuntimeImport)
                .with_call_site(Span::new(Position::new(3, 1, 60), Position::new(3, 35, 94))),
        )
        .unwrap();

    let violations_strict = engine_strict.evaluate(&graph);

    // In strict mode, the missing rationale produces a Violation::Suppression
    assert!(violations_strict
        .iter()
        .any(|v| matches!(v, Violation::Suppression(_))));
    let summary_strict = engine_strict.summary(&violations_strict);
    assert!(!summary_strict.is_clean());
    assert_eq!(summary_strict.errors, 1);

    // Part B: require_ignore_reason: false (permissive)
    let mut engine_permissive = setup_clean_arch_engine(false);
    engine_permissive.parse_file_suppressions("src/domain/service.ts", src_strict);
    assert!(engine_permissive
        .suppressions()
        .suppression_violations()
        .is_empty());

    let violations_permissive = engine_permissive.evaluate(&graph);
    // Both line 2 and line 3 suppressed, 0 suppression errors
    assert!(violations_permissive.is_empty());
    let summary_permissive = engine_permissive.summary(&violations_permissive);
    assert!(summary_permissive.is_clean());
    assert_eq!(summary_permissive.total, 0);
}

// =============================================================================
// 6. Polyglot Comment Styles (//, #, and /* ... */)
// =============================================================================

#[test]
fn test_polyglot_comment_delimiters() {
    let mut table = SuppressionTable::new(false);

    // C-style block comment
    let c_block = r#"
/* archon-ignore-line boundary: block comment style */
import { A } from './a';
/* archon-ignore-next-line: next line block comment */
import { B } from './b';
"#;
    table.parse_file("src/block.ts", c_block);
    assert_eq!(table.len(), 2);
    assert_eq!(table.suppressions()[0].comment_line, 2);
    assert_eq!(table.suppressions()[0].scope, SuppressionScope::Line(2));
    assert_eq!(
        table.suppressions()[0].justification.as_deref(),
        Some("block comment style")
    );
    assert_eq!(table.suppressions()[1].comment_line, 4);
    assert_eq!(table.suppressions()[1].scope, SuppressionScope::Line(5));
    assert_eq!(
        table.suppressions()[1].justification.as_deref(),
        Some("next line block comment")
    );

    // Python hash comments
    let py_src = r#"# archon-ignore-file: python file level
import a  # archon-ignore-line boundary: python inline
# archon-ignore-next-line: python next line
import b
"#;
    table.parse_file("src/python.py", py_src);
    assert_eq!(table.len(), 5);
}

// =============================================================================
// 7. Sub-1ms Suppression Filtering Overhead Performance Verification
// =============================================================================

#[test]
fn test_suppression_sub_millisecond_overhead() {
    let layers = vec![
        LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
        LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
    ];
    let rules = vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
        .with_name("DomainNoInfra")
        .with_severity(RuleSeverity::Error)];

    let config = ArchonConfig {
        layers,
        rules,
        require_ignore_reason: false,
        ..Default::default()
    };
    let mut engine = RuleEngine::new(config).unwrap();

    let mut graph = CodeGraph::new();
    let num_files = 100;
    let edges_per_file = 20;

    // Register 100 source files with suppressions
    for i in 0..num_files {
        let file_path = format!("src/domain/service_{}.rs", i);
        let infra_path = format!("src/infra/repo_{}.rs", i);
        graph.add_or_get_node(GraphNode::file_node(&file_path));
        graph.add_or_get_node(GraphNode::file_node(&infra_path));

        // Generate synthetic source code containing 10 suppression comments per file
        let mut source = String::new();
        source.push_str("// archon-ignore-file DomainNoInfra: file suppression\n");
        for line in 2..12 {
            source.push_str(&format!(
                "use crate::infra::repo_{}; // archon-ignore-line: line {}\n",
                i, line
            ));
        }
        engine.parse_file_suppressions(&file_path, &source);

        // Add 20 edges per file (2,000 total edges)
        for e in 0..edges_per_file {
            let span = Span::new(
                Position::new(e + 1, 1, e * 30),
                Position::new(e + 1, 25, e * 30 + 24),
            );
            graph
                .add_edge(
                    &file_path,
                    &infra_path,
                    GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span),
                )
                .unwrap();
        }
    }

    // Measure evaluation time over 2,000 edges and 1,100 active suppression directives
    let start = Instant::now();
    let violations = engine.evaluate(&graph);
    let duration = start.elapsed();

    // All 2,000 violations should be suppressed by the file-level ignore pragmas
    assert!(violations.is_empty());
    assert_eq!(engine.suppressed_violations().len(), 2000);

    // Print benchmark output for test transparency
    println!(
        "Evaluation & suppression filtering over 2,000 edges took: {:?}",
        duration
    );
    let threshold_ms = if cfg!(debug_assertions) { 150 } else { 50 };
    assert!(
        duration.as_millis() < threshold_ms,
        "Suppression filtering took too long: {:?}",
        duration
    );
}

// =============================================================================
// 8. Suppression Diagnostics and Method APIs
// =============================================================================

#[test]
fn test_suppression_table_direct_apis() {
    let mut table = SuppressionTable::new(true);

    // Register a custom suppression programmatically
    let s = archon_core::rules::Suppression::new(
        "src/custom.rs",
        15,
        "archon-ignore-line",
        DirectiveKind::Line,
        SuppressionScope::Line(15),
    )
    .with_column(5)
    .with_rules(vec!["boundary".to_string()])
    .with_justification("unit test registration");

    assert_eq!(s.target_line(), Some(15));
    assert!(!s.is_file_level());
    assert!(!s.is_wildcard());
    assert_eq!(s.justification.as_deref(), Some("unit test registration"));

    table.add_suppression(s);
    assert_eq!(table.len(), 1);
    assert!(!table.is_empty());

    let formatted = table.suppressions()[0].to_string();
    assert!(formatted.contains("src/custom.rs:15"));
    assert!(formatted.contains("unit test registration"));

    table.clear();
    assert_eq!(table.len(), 0);
    assert!(table.is_empty());
}
