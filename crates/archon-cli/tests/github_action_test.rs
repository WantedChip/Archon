//! Integration and unit verification test suite for GitHub Action runner & PR comment reporter (v0.7.1).
//!
//! Validates:
//! - GitHub composite Action definition (`action.yml`) schema, inputs, outputs, and composite runs steps.
//! - PR comment markdown formatting for clean runs (zero violations, passed badge, execution metrics).
//! - PR comment markdown formatting for violation states (errors, warnings, collapsible `<details><summary>`, snippets, remediation).
//! - Mermaid.js diagram generation (`flowchart TD` / `LR`) for architectural boundary leaks and circular dependency loops.
//! - Blast-radius downstream reachability impact rendering in PR comments.
//! - GitHub Actions Workflow Command annotations (`::error file=...`, `::warning file=...`) with character escaping and path normalization.
//! - CLI binary execution with `--format github-pr` and `--github-annotations`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command as AssertCmd;
use predicates::prelude::*;
use tempfile::tempdir;

use archon_cli::cli::CheckFormat;
use archon_cli::commands::check::BaselineStatus;
use archon_cli::formatters::{
    create_formatter, escape_workflow_message, format_workflow_annotation,
    format_workflow_annotations, normalize_file_path, remediation_guidance, render_impact_mermaid,
    render_violations_mermaid, GithubPrFormatter, ReportContext, ReportFormatter,
};
use archon_core::config::{ArchonConfig, RuleSeverity};
use archon_core::graph::cycle::{CycleBreakPoint, CycleStep};
use archon_core::graph::GraphNodeKind;
use archon_core::rules::{
    BoundaryViolation, CycleViolation, PublicApiViolation, SuppressionViolation, Violation,
    ViolationSummary,
};
use archon_core::types::{
    DependencyKind, ImpactReport, ImpactStatistics, ImpactedNode, Position, Span,
};

/// Helper managing a temporary project directory for testing snippets and CLI commands.
struct TestWorkspace {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl TestWorkspace {
    fn new() -> Self {
        let dir = tempdir().expect("Failed to create temporary directory for test");
        let root = dir.path().to_path_buf();

        let domain_dir = root.join("src").join("domain");
        let infra_dir = root.join("src").join("infra");
        fs::create_dir_all(&domain_dir).expect("Failed to create domain dir");
        fs::create_dir_all(&infra_dir).expect("Failed to create infra dir");

        // 1. Offending file with boundary violation
        fs::write(
            domain_dir.join("order_service.ts"),
            "import { OrderRepository } from '../infra/order_repo';\n\nexport class OrderService {}\n",
        )
        .expect("Failed to write domain file");

        // 2. Target file
        fs::write(
            infra_dir.join("order_repo.ts"),
            "export class OrderRepository {}\n",
        )
        .expect("Failed to write infra file");

        // 3. Archon configuration
        let config_json = r#"{
  "version": "1.0",
  "layers": [
    { "name": "domain", "patterns": ["**/domain/**", "**/domain"] },
    { "name": "infrastructure", "patterns": ["**/infra/**", "**/infra"] }
  ],
  "rules": [
    {
      "name": "DomainCannotDependOnInfra",
      "from": "domain",
      "deny": ["infrastructure"],
      "severity": "error",
      "message": "Domain layer must not depend on Infrastructure layer"
    }
  ]
}"#;
        fs::write(root.join("archon.config.json"), config_json)
            .expect("Failed to write archon.config.json");

        Self { _dir: dir, root }
    }
}

// =========================================================================
// 1. Action.yml Schema & Structure Tests
// =========================================================================

