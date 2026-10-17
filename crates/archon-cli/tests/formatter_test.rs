//! Formatter unit and integration verification test suite for Archon CLI.
//!
//! Validates:
//! - Kinetic Obsidian styled ANSI terminal reporting with exact colors and squiggles.
//! - Clean degradation to plain text when color is disabled or `NO_COLOR` is active.
//! - Clean run reporting with Radar Emerald checkmark and throughput summary.
//! - OASIS SARIF v2.1.0 schema compliance, rules, locations, regions, and GitHub Code Scanning compatibility.
//! - Structured machine-readable JSON metrics, summary, diagnostics, and violation arrays.
//! - Formatter factory instantiation across all supported formats.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use archon_cli::cli::CheckFormat;
use archon_cli::commands::check::BaselineStatus;
use archon_cli::formatters::{
    create_formatter, ColorMode, JsonFormatter, ReportContext, ReportFormatter, SarifFormatter,
    TerminalFormatter,
};
use archon_core::config::{ArchonConfig, RuleDefinition, RuleSeverity};
use archon_core::graph::cycle::{CycleBreakPoint, CycleStep};
use archon_core::rules::{
    BoundaryViolation, CycleViolation, PublicApiViolation, SuppressionViolation, Violation,
    ViolationSummary,
};
use archon_core::types::{DependencyKind, Position, Span};
use tempfile::tempdir;

/// Helper creating a sample project workspace on disk with real source files.
struct TestWorkspace {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl TestWorkspace {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let root = dir.path().to_path_buf();

        let domain_dir = root.join("src").join("domain");
        let infra_dir = root.join("src").join("infra");
        let pkg_dir = root.join("packages").join("core").join("src");
        fs::create_dir_all(&domain_dir).unwrap();
        fs::create_dir_all(&infra_dir).unwrap();
        fs::create_dir_all(&pkg_dir).unwrap();

        // 1. Domain service containing illegal import of infra
        fs::write(
            domain_dir.join("service.ts"),
            "import { OrderRepository } from '../infra/repo';\n\nexport class OrderService {}\n",
        )
        .unwrap();

        // 2. Infra repo
        fs::write(
            infra_dir.join("repo.ts"),
            "export class OrderRepository {}\n",
        )
        .unwrap();

        // 3. File accessing private symbol
        fs::write(
            pkg_dir.join("client.ts"),
            "import { secretHelper } from './internal/helper';\n",
        )
        .unwrap();

        // 4. File with suppression comment missing reason
        fs::write(
            domain_dir.join("legacy.ts"),
            "// archon-ignore-line\nimport { RawDb } from '../infra/db';\n",
        )
        .unwrap();

        Self { _dir: dir, root }
    }
}

/// Helper creating a populated test ReportContext with multiple violation kinds.
fn create_violation_context<'a>(
    ws: &'a TestWorkspace,
    config: &'a ArchonConfig,
    violations: &'a [Violation],
    summary: &'a ViolationSummary,
    baseline: Option<&'a BaselineStatus>,
) -> ReportContext<'a> {
    ReportContext {
        violations,
        summary,
        files_scanned: 18,
        edges_count: 52,
        rules_count: 5,
        duration: Duration::from_micros(1850),
        baseline_status: baseline,
        config,
        root: ws.root.clone(),
        strict: false,
        impact: None,
    }
}

