//! Diagnostic data structures and violation models for Archon rule evaluation.
//!
//! Defines:
//! - [`BoundaryViolation`]: Detailed diagnostic for an illegal cross-layer dependency.
//! - [`PublicApiViolation`]: Diagnostic for accessing private, internal, or non-facade symbols.
//! - [`Violation`]: Top-level diagnostic enum for all architectural violations.
//! - [`ViolationSummary`]: Aggregated counts and summary telemetry across severity levels.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::RuleSeverity;
use crate::graph::cycle::{CycleBreakPoint, CycleDetector, CycleStep, DetectedCycle};
use crate::graph::CodeGraph;
use crate::types::Span;

/// An architectural boundary violation where a dependency violates layer constraints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryViolation {
    /// Name or identifier of the rule that was violated, if specified in configuration.
    pub rule_name: Option<String>,
    /// The architectural layer originating the dependency (source).
    pub from_layer: String,
    /// The architectural layer being targeted by the dependency (target).
    pub to_layer: String,
    /// Path of the source file containing the violating import or dependency.
    pub from_file: String,
    /// Path of the target file being imported, if known.
    pub to_file: Option<String>,
    /// Name of the imported symbol or entity, if known.
    pub target_symbol: Option<String>,
    /// Precise source code span of the import statement or dependency call site.
    pub span: Option<Span>,
    /// 1-based line number of the import statement, if available.
    pub line: Option<usize>,
    /// 1-based column number of the import statement, if available.
    pub column: Option<usize>,
    /// Diagnostic severity of the violation (`error`, `warn`, `info`, `off`).
    pub severity: RuleSeverity,
    /// Actionable human-readable explanation of why this dependency is forbidden.
    pub message: String,
}

impl BoundaryViolation {
    /// Creates a new `BoundaryViolation` with basic required attributes.
    pub fn new(
        from_layer: impl Into<String>,
        to_layer: impl Into<String>,
        from_file: impl Into<String>,
        severity: RuleSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            rule_name: None,
            from_layer: from_layer.into(),
            to_layer: to_layer.into(),
            from_file: from_file.into(),
            to_file: None,
            target_symbol: None,
            span: None,
            line: None,
            column: None,
            severity,
            message: message.into(),
        }
    }

    /// Attaches the rule name or identifier that triggered this violation.
    pub fn with_rule_name(mut self, rule_name: impl Into<String>) -> Self {
        self.rule_name = Some(rule_name.into());
        self
    }

    /// Attaches the target file path.
    pub fn with_to_file(mut self, to_file: impl Into<String>) -> Self {
        self.to_file = Some(to_file.into());
        self
    }

    /// Attaches the imported symbol or entity name.
    pub fn with_target_symbol(mut self, symbol: impl Into<String>) -> Self {
        self.target_symbol = Some(symbol.into());
        self
    }

    /// Attaches the source code span and extracts line/column coordinates.
    pub fn with_span(mut self, span: Span) -> Self {
        self.line = Some(span.start.line);
        self.column = Some(span.start.column);
        self.span = Some(span);
        self
    }

    /// Attaches explicit 1-based line and column coordinates.
    pub fn with_coordinates(mut self, line: usize, column: usize) -> Self {
        self.line = Some(line);
        self.column = Some(column);
        self
    }
}

impl fmt::Display for BoundaryViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let location = match (self.line, self.column) {
            (Some(line), Some(col)) => format!("{}:{}:{}", self.from_file, line, col),
            (Some(line), None) => format!("{}:{}", self.from_file, line),
            (None, _) => self.from_file.clone(),
        };

        let target_info = match (&self.to_file, &self.target_symbol) {
            (Some(file), Some(sym)) => format!(" (importing '{}' from '{}')", sym, file),
            (Some(file), None) => format!(" (importing from '{}')", file),
            (None, Some(sym)) => format!(" (importing '{}')", sym),
            (None, None) => String::new(),
        };

        write!(
            f,
            "{}: [{}] Layer boundary violation: '{}' -> '{}'{}: {}",
            location, self.severity, self.from_layer, self.to_layer, target_info, self.message
        )
    }
}