#[test]
fn test_action_yml_structure() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Go up two levels from crates/archon-cli to workspace root
    let action_path = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("Failed to resolve workspace root")
        .join("action.yml");

    assert!(
        action_path.exists(),
        "action.yml must exist at the root of the Archon workspace at '{}'",
        action_path.display()
    );

    let content = fs::read_to_string(&action_path).expect("Failed to read action.yml");
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&content).expect("Failed to parse action.yml as valid YAML");

    // Root metadata
    assert_eq!(
        yaml["name"].as_str().unwrap_or(""),
        "Archon Architectural Linter"
    );
    assert!(!yaml["description"].as_str().unwrap_or("").is_empty());
    assert_eq!(yaml["author"].as_str().unwrap_or(""), "WantedChip");

    // Inputs verification
    let inputs = &yaml["inputs"];
    assert!(inputs.is_mapping(), "inputs must be a YAML mapping");

    let required_inputs = [
        "config_path",
        "baseline_path",
        "format",
        "strict",
        "github_token",
        "diff",
        "staged",
        "path",
        "sarif_file",
        "annotations",
        "pr_comment",
    ];

    for input_name in &required_inputs {
        assert!(
            !inputs[input_name].is_null(),
            "action.yml inputs must define '{}'",
            input_name
        );
    }

    // Runs configuration
    assert_eq!(
        yaml["runs"]["using"].as_str().unwrap_or(""),
        "composite",
        "Action must use composite execution mode"
    );

    let steps = yaml["runs"]["steps"]
        .as_sequence()
        .expect("runs.steps must be a sequence of steps");
    assert!(
        !steps.is_empty(),
        "runs.steps must contain composite execution steps"
    );

    // Verify outputs
    let outputs = &yaml["outputs"];
    assert!(!outputs["sarif_path"].is_null());
    assert!(!outputs["comment_file"].is_null());
}

// =========================================================================
// 2. GitHub Actions Workflow Command Annotations Tests
// =========================================================================

#[test]
fn test_workflow_annotation_formatting() {
    // 1. Error boundary violation with coordinates
    let b_err = BoundaryViolation::new(
        "domain",
        "infrastructure",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "Layer 'domain' is not allowed to depend on 'infrastructure'",
    )
    .with_rule_name("domain-boundary")
    .with_coordinates(12, 5);
    let v_err: Violation = b_err.into();

    let ann_err = format_workflow_annotation(&v_err, None);
    assert_eq!(
        ann_err,
        "::error file=src/domain/service.ts,line=12,col=5::Layer 'domain' is not allowed to depend on 'infrastructure'"
    );

    // 2. Warning boundary violation with coordinates
    let b_warn = BoundaryViolation::new(
        "domain",
        "infrastructure",
        "src/domain/service.ts",
        RuleSeverity::Warn,
        "Deprecated layer dependency",
    )
    .with_coordinates(20, 1);
    let v_warn: Violation = b_warn.into();

    let ann_warn = format_workflow_annotation(&v_warn, None);
    assert_eq!(
        ann_warn,
        "::warning file=src/domain/service.ts,line=20,col=1::Deprecated layer dependency"
    );

    // 3. Violation with line but no column
    let b_no_col = BoundaryViolation::new(
        "domain",
        "infrastructure",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "Layer boundary violation",
    );
    let mut b_no_col_with_line = b_no_col;
    b_no_col_with_line.line = Some(42);
    let v_no_col: Violation = b_no_col_with_line.into();

    let ann_no_col = format_workflow_annotation(&v_no_col, None);
    assert_eq!(
        ann_no_col,
        "::error file=src/domain/service.ts,line=42::Layer boundary violation"
    );

    // 4. Violation with neither line nor column
    let b_no_coords = BoundaryViolation::new(
        "domain",
        "infrastructure",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "File-level violation",
    );
    let v_no_coords: Violation = b_no_coords.into();

    let ann_no_coords = format_workflow_annotation(&v_no_coords, None);
    assert_eq!(
        ann_no_coords,
        "::error file=src/domain/service.ts::File-level violation"
    );

    // 5. Special character escaping in message
    let b_escape = BoundaryViolation::new(
        "domain",
        "infra",
        "src/test.ts",
        RuleSeverity::Error,
        "Leak 100% in file\r\nSecond line details",
    );
    let v_escape: Violation = b_escape.into();
    let ann_escape = format_workflow_annotation(&v_escape, None);
    assert!(ann_escape.contains("%25"));
    assert!(ann_escape.contains("%0A"));
    assert!(ann_escape.contains("%0D"));
    assert!(!ann_escape.contains('\n'));
    assert_eq!(
        escape_workflow_message("100% in file\r\nsecond line"),
        "100%25 in file%0D%0Asecond line"
    );

    // 6. Path normalization with Windows backslashes and relative root
    let root = Path::new("C:/repo");
    let norm1 = normalize_file_path("C:\\repo\\src\\domain\\service.ts", Some(root));
    assert_eq!(norm1, "src/domain/service.ts");

    let norm2 = normalize_file_path("./src/infra/repo.ts", None);
    assert_eq!(norm2, "src/infra/repo.ts");

    // 7. Multi-violation batch formatting
    let list = vec![v_err, v_warn];
    let batch = format_workflow_annotations(&list, None);
    let lines: Vec<&str> = batch.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("::error "));
    assert!(lines[1].starts_with("::warning "));
}

