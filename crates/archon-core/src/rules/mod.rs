//! Architectural rule evaluation engine for Archon.
//!
//! Provides the primary [`RuleEngine`] and rule evaluation interfaces for matching
//! source files against architectural layers and enforcing boundary constraints.

pub mod boundary;
pub mod public_api;
pub mod violation;

pub use boundary::{normalize_path, BoundaryEvaluator, LayerMatcher};
pub use public_api::{
    extract_package_root, get_internal_enclosing_dir, LayerFacadeInfo, PublicApiChecker,
    PublicApiEvaluator,
};
pub use violation::{BoundaryViolation, PublicApiViolation, Violation, ViolationSummary};

use crate::config::ArchonConfig;
use crate::error::Result;
use crate::graph::CodeGraph;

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
}

impl RuleEngine {
    /// Constructs a new `RuleEngine` from an `ArchonConfig`.
    ///
    /// Compiles all glob patterns in configured layers into a `GlobSet`,
    /// precomputes all cross-layer boundary constraints into an $O(1)$ lookup table,
    /// and initializes the public API and layer facade checker.
    pub fn new(config: ArchonConfig) -> Result<Self> {
        let matcher = LayerMatcher::new(&config.layers)?;
        let evaluator = BoundaryEvaluator::new(&config)?;
        let checker = PublicApiChecker::new(&config)?;
        Ok(Self {
            config,
            matcher,
            evaluator,
            checker,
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

    /// Assigns architectural layer tags to all nodes in the given `CodeGraph`
    /// based on configured layer glob patterns.
    pub fn assign_layers(&self, graph: &mut CodeGraph) {
        self.matcher.assign_layers(graph);
    }

    /// Runs all configured architectural rule checks on the provided `CodeGraph`.
    ///
    /// Evaluates cross-layer boundary constraints and public API facade rules if enabled.
    ///
    /// Returns a vector of detected violations.
    pub fn evaluate(&self, graph: &CodeGraph) -> Vec<Violation> {
        let mut violations = self.evaluator.evaluate(graph, &self.matcher);
        if self.checker.is_enabled() {
            let api_violations = self.checker.check_public_api(graph, &self.matcher);
            violations.extend(api_violations.into_iter().map(Violation::from));
        }
        violations
    }

    /// Assigns layer tags in-place and evaluates the graph.
    pub fn evaluate_mut(&self, graph: &mut CodeGraph) -> Vec<Violation> {
        self.assign_layers(graph);
        self.evaluate(graph)
    }

    /// Runs all configured boundary rule checks and returns only `BoundaryViolation` items.
    pub fn check_boundaries(&self, graph: &CodeGraph) -> Vec<BoundaryViolation> {
        self.evaluator.check_boundaries(graph, &self.matcher)
    }

    /// Runs all configured public API and facade rule checks and returns only `PublicApiViolation` items.
    pub fn check_public_api(&self, graph: &CodeGraph) -> Vec<PublicApiViolation> {
        self.checker.check_public_api(graph, &self.matcher)
    }

    /// Computes summary statistics from a slice of evaluated violations.
    pub fn summary(&self, violations: &[Violation]) -> ViolationSummary {
        ViolationSummary::from_violations(violations)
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