/// An architectural violation where a dependency accesses a private, internal, or non-facade entity
/// from across an architectural layer or package boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicApiViolation {
    /// Name or identifier of the rule or layer that triggered this violation, if any.
    pub rule_name: Option<String>,
    /// Name of the source package or layer originating the dependency, if known.
    pub from_package: Option<String>,
    /// Name of the target package or layer being accessed, if known.
    pub to_package: Option<String>,
    /// Path of the source file containing the violating import or dependency.
    pub from_file: String,
    /// Path of the target file being imported directly, if known.
    pub to_file: Option<String>,
    /// Name of the imported symbol or entity, if known.
    pub target_symbol: Option<String>,
    /// Expected facade entry point or public API through which access should occur.
    pub expected_facade: Option<String>,
    /// Precise source code span of the import statement or dependency call site.
    pub span: Option<Span>,
    /// 1-based line number of the import statement, if available.
    pub line: Option<usize>,
    /// 1-based column number of the import statement, if available.
    pub column: Option<usize>,
    /// Diagnostic severity of the violation (`error`, `warn`, `info`, `off`).
    pub severity: RuleSeverity,
    /// Actionable human-readable explanation of why this dependency is forbidden.
    pub message: String,
}

impl PublicApiViolation {
    /// Creates a new `PublicApiViolation` with basic required attributes.
    pub fn new(
        from_file: impl Into<String>,
        severity: RuleSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            rule_name: None,
            from_package: None,
            to_package: None,
            from_file: from_file.into(),
            to_file: None,
            target_symbol: None,
            expected_facade: None,
            span: None,
            line: None,
            column: None,
            severity,
            message: message.into(),
        }
    }

    /// Attaches the rule name or layer facade identifier.
    pub fn with_rule_name(mut self, rule_name: impl Into<String>) -> Self {
        self.rule_name = Some(rule_name.into());
        self
    }

    /// Attaches the source package or layer name.
    pub fn with_from_package(mut self, pkg: impl Into<String>) -> Self {
        self.from_package = Some(pkg.into());
        self
    }

    /// Attaches the target package or layer name.
    pub fn with_to_package(mut self, pkg: impl Into<String>) -> Self {
        self.to_package = Some(pkg.into());
        self
    }

    /// Attaches the target file path.
    pub fn with_to_file(mut self, to_file: impl Into<String>) -> Self {
        self.to_file = Some(to_file.into());
        self
    }

    /// Attaches the imported symbol or entity name.
    pub fn with_target_symbol(mut self, symbol: impl Into<String>) -> Self {
        self.target_symbol = Some(symbol.into());
        self
    }

    /// Attaches the expected facade entry point.
    pub fn with_expected_facade(mut self, facade: impl Into<String>) -> Self {
        self.expected_facade = Some(facade.into());
        self
    }

    /// Attaches the source code span and extracts line/column coordinates.
    pub fn with_span(mut self, span: Span) -> Self {
        self.line = Some(span.start.line);
        self.column = Some(span.start.column);
        self.span = Some(span);
        self
    }

    /// Attaches explicit 1-based line and column coordinates.
    pub fn with_coordinates(mut self, line: usize, column: usize) -> Self {
        self.line = Some(line);
        self.column = Some(column);
        self
    }
}

impl fmt::Display for PublicApiViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let location = match (self.line, self.column) {
            (Some(line), Some(col)) => format!("{}:{}:{}", self.from_file, line, col),
            (Some(line), None) => format!("{}:{}", self.from_file, line),
            (None, _) => self.from_file.clone(),
        };

        let target_info = match (&self.to_file, &self.target_symbol) {
            (Some(file), Some(sym)) => format!(" (accessing '{}' from '{}')", sym, file),
            (Some(file), None) => format!(" (accessing '{}')", file),
            (None, Some(sym)) => format!(" (accessing '{}')", sym),
            (None, None) => String::new(),
        };

        let facade_info = match &self.expected_facade {
            Some(facade) => format!(" [expected facade: '{}']", facade),
            None => String::new(),
        };

        write!(
            f,
            "{}: [{}] Public API violation{}: {}{}",
            location, self.severity, target_info, self.message, facade_info
        )
    }
}

/// An architectural violation indicating an invalid or non-compliant suppression directive
/// (e.g., missing mandatory justification reason).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuppressionViolation {
    /// Path of the source file containing the suppression directive.
    pub file: String,
    /// 1-based line number of the suppression comment.
    pub line: usize,
    /// 1-based column number of the suppression comment, if available.
    pub column: Option<usize>,
    /// The directive keyword used (e.g. "archon-ignore-line", "archon-ignore-next-line", "archon-ignore-file").
    pub directive: String,
    /// Precise source code span of the suppression comment.
    pub span: Option<Span>,
    /// Diagnostic severity of the violation (`error`, `warn`, `info`, `off`).
    pub severity: RuleSeverity,
    /// Actionable human-readable explanation of why this suppression directive is invalid.
    pub message: String,
}