// =========================================================================
// 3. PR Comment Markdown: Clean Run Tests
// =========================================================================

#[test]
fn test_pr_comment_clean_run() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();
    let summary = ViolationSummary::default();

    let context = ReportContext {
        violations: &[],
        summary: &summary,
        files_scanned: 24,
        edges_count: 85,
        rules_count: 4,
        duration: Duration::from_millis(15),
        baseline_status: None,
        config: &config,
        root: ws.root.clone(),
        strict: false,
        impact: None,
    };

    let formatter = GithubPrFormatter::new();
    let comment = formatter
        .format_report(&context)
        .expect("Formatting clean report failed");

    // 1. Header and status indicator
    assert!(comment.contains("## 🛡️ Archon Architecture Report"));
    assert!(comment.contains("✅ **Passed**"));
    assert!(comment.contains("No architectural violations detected"));

    // 2. Metrics table
    assert!(comment.contains("| Files Scanned | Duration | Rules Evaluated | Errors | Warnings |"));
    assert!(comment.contains("| 24 | 15ms | 4 | 0 | 0 |"));

    // 3. Clean assertion text
    assert!(comment.contains("All architectural layer boundaries"));

    // 4. No details tags in clean runs
    assert!(!comment.contains("<details>"));
    assert!(!comment.contains("<summary>"));
    assert!(!comment.contains("flowchart"));
}

// =========================================================================
// 4. PR Comment Markdown: Boundary Violation Tests
// =========================================================================

