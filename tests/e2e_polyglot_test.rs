//! Cross-language end-to-end integration test matrix for Archon.
//!
//! Evaluates:
//! - Full multi-language repository scans across TypeScript, Python, Go, and Rust.
//! - Strict layer boundary rules and exact line/column diagnostic coordinates.
//! - Public API and layer facade visibility enforcement.
//! - Tarjan strongly connected components (SCC) circular dependency detection.
//! - Inline suppression pragmas across polyglot comment formats.
//! - CLI output formatters: text, JSON, SARIF, and GitHub PR comments with annotations.
//! - Multi-format architectural graph exports (JSON, Mermaid, Graphviz DOT).
//! - Downstream blast-radius impact analysis.

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Helper resolving fixture root directory path.
fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

#[test]
fn test_polyglot_monorepo_cold_scan_violations() {
    let fixture = fixture_path("polyglot_monorepo");
    assert!(fixture.exists(), "polyglot_monorepo fixture must exist");

    let mut cmd = Command::cargo_bin("archon").unwrap();
    let assert = cmd
        .args([
            "check",
            fixture.to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert();

    // Must exit with status 1 (violations found)
    let output = assert.get_output();
    assert_eq!(
        output.status.code(),
        Some(1),
        "Expected exit code 1 for violations"
    );

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let parsed: Value = serde_json::from_str(&stdout_str).expect("Valid JSON report");

    assert_eq!(parsed["status"], "violations");
    let summary = &parsed["summary"];
    assert_eq!(
        summary["errors"], 5,
        "Expected exactly 5 errors in polyglot monorepo"
    );
    assert_eq!(summary["total"], 5);

    let violations = parsed["violations"]
        .as_array()
        .expect("violations array in JSON report");
    assert_eq!(violations.len(), 5);

    // 1. Rust Core Worker violation: crates/worker/src/core.rs -> worker-core-isolation
    let rust_v = violations
        .iter()
        .find(|v| v["file"] == "crates/worker/src/core.rs")
        .expect("Rust worker core violation found");
    assert_eq!(rust_v["type"], "boundary");
    assert_eq!(rust_v["rule"], "worker-core-isolation");
    assert_eq!(rust_v["line"], 1);
    assert_eq!(rust_v["column"], 1);
    assert_eq!(rust_v["details"]["from_layer"], "worker_core");
    assert_eq!(rust_v["details"]["to_layer"], "worker_engine");

    // 2. TypeScript Frontend UI violation: frontend/src/components/Dashboard.tsx -> frontend-ui-boundary
    let ts_v = violations
        .iter()
        .find(|v| v["file"] == "frontend/src/components/Dashboard.tsx")
        .expect("TypeScript frontend UI violation found");
    assert_eq!(ts_v["type"], "boundary");
    assert_eq!(ts_v["rule"], "frontend-ui-boundary");
    assert_eq!(ts_v["line"], 2);
    assert_eq!(ts_v["column"], 1);
    assert_eq!(ts_v["details"]["from_layer"], "frontend_ui");
    assert_eq!(ts_v["details"]["to_layer"], "frontend_utils");

    // 3. Python Data Core violation: services/data_service/data_service/core.py -> data-core-isolation
    let py_v = violations
        .iter()
        .find(|v| v["file"] == "services/data_service/data_service/core.py")
        .expect("Python data core violation found");
    assert_eq!(py_v["type"], "boundary");
    assert_eq!(py_v["rule"], "data-core-isolation");
    assert_eq!(py_v["line"], 2);
    assert_eq!(py_v["column"], 1);
    assert_eq!(py_v["details"]["from_layer"], "data_core");
    assert_eq!(py_v["details"]["to_layer"], "data_pipeline");

    // 4. Go Gateway Auth violation: services/gateway/auth/token.go -> gateway-internal-isolation
    let go_v = violations
        .iter()
        .find(|v| v["file"] == "services/gateway/auth/token.go")
        .expect("Go gateway auth violation found");
    assert_eq!(go_v["type"], "boundary");
    assert_eq!(go_v["rule"], "gateway-internal-isolation");
    assert_eq!(go_v["line"], 3);
    assert_eq!(go_v["column"], 8);
    assert_eq!(go_v["details"]["from_layer"], "gateway_auth");
    assert_eq!(go_v["details"]["to_layer"], "gateway_handlers");

    // 5. Circular Dependency: frontend/src/cycle/cycle_a.ts <-> cycle_b.ts
    let cycle_v = violations
        .iter()
        .find(|v| v["type"] == "cycle")
        .expect("Cycle violation found");
    assert_eq!(cycle_v["rule"], "cycles");
    assert_eq!(cycle_v["details"]["steps_count"], 2);
    let cycle_nodes = cycle_v["details"]["cycle"]
        .as_array()
        .expect("cycle array in details");
    assert!(cycle_nodes
        .iter()
        .any(|n| n == "frontend/src/cycle/cycle_a.ts"));
    assert!(cycle_nodes
        .iter()
        .any(|n| n == "frontend/src/cycle/cycle_b.ts"));

    // 6. Verify that suppressed pipeline.py violation is completely excluded
    let suppressed_v = violations
        .iter()
        .find(|v| v["file"] == "services/data_service/data_service/pipeline.py");
    assert!(
        suppressed_v.is_none(),
        "Suppressed pipeline.py violation must not be in active violations"
    );
}

#[test]
fn test_polyglot_monorepo_text_and_sarif_formatters() {
    let fixture = fixture_path("polyglot_monorepo");

    // 1. Text Formatter
    let mut cmd_text = Command::cargo_bin("archon").unwrap();
    cmd_text
        .args(["check", fixture.to_str().unwrap(), "--format", "text"])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("VIOLATION"))
        .stdout(predicate::str::contains("worker-core-isolation"))
        .stdout(predicate::str::contains("frontend-ui-boundary"))
        .stdout(predicate::str::contains("data-core-isolation"))
        .stdout(predicate::str::contains("gateway-internal-isolation"))
        .stdout(predicate::str::contains("Circular dependency detected"));

    // 2. SARIF Formatter (OASIS SARIF 2.1.0)
    let mut cmd_sarif = Command::cargo_bin("archon").unwrap();
    let sarif_output = cmd_sarif
        .args(["check", fixture.to_str().unwrap(), "--format", "sarif"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let sarif_json: Value =
        serde_json::from_slice(&sarif_output).expect("Valid SARIF JSON structure");
    assert_eq!(sarif_json["version"], "2.1.0");
    assert!(sarif_json["$schema"]
        .as_str()
        .unwrap()
        .contains("sarif-schema-2.1.0.json"));

    let runs = sarif_json["runs"].as_array().expect("runs array in SARIF");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0]["tool"]["driver"]["name"], "Archon");

    let results = runs[0]["results"]
        .as_array()
        .expect("results array in SARIF");
    assert_eq!(results.len(), 5);

    for result in results {
        assert_eq!(result["level"], "error");
        let rule_id = result["ruleId"].as_str().expect("ruleId present");
        assert!(!rule_id.is_empty());
        let loc = &result["locations"][0]["physicalLocation"];
        assert!(loc["artifactLocation"]["uri"].as_str().is_some());
    }
}

#[test]
fn test_polyglot_monorepo_github_pr_formatter_and_annotations() {
    let fixture = fixture_path("polyglot_monorepo");

    let mut cmd = Command::cargo_bin("archon").unwrap();
    cmd.args([
        "check",
        fixture.to_str().unwrap(),
        "--format",
        "github-pr",
        "--github-annotations",
    ])
    .assert()
    .code(1)
    .stdout(predicate::str::contains("Archon Architecture Report"))
    .stdout(predicate::str::contains("```mermaid"))
    .stdout(predicate::str::contains("flowchart TD"))
    .stdout(predicate::str::contains(
        "::error file=crates/worker/src/core.rs,line=1,col=1",
    ))
    .stdout(predicate::str::contains(
        "::error file=frontend/src/components/Dashboard.tsx,line=2,col=1",
    ))
    .stdout(predicate::str::contains(
        "::error file=services/data_service/data_service/core.py,line=2,col=1",
    ))
    .stdout(predicate::str::contains(
        "::error file=services/gateway/auth/token.go,line=3,col=8",
    ));
}

#[test]
fn test_clean_architecture_ts_boundaries_and_facades() {
    let fixture = fixture_path("clean_architecture_ts");
    assert!(fixture.exists(), "clean_architecture_ts fixture must exist");

    let mut cmd = Command::cargo_bin("archon").unwrap();
    let output = cmd
        .args([
            "check",
            fixture.to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).expect("Valid JSON report");
    let violations = parsed["violations"]
        .as_array()
        .expect("violations array in report");

    // 1. Domain importing infrastructure (Dependency Inversion violation)
    let domain_v = violations
        .iter()
        .find(|v| v["file"] == "src/domain/entities/User.ts" && v["rule"] == "domain-boundary")
        .expect("Domain boundary violation on User.ts found");
    assert_eq!(domain_v["type"], "boundary");
    assert_eq!(domain_v["line"], 1);

    // 2. Facade enforcement: direct import into infrastructure layer bypassing facade
    let facade_v = violations
        .iter()
        .find(|v| v["type"] == "public_api" && v["file"] == "src/domain/entities/User.ts")
        .expect("Layer facade violation found on User.ts");
    assert_eq!(facade_v["rule"], "infrastructure_facade");
    assert_eq!(
        facade_v["details"]["expected_facade"],
        "src/infrastructure/index.ts"
    );

    // 3. Presentation directly importing infrastructure
    let pres_v = violations
        .iter()
        .find(|v| {
            v["file"] == "src/presentation/controllers/UserController.ts"
                && v["rule"] == "presentation-boundary"
        })
        .expect("Presentation boundary violation found");
    assert_eq!(pres_v["type"], "boundary");
    assert_eq!(pres_v["line"], 1);

    // 4. Verify that Order.ts suppression successfully suppressed the domain-boundary violation
    let order_v = violations
        .iter()
        .find(|v| v["file"] == "src/domain/entities/Order.ts");
    assert!(
        order_v.is_none(),
        "Order.ts with inline suppression pragma must not be in active violations"
    );
}

#[test]
fn test_go_microservices_internal_package_isolation() {
    let fixture = fixture_path("go_microservices");
    assert!(fixture.exists(), "go_microservices fixture must exist");

    let mut cmd = Command::cargo_bin("archon").unwrap();
    let output = cmd
        .args([
            "check",
            fixture.to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).expect("Valid JSON report");
    let violations = parsed["violations"]
        .as_array()
        .expect("violations array in report");

    // Internal package violation: auth service importing private internal billing package
    let internal_v = violations
        .iter()
        .find(|v| v["type"] == "public_api")
        .expect("Go internal package boundary violation found");
    assert_eq!(internal_v["rule"], "internal_package_boundary");
    assert_eq!(internal_v["file"], "services/auth/main.go");
    assert_eq!(internal_v["line"], 3);
    assert_eq!(internal_v["column"], 8);
    assert!(internal_v["message"]
        .as_str()
        .unwrap()
        .contains("Cannot import internal module 'services/billing/internal'"));
}

#[test]
fn test_archon_graph_multi_format_exports() {
    let fixture = fixture_path("polyglot_monorepo");

    // 1. JSON Graph Export
    let mut cmd_json = Command::cargo_bin("archon").unwrap();
    let json_bytes = cmd_json
        .args(["graph", fixture.to_str().unwrap(), "--format", "json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let graph_json: Value = serde_json::from_slice(&json_bytes).expect("Valid graph JSON");
    let nodes = graph_json["nodes"]
        .as_array()
        .expect("nodes array in graph");
    let edges = graph_json["edges"]
        .as_array()
        .expect("edges array in graph");
    assert!(!nodes.is_empty(), "Graph nodes must not be empty");
    assert!(!edges.is_empty(), "Graph edges must not be empty");

    // 2. Mermaid Diagram Export
    let mut cmd_mermaid = Command::cargo_bin("archon").unwrap();
    cmd_mermaid
        .args(["graph", fixture.to_str().unwrap(), "--format", "mermaid"])
        .assert()
        .success()
        .stdout(predicate::str::contains("flowchart TD"))
        .stdout(predicate::str::contains("-->"));

    // 3. Graphviz DOT Export
    let mut cmd_dot = Command::cargo_bin("archon").unwrap();
    cmd_dot
        .args(["graph", fixture.to_str().unwrap(), "--format", "dot"])
        .assert()
        .success()
        .stdout(predicate::str::contains("digraph ArchonGraph {"))
        .stdout(predicate::str::contains("->"));
}

#[test]
fn test_archon_impact_blast_radius() {
    let fixture = fixture_path("clean_architecture_ts");

    let mut cmd = Command::cargo_bin("archon").unwrap();
    cmd.args(["impact", "src/domain/index.ts", fixture.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Impact Report for 'src/domain/index.ts'",
        ))
        .stdout(predicate::str::contains("Blast Radius:"));
}

#[test]
fn test_explicit_config_flag_discovery() {
    let fixture = fixture_path("polyglot_monorepo");
    let explicit_config = fixture.join("archon.json");
    assert!(explicit_config.exists());

    let mut cmd = Command::cargo_bin("archon").unwrap();
    let output = cmd
        .args([
            "check",
            fixture.to_str().unwrap(),
            "--config",
            explicit_config.to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).expect("Valid JSON report");
    assert_eq!(parsed["status"], "violations");
    assert_eq!(parsed["summary"]["errors"], 5);
}
