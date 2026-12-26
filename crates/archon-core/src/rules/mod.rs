//! Architectural rule evaluation engine for Archon.
//!
//! Provides the primary [`RuleEngine`] and rule evaluation interfaces for matching
//! source files against architectural layers and enforcing boundary constraints.

pub mod boundary;
pub mod public_api;
pub mod suppression;
pub mod violation;

pub use boundary::{normalize_path, BoundaryEvaluator, LayerMatcher};
pub use public_api::{
    extract_package_root, get_internal_enclosing_dir, LayerFacadeInfo, PublicApiChecker,
    PublicApiEvaluator,
};
pub use suppression::{DirectiveKind, Suppression, SuppressionScope, SuppressionTable};
pub use violation::{
    BoundaryViolation, CycleViolation, PublicApiViolation, SuppressionViolation, Violation,
    ViolationSummary,
};

use crate::config::ArchonConfig;
use crate::error::Result;
use crate::graph::{CodeGraph, CycleDetector};

/// Central rule evaluation engine verifying architectural guardrails across a `CodeGraph`.
#[derive(Debug, Clone)]
pub struct RuleEngine {
    /// Active Archon configuration.
    config: ArchonConfig,
    /// Fast glob matcher for architectural layer classification.
    matcher: LayerMatcher,
    /// Precomputed boundary rule evaluator.
    evaluator: BoundaryEvaluator,
    /// Public API and facade visibility checker.
    checker: PublicApiChecker,
    /// Circular dependency cycle detector.
    detector: CycleDetector,
    /// Suppression table managing inline and file-level ignore pragmas.
    suppressions: SuppressionTable,
    /// Cache of violations suppressed during the most recent evaluation pass.
    last_suppressed: std::sync::Arc<std::sync::RwLock<Vec<Violation>>>,
}

impl RuleEngine {
    /// Constructs a new `RuleEngine` from an `ArchonConfig`.
    ///
    /// Compiles all glob patterns in configured layers into a `GlobSet`,
    /// precomputes all cross-layer boundary constraints into an $O(1)$ lookup table,
    /// initializes the public API and layer facade checker, sets up cycle detection, and configures suppression tracking.
    pub fn new(config: ArchonConfig) -> Result<Self> {
        let matcher = LayerMatcher::new(&config.layers)?;
        let evaluator = BoundaryEvaluator::new(&config)?;
        let checker = PublicApiChecker::new(&config)?;
        let detector = CycleDetector::with_config(config.cycles.clone());
        let suppressions = SuppressionTable::new(config.require_ignore_reason);
        let last_suppressed = std::sync::Arc::new(std::sync::RwLock::new(Vec::new()));
        Ok(Self {
            config,
            matcher,
            evaluator,
            checker,
            detector,
            suppressions,
            last_suppressed,
        })
    }

    /// Returns a shared reference to the active `ArchonConfig`.
    pub fn config(&self) -> &ArchonConfig {
        &self.config
    }

    /// Returns a shared reference to the `LayerMatcher`.
    pub fn matcher(&self) -> &LayerMatcher {
        &self.matcher
    }

    /// Returns a shared reference to the `BoundaryEvaluator`.
    pub fn evaluator(&self) -> &BoundaryEvaluator {
        &self.evaluator
    }

    /// Returns a shared reference to the `PublicApiChecker`.
    pub fn checker(&self) -> &PublicApiChecker {
        &self.checker
    }

    /// Returns a mutable reference to the `PublicApiChecker`.
    pub fn checker_mut(&mut self) -> &mut PublicApiChecker {
        &mut self.checker
    }

    /// Returns a shared reference to the active `SuppressionTable`.
    pub fn suppressions(&self) -> &SuppressionTable {
        &self.suppressions
    }

    /// Returns a mutable reference to the active `SuppressionTable`.
    pub fn suppressions_mut(&mut self) -> &mut SuppressionTable {
        &mut self.suppressions
    }

    /// Parses inline and file-level suppression pragmas from source code and registers them.
    pub fn parse_file_suppressions(&mut self, file: &str, content: &str) {
        self.suppressions.parse_file(file, content);
    }