impl SuppressionViolation {
    /// Creates a new `SuppressionViolation`.
    pub fn new(
        file: impl Into<String>,
        line: usize,
        directive: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            column: None,
            directive: directive.into(),
            span: None,
            severity: RuleSeverity::Error,
            message: message.into(),
        }
    }

    /// Attaches the 1-based column coordinate.
    pub fn with_column(mut self, column: usize) -> Self {
        self.column = Some(column);
        self
    }

    /// Attaches the source code span and extracts line/column coordinates.
    pub fn with_span(mut self, span: Span) -> Self {
        self.line = span.start.line;
        self.column = Some(span.start.column);
        self.span = Some(span);
        self
    }

    /// Sets the diagnostic severity.
    pub fn with_severity(mut self, severity: RuleSeverity) -> Self {
        self.severity = severity;
        self
    }
}

impl fmt::Display for SuppressionViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let location = match self.column {
            Some(col) => format!("{}:{}:{}", self.file, self.line, col),
            None => format!("{}:{}", self.file, self.line),
        };
        write!(
            f,
            "{}: [{}] Suppression directive violation ({}): {}",
            location, self.severity, self.directive, self.message
        )
    }
}

/// An architectural violation indicating a circular dependency loop between files or entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleViolation {
    /// Diagnostic severity of the cycle violation (`error`, `warn`, `info`, `off`).
    pub severity: RuleSeverity,
    /// Path of participating node IDs in the cycle, starting and ending at the root node.
    pub cycle: Vec<String>,
    /// Detailed steps/edges connecting adjacent nodes along the cycle path.
    pub steps: Vec<CycleStep>,
    /// Unique participating files in this circular dependency loop.
    pub files: Vec<String>,
    /// Whether all edges in the cycle are compile-time type-only imports.
    pub is_type_only: bool,
    /// Suggested break point for decoupling this cycle.
    pub break_point: Option<CycleBreakPoint>,
    /// Formatted diagnostic message.
    pub message: String,
}

impl CycleViolation {
    /// Creates a new `CycleViolation`.
    pub fn new(
        cycle: Vec<String>,
        steps: Vec<CycleStep>,
        severity: RuleSeverity,
        message: impl Into<String>,
    ) -> Self {
        let mut files = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for step in &steps {
            if let Some(ref f) = step.from_file {
                if seen.insert(f.clone()) {
                    files.push(f.clone());
                }
            }
        }
        let is_type_only = !steps.is_empty() && steps.iter().all(|s| s.kind.is_type_only());
        Self {
            severity,
            cycle,
            steps,
            files,
            is_type_only,
            break_point: None,
            message: message.into(),
        }
    }

    /// Attaches a suggested break point.
    pub fn with_break_point(mut self, break_point: CycleBreakPoint) -> Self {
        self.break_point = Some(break_point);
        self
    }

    /// Overrides or sets participating files.
    pub fn with_files(mut self, files: Vec<String>) -> Self {
        self.files = files;
        self
    }

    /// Explicitly sets whether this cycle is type-only.
    pub fn with_is_type_only(mut self, is_type_only: bool) -> Self {
        self.is_type_only = is_type_only;
        self
    }

    /// Returns the primary source file for reporting (first step's from_file or first node).
    pub fn from_file(&self) -> &str {
        if let Some(first_step) = self.steps.first() {
            if let Some(ref f) = first_step.from_file {
                return f.as_str();
            }
        }
        if let Some(f) = self.files.first() {
            return f.as_str();
        }
        if let Some(n) = self.cycle.first() {
            return n.as_str();
        }
        ""
    }

    /// Returns the primary 1-based source line number, if available.
    pub fn line(&self) -> Option<usize> {
        self.steps.first().and_then(|s| s.line)
    }

    /// Returns the primary 1-based source column number, if available.
    pub fn column(&self) -> Option<usize> {
        self.steps.first().and_then(|s| s.column)
    }

    /// Returns the primary source span, if available.
    pub fn span(&self) -> Option<&Span> {
        self.steps.first().and_then(|s| s.span.as_ref())
    }

    /// Returns the suggested break point, if available.
    pub fn break_point(&self) -> Option<&CycleBreakPoint> {
        self.break_point.as_ref()
    }
}