#[test]
fn test_terminal_formatter_styling_and_snippets() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let span = Span::new(Position::new(1, 10, 9), Position::new(1, 25, 24));
    let v1: Violation = BoundaryViolation::new(
        "domain",
        "infra",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "Domain layer must not depend directly on Infrastructure layer",
    )
    .with_rule_name("DomainCannotDependOnInfra")
    .with_to_file("src/infra/repo.ts")
    .with_target_symbol("OrderRepository")
    .with_span(span)
    .into();

    let v2: Violation = PublicApiViolation::new(
        "packages/core/src/client.ts",
        RuleSeverity::Warn,
        "Direct access to internal helper is restricted",
    )
    .with_rule_name("EncapsulationGuard")
    .with_to_file("packages/core/src/internal/helper.ts")
    .with_target_symbol("secretHelper")
    .with_expected_facade("packages/core/src/index.ts")
    .with_coordinates(1, 10)
    .into();

    let step1 = CycleStep {
        from: "src/a.ts".to_string(),
        to: "src/b.ts".to_string(),
        from_file: Some("src/a.ts".to_string()),
        to_file: Some("src/b.ts".to_string()),
        line: Some(5),
        column: Some(1),
        span: None,
        kind: DependencyKind::RuntimeImport,
        weight: 1,
    };
    let step2 = CycleStep {
        from: "src/b.ts".to_string(),
        to: "src/a.ts".to_string(),
        from_file: Some("src/b.ts".to_string()),
        to_file: Some("src/a.ts".to_string()),
        line: Some(12),
        column: Some(1),
        span: None,
        kind: DependencyKind::RuntimeImport,
        weight: 1,
    };
    let bp = CycleBreakPoint {
        from: "src/b.ts".to_string(),
        to: "src/a.ts".to_string(),
        reason: "lowest dependency weight".to_string(),
        kind: DependencyKind::RuntimeImport,
        weight: 1,
        span: None,
        line: Some(12),
        column: Some(1),
    };
    let v3: Violation = CycleViolation::new(
        vec![
            "src/a.ts".to_string(),
            "src/b.ts".to_string(),
            "src/a.ts".to_string(),
        ],
        vec![step1, step2],
        RuleSeverity::Error,
        "Circular dependency cycle detected between 2 files",
    )
    .with_break_point(bp)
    .into();

    let v4: Violation = SuppressionViolation::new(
        "src/domain/legacy.ts",
        1,
        "archon-ignore-line",
        "Suppression directive is missing a mandatory reason",
    )
    .with_column(1)
    .into();

    let violations = vec![v1, v2, v3, v4];
    let summary = ViolationSummary::from_violations(&violations);
    let ctx = create_violation_context(&ws, &config, &violations, &summary, None);

    let formatter = TerminalFormatter::new().with_color(true);
    let output = formatter.format_report(&ctx).unwrap();

    // 1. Header Bar checks
    assert!(output.contains("Archon Architecture Sentinel"));
    assert!(output.contains("Scan:"));
    assert!(output.contains("18"));
    assert!(output.contains("files"));
    assert!(output.contains("52"));
    assert!(output.contains("edges"));
    assert!(output.contains("5"));
    assert!(output.contains("rules"));
    assert!(output.contains("1.85ms"));

    // 2. Kinetic Obsidian Truecolor ANSI escapes present
    // Violation Crimson: rgb(255, 77, 77)
    assert!(output.contains("\x1b[1;38;2;255;77;77m") || output.contains("\x1b[38;2;255;77;77m"));
    // Sentinel Ember: rgb(255, 107, 53)
    assert!(output.contains("\x1b[1;38;2;255;107;53m") || output.contains("\x1b[38;2;255;107;53m"));
    // Telemetry Cyan: rgb(56, 189, 248)
    assert!(output.contains("\x1b[38;2;56;189;248m"));

    // 3. Violation Card Content
    assert!(output.contains("✖ VIOLATION [ERROR]"));
    assert!(output.contains("[DomainCannotDependOnInfra]"));
    assert!(output.contains("src/domain/service.ts:1:10"));
    assert!(output.contains("import { OrderRepository } from '../infra/repo';"));
    assert!(output.contains("^^^^"));
    assert!(output.contains("symbol: 'OrderRepository' from 'src/infra/repo.ts' (layer 'infra')"));
    assert!(output.contains("Invert dependency using an interface/port"));

    // 4. Public API Card Content
    assert!(output.contains("▲ WARNING [WARN]"));
    assert!(output.contains("[EncapsulationGuard]"));
    assert!(output.contains("packages/core/src/client.ts:1:10"));
    assert!(output.contains("import { secretHelper } from './internal/helper';"));
    assert!(output.contains("facade: 'packages/core/src/index.ts'"));
    assert!(output.contains("Import through the designated public facade"));

    // 5. Circular Dependency Cycle Content
    assert!(output.contains("Circular dependency loop (2 steps):"));
    assert!(output.contains("src/a.ts:5:1"));
    assert!(output.contains("src/b.ts:12:1"));
    assert!(output.contains("Break circular dependency by decoupling src/b.ts -> src/a.ts"));

    // 6. Suppression Card Content
    assert!(output.contains("src/domain/legacy.ts:1:1"));
    assert!(output.contains("directive: 'archon-ignore-line'"));

    // 7. Footer Summary
    assert!(output.contains("Found "));
    assert!(output.contains("active violation(s)"));
    assert!(output.contains("error(s)"));
    assert!(output.contains("warning(s)"));
    assert!(output.contains("across 18 files scanned in 1.85ms"));
}