    /// Removes all suppression directives and suppression violations for the specified file path.
    pub fn remove_file_suppressions(&mut self, file: &str) {
        self.suppressions.remove_file(file);
    }

    /// Replaces all suppression directives and suppression violations for the specified file path.
    pub fn replace_file_suppressions(&mut self, file: &str, content: &str) {
        self.suppressions.remove_file(file);
        self.suppressions.parse_file(file, content);
    }

    /// Registers an individual suppression directive in the engine.
    pub fn register_suppression(&mut self, suppression: Suppression) {
        self.suppressions.add_suppression(suppression);
    }

    /// Merges an existing `SuppressionTable` into the engine's active suppression table.
    pub fn register_suppressions(&mut self, table: SuppressionTable) {
        self.suppressions.merge(table);
    }

    /// Clears all registered suppressions and suppression violations.
    pub fn clear_suppressions(&mut self) {
        self.suppressions.clear();
    }

    /// Returns the list of violations that were suppressed during the last evaluation pass.
    pub fn suppressed_violations(&self) -> Vec<Violation> {
        self.last_suppressed
            .read()
            .map(|l| l.clone())
            .unwrap_or_default()
    }

    /// Assigns architectural layer tags to all nodes in the given `CodeGraph`
    /// based on configured layer glob patterns.
    pub fn assign_layers(&self, graph: &mut CodeGraph) {
        self.matcher.assign_layers(graph);
    }

    /// Evaluates the graph and returns both active violations and suppressed violations.
    pub fn evaluate_with_suppressed(&self, graph: &CodeGraph) -> (Vec<Violation>, Vec<Violation>) {
        let mut violations = self.evaluator.evaluate(graph, &self.matcher);
        if self.checker.is_enabled() {
            let api_violations = self.checker.check_public_api(graph, &self.matcher);
            violations.extend(api_violations.into_iter().map(Violation::from));
        }
        let (active, suppressed) = self.suppressions.partition(violations);
        if let Ok(mut last) = self.last_suppressed.write() {
            *last = suppressed.clone();
        }
        (active, suppressed)
    }

    /// Runs all configured architectural rule checks on the provided `CodeGraph`.
    ///
    /// Evaluates cross-layer boundary constraints and public API facade rules if enabled,
    /// and filters out any violations suppressed by inline or file-level comment pragmas.
    ///
    /// Returns a vector of active (unsuppressed) detected violations and suppression diagnostics.
    pub fn evaluate(&self, graph: &CodeGraph) -> Vec<Violation> {
        let (active, _) = self.evaluate_with_suppressed(graph);
        active
    }

    /// Assigns layer tags in-place and evaluates the graph.
    pub fn evaluate_mut(&self, graph: &mut CodeGraph) -> Vec<Violation> {
        self.assign_layers(graph);
        self.evaluate(graph)
    }

    /// Runs all configured boundary rule checks and returns only unsuppressed `BoundaryViolation` items.
    pub fn check_boundaries(&self, graph: &CodeGraph) -> Vec<BoundaryViolation> {
        let raw = self.evaluator.check_boundaries(graph, &self.matcher);
        raw.into_iter()
            .filter(|b| {
                !self
                    .suppressions
                    .is_suppressed(&Violation::Boundary(b.clone()))
            })
            .collect()
    }

    /// Runs all configured public API and facade rule checks and returns only unsuppressed `PublicApiViolation` items.
    pub fn check_public_api(&self, graph: &CodeGraph) -> Vec<PublicApiViolation> {
        let raw = self.checker.check_public_api(graph, &self.matcher);
        raw.into_iter()
            .filter(|p| {
                !self
                    .suppressions
                    .is_suppressed(&Violation::PublicApi(p.clone()))
            })
            .collect()
    }

    /// Returns a shared reference to the inner `CycleDetector`.
    pub fn cycle_detector(&self) -> &CycleDetector {
        &self.detector
    }

    /// Runs all configured circular dependency checks and returns only unsuppressed `CycleViolation` items.
    ///
    /// Respects `CyclesConfig.enabled`, `CyclesConfig.max_depth`, and `CyclesConfig.ignore_type_only`.
    pub fn check_cycles(&self, graph: &CodeGraph) -> Vec<CycleViolation> {
        if !self.config.cycles.enabled {
            return Vec::new();
        }
        let raw = self.detector.check_cycles(graph);
        raw.into_iter()
            .filter(|c| {
                !self
                    .suppressions
                    .is_suppressed(&Violation::Cycle(c.clone()))
            })
            .collect()
    }