impl DetectedCycle {
    /// Converts this detected cycle into a `CycleViolation` diagnostic.
    pub fn to_violation(&self, severity: RuleSeverity) -> CycleViolation {
        let cycle_str = self.nodes.join(" -> ");
        let node_count = self.files.len().max(self.nodes.len().saturating_sub(1));
        let message = format!(
            "Circular dependency detected ({} nodes): {}",
            node_count, cycle_str
        );

        CycleViolation {
            severity,
            cycle: self.nodes.clone(),
            steps: self.steps.clone(),
            files: self.files.clone(),
            is_type_only: self.is_type_only,
            break_point: self.break_point.clone(),
            message,
        }
    }
}

impl CycleDetector {
    /// Detects circular dependency loops and converts them into `CycleViolation` diagnostics.
    pub fn check_cycles(&self, graph: &CodeGraph) -> Vec<CycleViolation> {
        let detected = self.detect_cycles(graph);
        let severity = self.config().severity;
        detected
            .into_iter()
            .map(|c| c.to_violation(severity))
            .collect()
    }
}

impl fmt::Display for CycleViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let location = match (self.line(), self.column()) {
            (Some(line), Some(col)) => format!("{}:{}:{}", self.from_file(), line, col),
            (Some(line), None) => format!("{}:{}", self.from_file(), line),
            (None, _) => self.from_file().to_string(),
        };

        let break_str = match &self.break_point {
            Some(bp) => format!(
                " (suggested break: {} -> {} [{}])",
                bp.from, bp.to, bp.reason
            ),
            None => String::new(),
        };

        write!(
            f,
            "{}: [{}] {}{}",
            location, self.severity, self.message, break_str
        )
    }
}

/// Top-level architectural violation diagnostic model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Violation {
    /// Cross-layer boundary constraint violation.
    Boundary(BoundaryViolation),
    /// Public API or layer facade visibility violation.
    PublicApi(PublicApiViolation),
    /// Suppression directive validation violation (e.g. missing justification).
    Suppression(SuppressionViolation),
    /// Circular dependency loop violation.
    Cycle(CycleViolation),
}

impl Violation {
    /// Returns the diagnostic severity of this violation.
    pub fn severity(&self) -> RuleSeverity {
        match self {
            Self::Boundary(b) => b.severity,
            Self::PublicApi(p) => p.severity,
            Self::Suppression(s) => s.severity,
            Self::Cycle(c) => c.severity,
        }
    }

    /// Returns the source file path where this violation originated.
    pub fn file_path(&self) -> &str {
        match self {
            Self::Boundary(b) => &b.from_file,
            Self::PublicApi(p) => &p.from_file,
            Self::Suppression(s) => &s.file,
            Self::Cycle(c) => c.from_file(),
        }
    }

    /// Returns the 1-based source line number, if available.
    pub fn line(&self) -> Option<usize> {
        match self {
            Self::Boundary(b) => b.line,
            Self::PublicApi(p) => p.line,
            Self::Suppression(s) => Some(s.line),
            Self::Cycle(c) => c.line(),
        }
    }

    /// Returns the 1-based source column number, if available.
    pub fn column(&self) -> Option<usize> {
        match self {
            Self::Boundary(b) => b.column,
            Self::PublicApi(p) => p.column,
            Self::Suppression(s) => s.column,
            Self::Cycle(c) => c.column(),
        }
    }

    /// Returns the source code span, if available.
    pub fn span(&self) -> Option<&Span> {
        match self {
            Self::Boundary(b) => b.span.as_ref(),
            Self::PublicApi(p) => p.span.as_ref(),
            Self::Suppression(s) => s.span.as_ref(),
            Self::Cycle(c) => c.span(),
        }
    }

    /// Returns the human-readable diagnostic message.
    pub fn message(&self) -> &str {
        match self {
            Self::Boundary(b) => &b.message,
            Self::PublicApi(p) => &p.message,
            Self::Suppression(s) => &s.message,
            Self::Cycle(c) => &c.message,
        }
    }

    /// Returns the rule name or category associated with this violation, if known.
    pub fn rule_name(&self) -> Option<&str> {
        match self {
            Self::Boundary(b) => b.rule_name.as_deref(),
            Self::PublicApi(p) => p.rule_name.as_deref(),
            Self::Suppression(_) => Some("suppression"),
            Self::Cycle(_) => Some("cycles"),
        }
    }

    /// Returns true if this violation has Error severity.
    pub fn is_error(&self) -> bool {
        self.severity() == RuleSeverity::Error
    }

    /// Returns true if this violation has Warn severity.
    pub fn is_warn(&self) -> bool {
        self.severity() == RuleSeverity::Warn
    }