#[test]
fn test_pr_comment_boundary_violation() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let span = Span::new(Position::new(1, 1, 0), Position::new(1, 56, 55));
    let v: Violation = BoundaryViolation::new(
        "domain",
        "infrastructure",
        "src/domain/order_service.ts",
        RuleSeverity::Error,
        "Domain layer must not depend directly on Infrastructure layer",
    )
    .with_rule_name("DomainCannotDependOnInfra")
    .with_to_file("src/infra/order_repo.ts")
    .with_target_symbol("OrderRepository")
    .with_span(span)
    .into();

    let violations = vec![v];
    let summary = ViolationSummary::from_violations(&violations);

    let baseline = BaselineStatus {
        baselined_count: 2,
        stale_count: 0,
        baseline_path: "archon.todo.json".to_string(),
    };

    let context = ReportContext {
        violations: &violations,
        summary: &summary,
        files_scanned: 10,
        edges_count: 32,
        rules_count: 3,
        duration: Duration::from_millis(18),
        baseline_status: Some(&baseline),
        config: &config,
        root: ws.root.clone(),
        strict: false,
        impact: None,
    };

    let formatter = GithubPrFormatter::new();
    let comment = formatter
        .format_report(&context)
        .expect("Formatting boundary violation failed");

    // 1. Header & Status
    assert!(comment.contains("## 🛡️ Archon Architecture Report"));
    assert!(comment.contains("❌ **Failed**"));
    assert!(comment.contains("1 architectural violation(s) detected (1 error(s), 0 warning(s))"));

    // 2. Baseline note
    assert!(comment.contains("2 legacy violation(s) suppressed via `archon.todo.json`"));

    // 3. Overview table
    assert!(comment.contains("### 🚨 Violations Summary"));
    assert!(comment.contains("❌ Error"));
    assert!(comment.contains("`DomainCannotDependOnInfra`"));
    assert!(comment.contains("src/domain/order_service.ts:1:1"));

    // 4. Collapsible <details><summary>
    assert!(comment.contains("<details>"));
    assert!(comment.contains("<summary>"));
    assert!(
        comment.contains("<b>❌ [DomainCannotDependOnInfra] src/domain/order_service.ts:1:1</b>")
    );
    assert!(comment.contains("- **Rule:** `DomainCannotDependOnInfra`"));
    assert!(comment.contains("- **File:** `src/domain/order_service.ts`"));
    assert!(comment.contains("- **Location:** Line 1, Column 1"));
    assert!(comment.contains("- **Severity:** `error`"));

    // 5. Source Snippet & Squiggle
    assert!(comment.contains("```typescript"));
    assert!(comment.contains("import { OrderRepository } from '../infra/order_repo';"));
    assert!(comment.contains("^^^^"));

    // 6. Remediation Guidance
    assert!(comment.contains("> **💡 Remediation:**"));
    assert!(comment.contains("Invert dependency using an interface/port in 'domain'"));

    // 7. Mermaid Architecture Diagram
    assert!(comment.contains("### 🗺️ Architecture Dependency Diagram"));
    assert!(comment.contains("```mermaid"));
    assert!(comment.contains("flowchart TD"));
    assert!(comment.contains("Layer: domain"));
    assert!(comment.contains("Layer: infrastructure"));
    assert!(comment.contains("order_service.ts"));
    assert!(comment.contains("order_repo.ts"));
    assert!(comment.contains("❌ illegal import"));
}

// =========================================================================
// 5. PR Comment Markdown: Circular Dependency Tests
// =========================================================================

#[test]
fn test_pr_comment_circular_dependency() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let step1 = CycleStep {
        from: "src/service_a.ts".to_string(),
        to: "src/service_b.ts".to_string(),
        from_file: Some("src/service_a.ts".to_string()),
        to_file: Some("src/service_b.ts".to_string()),
        line: Some(4),
        column: Some(1),
        span: None,
        kind: DependencyKind::RuntimeImport,
        weight: 1,
    };
    let step2 = CycleStep {
        from: "src/service_b.ts".to_string(),
        to: "src/service_a.ts".to_string(),
        from_file: Some("src/service_b.ts".to_string()),
        to_file: Some("src/service_a.ts".to_string()),
        line: Some(8),
        column: Some(1),
        span: None,
        kind: DependencyKind::RuntimeImport,
        weight: 1,
    };
    let bp = CycleBreakPoint {
        from: "src/service_b.ts".to_string(),
        to: "src/service_a.ts".to_string(),
        reason: "lowest invocation weight".to_string(),
        kind: DependencyKind::RuntimeImport,
        weight: 1,
        span: None,
        line: Some(8),
        column: Some(1),
    };

    let v: Violation = CycleViolation::new(
        vec![
            "src/service_a.ts".to_string(),
            "src/service_b.ts".to_string(),
            "src/service_a.ts".to_string(),
        ],
        vec![step1, step2],
        RuleSeverity::Error,
        "Circular dependency loop detected between 2 files",
    )
    .with_break_point(bp)
    .into();

    let violations = vec![v];
    let summary = ViolationSummary::from_violations(&violations);

    let context = ReportContext {
        violations: &violations,
        summary: &summary,
        files_scanned: 8,
        edges_count: 20,
        rules_count: 2,
        duration: Duration::from_millis(10),
        baseline_status: None,
        config: &config,
        root: ws.root.clone(),
        strict: false,
        impact: None,
    };

    let formatter = GithubPrFormatter::new();
    let comment = formatter
        .format_report(&context)
        .expect("Formatting cycle violation failed");

    // Collapsible details with cycle path
    assert!(comment.contains("<details>"));
    assert!(comment.contains("**Cycle Path:**"));
    assert!(comment.contains("1. `src/service_a.ts` ➔ `src/service_b.ts`"));
    assert!(comment.contains("2. `src/service_b.ts` ➔ `src/service_a.ts`"));
    assert!(comment
        .contains("**Suggested Break Point:** Decouple `src/service_b.ts` ➔ `src/service_a.ts`"));

    // Mermaid cycle subgraph
    assert!(comment.contains("```mermaid"));
    assert!(comment.contains("flowchart TD"));
    assert!(comment.contains("Cycle 1"));
    assert!(comment.contains("❌ loop"));
}

