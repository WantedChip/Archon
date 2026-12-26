//! Architectural diagnostics and telemetry reporting formatters.
//!
//! Provides the [`ReportFormatter`] trait and implementations:
//! - [`TerminalFormatter`]: Kinetic Obsidian ANSI terminal reporter with color degradation,
//!   rich violation cards, source snippets, squiggles, and benchmark throughput telemetry.
//! - [`SarifFormatter`]: OASIS SARIF v2.1.0 schema generator for GitHub Code Scanning integration.
//! - [`JsonFormatter`]: Structured machine-readable JSON array of diagnostics, violations, and summary metrics.

pub mod github_pr;
pub mod json;
pub mod sarif;
pub mod terminal;

pub use github_pr::{
    escape_workflow_message, escape_workflow_property, format_workflow_annotation,
    format_workflow_annotations, normalize_file_path, remediation_guidance, render_impact_mermaid,
    render_violations_mermaid, GithubPrFormatter,
};
pub use json::JsonFormatter;
pub use sarif::SarifFormatter;
pub use terminal::{ColorMode, TerminalFormatter};

/// Clamps a byte index to a valid UTF-8 character boundary in `s` (never exceeding `s.len()`).
pub(crate) fn clamp_to_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Computes visual character indentation width up to a byte offset safely clamped to a char boundary.
pub(crate) fn visual_indent_width(s: &str, byte_col_0: usize) -> usize {
    let safe_col = clamp_to_char_boundary(s, byte_col_0);
    s[..safe_col].chars().count()
}

use std::path::PathBuf;
use std::time::Duration;

use archon_core::config::ArchonConfig;
use archon_core::rules::{Violation, ViolationSummary};

use crate::cli::CheckFormat;

/// Baseline tracking status summary.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BaselineStatus {
    pub baselined_count: usize,
    pub stale_count: usize,
    pub baseline_path: String,
}

/// Execution context and diagnostic payload supplied to report formatters.
#[derive(Debug, Clone)]
pub struct ReportContext<'a> {
    /// Active violations to report (after baseline filtering, if any).
    pub violations: &'a [Violation],
    /// Aggregated summary statistics across error/warn/info severities.
    pub summary: &'a ViolationSummary,
    /// Total number of source files discovered and scanned.
    pub files_scanned: usize,
    /// Total number of directed dependency edges in the inspected code graph.
    pub edges_count: usize,
    /// Total number of active/configured architectural rules evaluated.
    pub rules_count: usize,
    /// Total execution duration of scanning and rule evaluation.
    pub duration: Duration,
    /// Baseline suppression metadata, if a baseline was loaded or active.
    pub baseline_status: Option<&'a BaselineStatus>,
    /// Active Archon configuration.
    pub config: &'a ArchonConfig,
    /// Root directory of the scanned project.
    pub root: PathBuf,
    /// Whether strict mode is enabled (treating warnings as failures).
    pub strict: bool,
    /// Optional downstream blast-radius reachability telemetry.
    pub impact: Option<&'a archon_core::types::ImpactReport>,
}

/// Common trait for all Archon diagnostic and telemetry report formatters.
pub trait ReportFormatter {
    /// Formats the report context into a formatted string representation.
    fn format_report(&self, context: &ReportContext<'_>) -> anyhow::Result<String>;

    /// Writes the formatted report directly to the provided writer.
    fn write_report(
        &self,
        context: &ReportContext<'_>,
        writer: &mut dyn std::io::Write,
    ) -> anyhow::Result<()> {
        let output = self.format_report(context)?;
        writer.write_all(output.as_bytes())?;
        Ok(())
    }
}

/// Factory function instantiating the requested formatter implementation.
pub fn create_formatter(format: CheckFormat) -> Box<dyn ReportFormatter> {
    match format {
        CheckFormat::Text => Box::new(TerminalFormatter::new()),
        CheckFormat::Json => Box::new(JsonFormatter::new()),
        CheckFormat::Sarif => Box::new(SarifFormatter::new()),
        CheckFormat::GithubPr => Box::new(GithubPrFormatter::new()),
    }
}