    /// Returns true if this violation has Info severity.
    pub fn is_info(&self) -> bool {
        self.severity() == RuleSeverity::Info
    }

    /// Convenience accessor to inner `BoundaryViolation` if this is a boundary violation.
    pub fn as_boundary(&self) -> Option<&BoundaryViolation> {
        match self {
            Self::Boundary(b) => Some(b),
            _ => None,
        }
    }

    /// Convenience accessor to inner `PublicApiViolation` if this is a public API violation.
    pub fn as_public_api(&self) -> Option<&PublicApiViolation> {
        match self {
            Self::PublicApi(p) => Some(p),
            _ => None,
        }
    }

    /// Convenience accessor to inner `SuppressionViolation` if this is a suppression violation.
    pub fn as_suppression(&self) -> Option<&SuppressionViolation> {
        match self {
            Self::Suppression(s) => Some(s),
            _ => None,
        }
    }

    /// Convenience accessor to inner `CycleViolation` if this is a cycle violation.
    pub fn as_cycle(&self) -> Option<&CycleViolation> {
        match self {
            Self::Cycle(c) => Some(c),
            _ => None,
        }
    }

    /// Returns true if this is a suppression directive violation.
    pub fn is_suppression(&self) -> bool {
        matches!(self, Self::Suppression(_))
    }

    /// Returns true if this is a circular dependency violation.
    pub fn is_cycle(&self) -> bool {
        matches!(self, Self::Cycle(_))
    }
}

impl From<BoundaryViolation> for Violation {
    fn from(v: BoundaryViolation) -> Self {
        Self::Boundary(v)
    }
}

impl From<PublicApiViolation> for Violation {
    fn from(v: PublicApiViolation) -> Self {
        Self::PublicApi(v)
    }
}

impl From<SuppressionViolation> for Violation {
    fn from(v: SuppressionViolation) -> Self {
        Self::Suppression(v)
    }
}

impl From<CycleViolation> for Violation {
    fn from(v: CycleViolation) -> Self {
        Self::Cycle(v)
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boundary(b) => write!(f, "{}", b),
            Self::PublicApi(p) => write!(f, "{}", p),
            Self::Suppression(s) => write!(f, "{}", s),
            Self::Cycle(c) => write!(f, "{}", c),
        }
    }
}

/// Summary statistics of rule evaluation results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ViolationSummary {
    /// Number of error-level violations.
    pub errors: usize,
    /// Number of warning-level violations.
    pub warnings: usize,
    /// Number of info-level violations.
    pub infos: usize,
    /// Total count of all violations.
    pub total: usize,
}

impl ViolationSummary {
    /// Computes summary statistics from a slice of violations.
    pub fn from_violations(violations: &[Violation]) -> Self {
        let mut summary = Self::default();
        for v in violations {
            match v.severity() {
                RuleSeverity::Error => summary.errors += 1,
                RuleSeverity::Warn => summary.warnings += 1,
                RuleSeverity::Info => summary.infos += 1,
                RuleSeverity::Off => {}
            }
        }
        summary.total = summary.errors + summary.warnings + summary.infos;
        summary
    }