// =========================================================================
// 6. Blast-Radius Downstream Impact Analysis Diagram Tests
// =========================================================================

#[test]
fn test_pr_comment_with_impact_blast_radius() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let mut report = ImpactReport::new("src/domain/order.ts::Order");
    report.direct_consumers.push(ImpactedNode::new(
        "src/domain/order_service.ts::OrderService",
        "OrderService",
        GraphNodeKind::Type,
        1,
        vec!["src/domain/order.ts".to_string()],
    ));
    report.transitive_consumers.push(ImpactedNode::new(
        "src/api/order_controller.ts::OrderController",
        "OrderController",
        GraphNodeKind::Type,
        2,
        vec![
            "src/domain/order.ts".to_string(),
            "src/domain/order_service.ts".to_string(),
        ],
    ));
    report.affected_files = vec![
        "src/domain/order_service.ts".to_string(),
        "src/api/order_controller.ts".to_string(),
    ];
    report.statistics = ImpactStatistics {
        total_affected_nodes: 2,
        total_affected_files: 2,
        direct_consumers_count: 1,
        transitive_consumers_count: 1,
        affected_endpoints_count: 1,
        affected_tests_count: 0,
        percentage_of_repo_impacted: 14.5,
        max_depth_of_propagation: 2,
        total_repo_nodes: 14,
        total_repo_files: 8,
    };

    let summary = ViolationSummary::default();
    let context = ReportContext {
        violations: &[],
        summary: &summary,
        files_scanned: 15,
        edges_count: 40,
        rules_count: 3,
        duration: Duration::from_millis(8),
        baseline_status: None,
        config: &config,
        root: ws.root.clone(),
        strict: false,
        impact: Some(&report),
    };

    let formatter = GithubPrFormatter::new();
    let comment = formatter
        .format_report(&context)
        .expect("Formatting impact report failed");

    assert!(comment.contains("### 💥 Blast Radius Impact Analysis"));
    assert!(comment.contains("src/domain/order.ts::Order"));
    assert!(comment.contains("- **Direct Consumers:** 1"));
    assert!(comment.contains("- **Transitive Impact:** 1 consumers"));
    assert!(comment.contains("- **Affected Files:** 2 (14.5% of codebase)"));
    assert!(comment.contains("🎯 src/domain/order.ts::Order"));
    assert!(comment.contains("OrderService"));
    assert!(comment.contains("OrderController"));

    // Direct helper verification
    let mermaid = render_impact_mermaid(&report);
    assert!(mermaid.starts_with("flowchart TD\n"));
    assert!(mermaid.contains("🎯 src/domain/order.ts::Order"));
}