#[test]
fn test_terminal_formatter_no_color_degradation() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let v: Violation = BoundaryViolation::new(
        "domain",
        "infra",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "Domain cannot depend on infra",
    )
    .with_rule_name("NoInfraInDomain")
    .with_coordinates(1, 10)
    .into();

    let violations = vec![v];
    let summary = ViolationSummary::from_violations(&violations);
    let ctx = create_violation_context(&ws, &config, &violations, &summary, None);

    // Explicitly disable colors
    let formatter = TerminalFormatter::new()
        .with_color(false)
        .with_color_mode(ColorMode::Never);
    assert!(!formatter.is_color_enabled());

    let output = formatter.format_report(&ctx).unwrap();

    // Must NOT contain any ANSI escape characters
    assert!(!output.contains("\x1b["));
    assert!(!output.contains("\x1b[0m"));

    // Must still contain full text content and cards
    assert!(output.contains("Archon Architecture Sentinel"));
    assert!(output.contains("Scan: 18 files │ 52 edges │ 5 rules │ Duration: 1.85ms"));
    assert!(output.contains("✖ VIOLATION [ERROR] [NoInfraInDomain] in src/domain/service.ts:1:10"));
    assert!(output.contains("import { OrderRepository } from '../infra/repo';"));
    assert!(output.contains("^^^^"));
    assert!(output.contains("Suggestion:"));
    assert!(output.contains("Checked 18 files. Found 1 active violation(s) (1 error(s), 0 warning(s)) across 18 files scanned in 1.85ms."));
}

#[test]
fn test_terminal_formatter_clean_run() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();
    let violations = Vec::new();
    let summary = ViolationSummary::default();

    let ctx = create_violation_context(&ws, &config, &violations, &summary, None);
    let formatter = TerminalFormatter::new().with_color(true);
    let output = formatter.format_report(&ctx).unwrap();

    // Clean checkmark and Radar Emerald color (0, 229, 153)
    assert!(output.contains("✓"));
    assert!(output.contains("Clean architecture verified:"));
    assert!(output.contains("All architectural checks passed cleanly!"));
    assert!(output.contains("\x1b[1;38;2;0;229;153m"));
    assert!(output.contains("18 files scanned in 1.85ms"));
    assert!(output.contains("0 violations"));
}

#[test]
fn test_terminal_formatter_baseline_suppression_display() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();
    let violations = Vec::new();
    let summary = ViolationSummary::default();

    let base_info = BaselineStatus {
        baselined_count: 14,
        stale_count: 3,
        baseline_path: "archon.todo.json".to_string(),
    };

    let ctx = create_violation_context(&ws, &config, &violations, &summary, Some(&base_info));
    let formatter = TerminalFormatter::new().with_color(false);
    let output = formatter.format_report(&ctx).unwrap();

    assert!(output.contains("ℹ Baselined: 14 violation(s) suppressed"));
    assert!(output.contains("3 stale baseline entries can be pruned with `archon baseline prune`"));
}

