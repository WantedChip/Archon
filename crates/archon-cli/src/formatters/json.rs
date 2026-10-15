//! Machine-readable structured JSON diagnostic and telemetry formatter.
//!
//! Outputs complete violation records, execution telemetry, and baseline summaries
//! in structured JSON format for automated CI/CD processing and external tooling.

use archon_core::config::RuleSeverity;
use archon_core::rules::{Violation, ViolationSummary};
use serde::Serialize;
use serde_json::Value;

use super::{ReportContext, ReportFormatter};
use crate::commands::check::BaselineStatus;

/// Structured JSON diagnostic formatter.
#[derive(Debug, Clone, Default)]
pub struct JsonFormatter;

impl JsonFormatter {
    /// Creates a new `JsonFormatter`.
    pub fn new() -> Self {
        Self
    }
}

/// Root JSON payload serialized by [`JsonFormatter`].
#[derive(Debug, Clone, Serialize)]
pub struct JsonReport<'a> {
    /// Schema or tool version.
    pub version: &'static str,
    /// Overall execution status ("clean" or "violations").
    pub status: &'static str,
    /// Total number of files checked (provided for backward compatibility).
    pub files_checked: usize,
    /// Comprehensive performance and graph execution metrics.
    pub metrics: JsonMetrics,
    /// Summary counts of detected violations across severity tiers.
    pub summary: &'a ViolationSummary,
    /// Baseline suppression details, if baseline tracking was active.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<&'a BaselineStatus>,
    /// List of active architectural violations.
    pub violations: Vec<JsonViolationItem<'a>>,
}

/// Execution metrics included in JSON output.
#[derive(Debug, Clone, Serialize)]
pub struct JsonMetrics {
    pub files_scanned: usize,
    pub edges_count: usize,
    pub rules_count: usize,
    pub duration_ms: f64,
    pub duration_micros: u128,
}

/// Diagnostic violation entry serialized into the JSON report.
#[derive(Debug, Clone, Serialize)]
pub struct JsonViolationItem<'a> {
    /// Architectural violation kind ("boundary", "public_api", "suppression", "cycle").
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Name or identifier of the rule that was violated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<&'a str>,
    /// Severity level ("error", "warn", "info", "off").
    pub severity: &'static str,
    /// Source file path where the violation was detected.
    pub file: &'a str,
    /// 1-based source line number, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// 1-based source column number, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    /// 1-based end line number, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<usize>,
    /// 1-based end column number, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_column: Option<usize>,
    /// Actionable human-readable diagnostic message.
    pub message: &'a str,
    /// Recommended remediation or refactoring action.
    pub suggestion: String,
    /// Specific attributes and metadata depending on the violation kind.
    pub details: Value,
}

impl ReportFormatter for JsonFormatter {
    fn format_report(&self, context: &ReportContext<'_>) -> anyhow::Result<String> {
        let has_failures = if context.strict {
            context.summary.errors > 0 || context.summary.warnings > 0
        } else {
            context.summary.errors > 0
        };

        let status = if has_failures { "violations" } else { "clean" };

        let items: Vec<JsonViolationItem<'_>> = context
            .violations
            .iter()
            .map(|v| {
                let kind = match v {
                    Violation::Boundary(_) => "boundary",
                    Violation::PublicApi(_) => "public_api",
                    Violation::Suppression(_) => "suppression",
                    Violation::Cycle(_) => "cycle",
                };

                let sev = match v.severity() {
                    RuleSeverity::Error => "error",
                    RuleSeverity::Warn => "warn",
                    RuleSeverity::Info => "info",
                    RuleSeverity::Off => "off",
                };

                let (end_line, end_col) = if let Some(span) = v.span() {
                    (Some(span.end.line), Some(span.end.column))
                } else {
                    (None, None)
                };

                let (details, suggestion) = extract_details_and_suggestion(v);

                JsonViolationItem {
                    kind,
                    rule: v.rule_name(),
                    severity: sev,
                    file: v.file_path(),
                    line: v.line(),
                    column: v.column(),
                    end_line,
                    end_column: end_col,
                    message: v.message(),
                    suggestion,
                    details,
                }
            })
            .collect();

        let report = JsonReport {
            version: env!("CARGO_PKG_VERSION"),
            status,
            files_checked: context.files_scanned,
            metrics: JsonMetrics {
                files_scanned: context.files_scanned,
                edges_count: context.edges_count,
                rules_count: context.rules_count,
                duration_ms: context.duration.as_secs_f64() * 1000.0,
                duration_micros: context.duration.as_micros(),
            },
            summary: context.summary,
            baseline: context.baseline_status,
            violations: items,
        };

        let json = serde_json::to_string_pretty(&report)?;
        Ok(json)
    }
}

/// Extracts structured metadata details and actionable suggestion for a violation.
fn extract_details_and_suggestion(violation: &Violation) -> (Value, String) {
    match violation {
        Violation::Boundary(b) => {
            let details = serde_json::json!({
                "from_layer": b.from_layer,
                "to_layer": b.to_layer,
                "from_file": b.from_file,
                "to_file": b.to_file,
                "target_symbol": b.target_symbol,
            });
            let suggestion = format!(
                "Invert dependency using an interface in '{}' or move dependent logic to layer '{}'",
                b.from_layer, b.to_layer
            );
            (details, suggestion)
        }
        Violation::PublicApi(p) => {
            let details = serde_json::json!({
                "from_package": p.from_package,
                "to_package": p.to_package,
                "from_file": p.from_file,
                "to_file": p.to_file,
                "target_symbol": p.target_symbol,
                "expected_facade": p.expected_facade,
            });
            let suggestion = if let Some(ref facade) = p.expected_facade {
                format!("Import through the designated public facade '{facade}' instead of accessing internal modules directly")
            } else {
                "Expose this symbol through a public facade or mark it public in package configuration".to_string()
            };
            (details, suggestion)
        }
        Violation::Suppression(s) => {
            let details = serde_json::json!({
                "directive": s.directive,
                "file": s.file,
                "line": s.line,
            });
            let suggestion = format!(
                "Provide an explicit justification reason for '{}' (e.g. '// archon-ignore-line: <reason>') or remove the directive",
                s.directive
            );
            (details, suggestion)
        }
        Violation::Cycle(c) => {
            let bp_val = c.break_point.as_ref().map(|bp| {
                serde_json::json!({
                    "from": bp.from,
                    "to": bp.to,
                    "reason": bp.reason,
                    "is_type_only": bp.kind.is_type_only(),
                })
            });
            let details = serde_json::json!({
                "cycle": c.cycle,
                "files": c.files,
                "is_type_only": c.is_type_only,
                "steps_count": c.steps.len(),
                "break_point": bp_val,
            });
            let suggestion = if let Some(ref bp) = c.break_point {
                format!(
                    "Break circular dependency by decoupling {} -> {} ({})",
                    bp.from, bp.to, bp.reason
                )
            } else {
                "Extract shared types/interfaces to a common module to break the circular dependency cycle".to_string()
            };
            (details, suggestion)
        }
    }
}