    /// Runs all configured circular dependency checks and returns them as top-level `Violation` items.
    pub fn check_cycle_violations(&self, graph: &CodeGraph) -> Vec<Violation> {
        self.check_cycles(graph)
            .into_iter()
            .map(Violation::from)
            .collect()
    }

    /// Computes summary statistics from a slice of evaluated violations.
    pub fn summary(&self, violations: &[Violation]) -> ViolationSummary {
        ViolationSummary::from_violations(violations)
    }

    /// Evaluates the graph and compares all active violations against a `BaselineStore`,
    /// returning the categorized `BaselineComparison` (baselined, net_new, and stale).
    pub fn evaluate_with_baseline(
        &self,
        graph: &CodeGraph,
        baseline: &crate::baseline::BaselineStore,
    ) -> crate::baseline::BaselineComparison {
        let active = self.evaluate(graph);
        crate::baseline::compare(baseline, &active)
    }

    /// Evaluates the graph, filters active violations against a `BaselineStore`,
    /// and returns only net-new unsuppressed violations.
    pub fn evaluate_filtered_by_baseline(
        &self,
        graph: &CodeGraph,
        baseline: &crate::baseline::BaselineStore,
    ) -> Vec<Violation> {
        let comparison = self.evaluate_with_baseline(graph, baseline);
        comparison.net_new
    }

    /// Compares a slice of active violations against a `BaselineStore`.
    pub fn compare_baseline(
        &self,
        violations: &[Violation],
        baseline: &crate::baseline::BaselineStore,
    ) -> crate::baseline::BaselineComparison {
        crate::baseline::compare(baseline, violations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{LayerDefinition, RuleDefinition, RuleSeverity};
    use crate::graph::edge::GraphEdge;
    use crate::graph::node::GraphNode;
    use crate::types::relation::DependencyKind;
    use crate::types::span::Position;
    use crate::types::Span;

    #[test]
    fn test_rule_engine_lifecycle() {
        let layers = vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("application", vec!["src/application/**".to_string()]),
        ];

        let rules = vec![
            RuleDefinition::allow("application", vec!["domain".to_string()])
                .with_name("AppToDomain"),
        ];

        let config = ArchonConfig {
            layers,
            rules,
            ..Default::default()
        };

        let engine = RuleEngine::new(config).expect("engine initializes");

        let mut graph = CodeGraph::new();
        graph.add_or_get_node(GraphNode::file_node("src/application/service.rs"));
        graph.add_or_get_node(GraphNode::file_node("src/domain/entity.rs"));

        // Allowed edge
        let edge = GraphEdge::new(DependencyKind::RuntimeImport);
        graph
            .add_edge(
                "src/application/service.rs",
                "src/domain/entity.rs",
                edge.clone(),
            )
            .unwrap();

        let violations = engine.evaluate(&graph);
        assert!(violations.is_empty());
        let summary = engine.summary(&violations);
        assert_eq!(summary.total, 0);
        assert!(summary.is_clean());

        // Disallowed edge (domain -> application)
        let span = Span::new(Position::new(5, 1, 40), Position::new(5, 30, 69));
        let bad_edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span);
        graph
            .add_edge(
                "src/domain/entity.rs",
                "src/application/service.rs",
                bad_edge,
            )
            .unwrap();

        // Domain has no allow list and no explicit rule, but let's add layer allowed_dependencies
        let mut config2 = engine.config().clone();
        config2.layers[0].allowed_dependencies = vec!["domain".to_string()];
        let engine2 = RuleEngine::new(config2).unwrap();

        let violations2 = engine2.evaluate(&graph);
        assert_eq!(violations2.len(), 1);
        assert_eq!(violations2[0].severity(), RuleSeverity::Error);
        assert_eq!(violations2[0].line(), Some(5));
        assert_eq!(violations2[0].column(), Some(1));
    }
}