#[test]
fn test_sarif_formatter_structure_and_schema() {
    let ws = TestWorkspace::new();
    let mut config = ArchonConfig::default();
    config.rules.push(
        RuleDefinition::deny("domain", vec!["infra".to_string()])
            .with_name("DomainIsolation")
            .with_severity(RuleSeverity::Error)
            .with_message("Domain cannot import infra"),
    );
    config.cycles.enabled = true;
    config.public_api.enabled = true;

    let span = Span::new(Position::new(1, 10, 9), Position::new(1, 25, 24));
    let v1: Violation = BoundaryViolation::new(
        "domain",
        "infra",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "Domain isolation violated",
    )
    .with_rule_name("DomainIsolation")
    .with_to_file("src/infra/repo.ts")
    .with_span(span)
    .into();

    let v2: Violation = PublicApiViolation::new(
        "packages/core/src/client.ts",
        RuleSeverity::Warn,
        "Public API violated",
    )
    .with_rule_name("PublicApiGuard")
    .with_coordinates(2, 5)
    .into();

    let violations = vec![v1, v2];
    let summary = ViolationSummary::from_violations(&violations);
    let ctx = create_violation_context(&ws, &config, &violations, &summary, None);

    let formatter = SarifFormatter::new();
    let sarif_str = formatter.format_report(&ctx).unwrap();

    let sarif: serde_json::Value = serde_json::from_str(&sarif_str).unwrap();

    // 1. Root SARIF attributes
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(
        sarif["$schema"],
        "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json"
    );

    // 2. Driver tool metadata
    let runs = sarif["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1);
    let driver = &runs[0]["tool"]["driver"];
    assert_eq!(driver["name"], "Archon");
    assert_eq!(
        driver["informationUri"],
        "https://github.com/WantedChip/archon"
    );

    // 3. Rules declaration list
    let rules = driver["rules"].as_array().unwrap();
    assert!(!rules.is_empty());
    let rule_ids: Vec<&str> = rules.iter().filter_map(|r| r["id"].as_str()).collect();
    assert!(rule_ids.contains(&"DomainIsolation"));
    assert!(rule_ids.contains(&"PublicApiGuard"));
    assert!(rule_ids.contains(&"cycles"));
    assert!(rule_ids.contains(&"public-api"));
    assert!(rule_ids.contains(&"suppression"));

    for r in rules {
        assert!(r["id"].is_string());
        assert!(r["name"].is_string());
        assert!(r["shortDescription"]["text"].is_string());
        assert!(r["helpUri"].is_string());
        assert!(r["defaultConfiguration"]["level"].is_string());
    }

    // 4. Results list
    let results = runs[0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);

    let res1 = &results[0];
    assert_eq!(res1["ruleId"], "DomainIsolation");
    assert_eq!(res1["level"], "error");
    assert_eq!(res1["message"]["text"], "Domain isolation violated");
    assert_eq!(
        res1["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "src/domain/service.ts"
    );
    let region1 = &res1["locations"][0]["physicalLocation"]["region"];
    assert_eq!(region1["startLine"], 1);
    assert_eq!(region1["startColumn"], 10);
    assert_eq!(region1["endLine"], 1);
    assert_eq!(region1["endColumn"], 25);

    let res2 = &results[1];
    assert_eq!(res2["ruleId"], "PublicApiGuard");
    assert_eq!(res2["level"], "warning");
    assert_eq!(
        res2["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "packages/core/src/client.ts"
    );
    let region2 = &res2["locations"][0]["physicalLocation"]["region"];
    assert_eq!(region2["startLine"], 2);
    assert_eq!(region2["startColumn"], 5);

    // 5. JSON Schema validation for SARIF structure
    let schema_json = serde_json::json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "type": "object",
        "required": ["$schema", "version", "runs"],
        "properties": {
            "$schema": { "type": "string" },
            "version": { "type": "string", "const": "2.1.0" },
            "runs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["tool", "results"],
                    "properties": {
                        "tool": {
                            "type": "object",
                            "required": ["driver"],
                            "properties": {
                                "driver": {
                                    "type": "object",
                                    "required": ["name", "version", "rules"],
                                    "properties": {
                                        "name": { "type": "string" },
                                        "version": { "type": "string" },
                                        "rules": { "type": "array" }
                                    }
                                }
                            }
                        },
                        "results": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["ruleId", "level", "message", "locations"],
                                "properties": {
                                    "ruleId": { "type": "string" },
                                    "level": { "type": "string", "enum": ["error", "warning", "note", "none"] },
                                    "message": { "type": "object", "required": ["text"] },
                                    "locations": { "type": "array" }
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    let validator = jsonschema::validator_for(&schema_json).unwrap();
    assert!(validator.is_valid(&sarif));
}

#[test]
fn test_json_formatter_serialization_and_metrics() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();

    let span = Span::new(Position::new(1, 10, 9), Position::new(1, 25, 24));
    let v1: Violation = BoundaryViolation::new(
        "domain",
        "infra",
        "src/domain/service.ts",
        RuleSeverity::Error,
        "Domain cannot depend on infra",
    )
    .with_rule_name("DomainCannotDependOnInfra")
    .with_to_file("src/infra/repo.ts")
    .with_target_symbol("OrderRepository")
    .with_span(span)
    .into();

    let violations = vec![v1];
    let summary = ViolationSummary::from_violations(&violations);

    let baseline = BaselineStatus {
        baselined_count: 5,
        stale_count: 1,
        baseline_path: "archon.todo.json".to_string(),
    };

    let ctx = create_violation_context(&ws, &config, &violations, &summary, Some(&baseline));
    let formatter = JsonFormatter::new();
    let json_str = formatter.format_report(&ctx).unwrap();

    let val: serde_json::Value = serde_json::from_str(&json_str).unwrap();

    // 1. Root structure and backward compatibility
    assert_eq!(val["status"], "violations");
    assert_eq!(val["files_checked"], 18);
    assert_eq!(val["version"], env!("CARGO_PKG_VERSION"));

    // 2. Metrics block
    let metrics = &val["metrics"];
    assert_eq!(metrics["files_scanned"], 18);
    assert_eq!(metrics["edges_count"], 52);
    assert_eq!(metrics["rules_count"], 5);
    assert!(metrics["duration_ms"].as_f64().unwrap() > 0.0);
    assert!(metrics["duration_micros"].as_u64().unwrap() > 0);

    // 3. Summary block
    let sum = &val["summary"];
    assert_eq!(sum["errors"], 1);
    assert_eq!(sum["warnings"], 0);
    assert_eq!(sum["total"], 1);

    // 4. Baseline block
    let base = &val["baseline"];
    assert_eq!(base["baselined_count"], 5);
    assert_eq!(base["stale_count"], 1);
    assert_eq!(base["baseline_path"], "archon.todo.json");

    // 5. Violations array
    let items = val["violations"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item["type"], "boundary");
    assert_eq!(item["rule"], "DomainCannotDependOnInfra");
    assert_eq!(item["severity"], "error");
    assert_eq!(item["file"], "src/domain/service.ts");
    assert_eq!(item["line"], 1);
    assert_eq!(item["column"], 10);
    assert_eq!(item["end_line"], 1);
    assert_eq!(item["end_column"], 25);
    assert_eq!(item["message"], "Domain cannot depend on infra");
    assert!(item["suggestion"].is_string());
    assert_eq!(item["details"]["from_layer"], "domain");
    assert_eq!(item["details"]["to_layer"], "infra");
    assert_eq!(item["details"]["target_symbol"], "OrderRepository");
}

#[test]
fn test_json_formatter_clean_run() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();
    let violations = Vec::new();
    let summary = ViolationSummary::default();

    let ctx = create_violation_context(&ws, &config, &violations, &summary, None);
    let formatter = JsonFormatter::new();
    let json_str = formatter.format_report(&ctx).unwrap();

    let val: serde_json::Value = serde_json::from_str(&json_str).unwrap();
    assert_eq!(val["status"], "clean");
    assert_eq!(val["files_checked"], 18);
    assert_eq!(val["summary"]["total"], 0);
    assert!(val["violations"].as_array().unwrap().is_empty());
}

#[test]
fn test_create_formatter_factory() {
    let ws = TestWorkspace::new();
    let config = ArchonConfig::default();
    let violations = Vec::new();
    let summary = ViolationSummary::default();
    let ctx = create_violation_context(&ws, &config, &violations, &summary, None);

    let text_fmt = create_formatter(CheckFormat::Text);
    let text_res = text_fmt.format_report(&ctx).unwrap();
    assert!(text_res.contains("Archon Architecture Sentinel"));

    let json_fmt = create_formatter(CheckFormat::Json);
    let json_res = json_fmt.format_report(&ctx).unwrap();
    let parsed_json: serde_json::Value = serde_json::from_str(&json_res).unwrap();
    assert_eq!(parsed_json["status"], "clean");

    let sarif_fmt = create_formatter(CheckFormat::Sarif);
    let sarif_res = sarif_fmt.format_report(&ctx).unwrap();
    let parsed_sarif: serde_json::Value = serde_json::from_str(&sarif_res).unwrap();
    assert_eq!(parsed_sarif["version"], "2.1.0");
}