    /// Returns true if there are zero error-level violations.
    pub fn is_clean(&self) -> bool {
        self.errors == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Position;

    #[test]
    fn test_boundary_violation_builder_and_display() {
        let span = Span::new(Position::new(14, 5, 210), Position::new(14, 32, 237));
        let violation = BoundaryViolation::new(
            "domain",
            "infrastructure",
            "src/domain/order.rs",
            RuleSeverity::Error,
            "Domain entities must remain pure and cannot import infrastructure adapters",
        )
        .with_rule_name("Domain Isolation")
        .with_to_file("src/infrastructure/db.rs")
        .with_target_symbol("DbConnection")
        .with_span(span);

        assert_eq!(violation.rule_name.as_deref(), Some("Domain Isolation"));
        assert_eq!(violation.from_layer, "domain");
        assert_eq!(violation.to_layer, "infrastructure");
        assert_eq!(violation.from_file, "src/domain/order.rs");
        assert_eq!(
            violation.to_file.as_deref(),
            Some("src/infrastructure/db.rs")
        );
        assert_eq!(violation.target_symbol.as_deref(), Some("DbConnection"));
        assert_eq!(violation.line, Some(14));
        assert_eq!(violation.column, Some(5));
        assert_eq!(violation.severity, RuleSeverity::Error);

        let formatted = violation.to_string();
        assert!(formatted.contains("src/domain/order.rs:14:5"));
        assert!(formatted.contains("[error]"));
        assert!(formatted.contains("'domain' -> 'infrastructure'"));
        assert!(formatted.contains("importing 'DbConnection' from 'src/infrastructure/db.rs'"));
    }

    #[test]
    fn test_violation_enum_and_summary() {
        let v1: Violation = BoundaryViolation::new(
            "application",
            "presentation",
            "src/app/service.rs",
            RuleSeverity::Error,
            "Application cannot depend on Presentation",
        )
        .with_coordinates(20, 1)
        .into();

        let v2: Violation = BoundaryViolation::new(
            "infrastructure",
            "domain",
            "src/infra/repo.rs",
            RuleSeverity::Warn,
            "Direct domain dependency is warned",
        )
        .into();

        let v3: Violation = BoundaryViolation::new(
            "domain",
            "domain",
            "src/domain/entity.rs",
            RuleSeverity::Info,
            "Intra-layer information",
        )
        .into();

        assert!(v1.is_error());
        assert!(!v1.is_warn());
        assert_eq!(v1.line(), Some(20));
        assert_eq!(v1.column(), Some(1));
        assert_eq!(v1.file_path(), "src/app/service.rs");

        let summary = ViolationSummary::from_violations(&[v1, v2, v3]);
        assert_eq!(summary.errors, 1);
        assert_eq!(summary.warnings, 1);
        assert_eq!(summary.infos, 1);
        assert_eq!(summary.total, 3);
        assert!(!summary.is_clean());
    }

    #[test]
    fn test_public_api_violation_builder_and_display() {
        let span = Span::new(Position::new(10, 1, 150), Position::new(10, 45, 194));
        let violation = PublicApiViolation::new(
            "packages/app/src/main.ts",
            RuleSeverity::Error,
            "Direct import into internal module is disallowed",
        )
        .with_from_package("app")
        .with_to_package("core")
        .with_to_file("packages/core/src/internal/crypto.ts")
        .with_target_symbol("encrypt")
        .with_expected_facade("packages/core/src/index.ts")
        .with_span(span);

        assert_eq!(violation.from_package.as_deref(), Some("app"));
        assert_eq!(violation.to_package.as_deref(), Some("core"));
        assert_eq!(violation.from_file, "packages/app/src/main.ts");
        assert_eq!(
            violation.to_file.as_deref(),
            Some("packages/core/src/internal/crypto.ts")
        );
        assert_eq!(violation.target_symbol.as_deref(), Some("encrypt"));
        assert_eq!(
            violation.expected_facade.as_deref(),
            Some("packages/core/src/index.ts")
        );
        assert_eq!(violation.line, Some(10));
        assert_eq!(violation.column, Some(1));
        assert_eq!(violation.severity, RuleSeverity::Error);

        let formatted = violation.to_string();
        assert!(formatted.contains("packages/app/src/main.ts:10:1"));
        assert!(formatted.contains("[error]"));
        assert!(formatted.contains("Public API violation"));
        assert!(formatted.contains("packages/core/src/index.ts"));

        let v: Violation = violation.into();
        assert!(v.is_error());
        assert_eq!(
            v.as_public_api().unwrap().target_symbol.as_deref(),
            Some("encrypt")
        );
        assert!(v.as_boundary().is_none());
    }

    #[test]
    fn test_suppression_violation_builder_and_display() {
        let span = Span::new(Position::new(12, 1, 100), Position::new(12, 20, 119));
        let sv = SuppressionViolation::new(
            "src/service.ts",
            12,
            "archon-ignore-line",
            "Suppression directive requires an explicit justification reason",
        )
        .with_column(1)
        .with_span(span);

        assert_eq!(sv.file, "src/service.ts");
        assert_eq!(sv.line, 12);
        assert_eq!(sv.column, Some(1));
        assert_eq!(sv.directive, "archon-ignore-line");
        assert_eq!(sv.severity, RuleSeverity::Error);
        assert!(sv.to_string().contains("src/service.ts:12:1"));
        assert!(sv.to_string().contains("[error]"));
        assert!(sv.to_string().contains("archon-ignore-line"));

        let v: Violation = sv.into();
        assert!(v.is_error());
        assert!(v.is_suppression());
        assert_eq!(v.file_path(), "src/service.ts");
        assert_eq!(v.line(), Some(12));
        assert_eq!(v.column(), Some(1));
        assert_eq!(v.rule_name(), Some("suppression"));
        assert_eq!(v.as_suppression().unwrap().directive, "archon-ignore-line");
    }
}