// =========================================================================
// 7. Public API & Suppression Violations in PR Comment
// =========================================================================

#[test]
fn test_pr_comment_public_api_and_suppression() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let p: Violation = PublicApiViolation::new(
        "src/app/client.ts",
        RuleSeverity::Error,
        "Direct access to internal module forbidden",
    )
    .with_rule_name("StrictPublicApi")
    .with_to_file("src/infra/internal/db.ts")
    .with_target_symbol("InternalDbClient")
    .with_expected_facade("src/infra/index.ts")
    .with_coordinates(10, 2)
    .into();

    let s: Violation = SuppressionViolation::new(
        "src/domain/legacy.ts",
        15,
        "archon-ignore-line",
        "Suppression directive missing required reason justification",
    )
    .with_column(1)
    .into();

    let violations = vec![p, s];
    let summary = ViolationSummary::from_violations(&violations);

    let context = ReportContext {
        violations: &violations,
        summary: &summary,
        files_scanned: 12,
        edges_count: 28,
        rules_count: 4,
        duration: Duration::from_millis(6),
        baseline_status: None,
        config: &config,
        root: ws.root.clone(),
        strict: false,
        impact: None,
    };

    let formatter = create_formatter(CheckFormat::GithubPr);
    let comment = formatter
        .format_report(&context)
        .expect("Formatting public api and suppression failed");

    assert!(comment.contains("StrictPublicApi"));
    assert!(comment.contains("src/app/client.ts:10:2"));
    assert!(comment.contains("suppression"));
    assert!(comment.contains("src/domain/legacy.ts:15:1"));
    assert!(comment.contains("Import through the designated public facade 'src/infra/index.ts'"));
    assert!(comment.contains("Provide an explicit justification reason for 'archon-ignore-line'"));

    // Direct remediation guidance test
    assert!(remediation_guidance(&violations[0])
        .contains("Import through the designated public facade"));
    assert!(
        remediation_guidance(&violations[1]).contains("Provide an explicit justification reason")
    );

    // Direct Mermaid generator test
    let mermaid = render_violations_mermaid(&violations, Some(&ws.root));
    assert!(mermaid.starts_with("flowchart TD\n"));
    assert!(mermaid.contains("❌ private access"));
}

// =========================================================================
// 8. CLI Binary Execution with --format github-pr & --github-annotations
// =========================================================================

#[test]
fn test_cli_github_pr_format_execution() {
    let ws = TestWorkspace::new();

    // 1. Check with --format github-pr (returns exit code 1 due to boundary violation)
    let mut cmd = AssertCmd::cargo_bin("archon").expect("Failed to locate archon binary");
    cmd.current_dir(&ws.root)
        .args(["check", "--format", "github-pr"])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("## 🛡️ Archon Architecture Report"))
        .stdout(predicate::str::contains("❌ **Failed**"))
        .stdout(predicate::str::contains("<details>"))
        .stdout(predicate::str::contains("DomainCannotDependOnInfra"))
        .stdout(predicate::str::contains("```mermaid"));

    // 2. Check with --format github-pr and --github-annotations (annotations go to stderr)
    let mut cmd_ann = AssertCmd::cargo_bin("archon").expect("Failed to locate archon binary");
    cmd_ann
        .current_dir(&ws.root)
        .args(["check", "--format", "github-pr", "--github-annotations"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "::error file=src/domain/order_service.ts,line=1,col=1::",
        ))
        .stdout(predicate::str::contains("::error ").not())
        .stdout(predicate::str::contains("## 🛡️ Archon Architecture Report"));

    // 3. Check alias --format pr
    let mut cmd_alias = AssertCmd::cargo_bin("archon").expect("Failed to locate archon binary");
    cmd_alias
        .current_dir(&ws.root)
        .args(["check", "--format", "pr"])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("## 🛡️ Archon Architecture Report"));
}
