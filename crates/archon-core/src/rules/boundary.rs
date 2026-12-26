//! Layer matcher and boundary rule evaluator for Archon.
//!
//! Provides:
//! - [`LayerMatcher`]: Fast glob matching and indexing via `globset::GlobSet` to assign
//!   source files and entities in `CodeGraph` to architectural layers.
//! - [`BoundaryEvaluator`]: High-performance boundary rule evaluator caching layer
//!   constraints in an $O(1)$ matrix for sub-millisecond evaluation.

use std::collections::{HashMap, HashSet};

use globset::{Glob, GlobSet, GlobSetBuilder};
use petgraph::visit::{EdgeRef, IntoEdgeReferences, NodeIndexable};

use crate::config::{ArchonConfig, LayerDefinition, RuleMode, RuleSeverity};
use crate::error::{ArchonError, Result};
use crate::graph::{CodeGraph, GraphNode, GraphNodeKind};
use crate::rules::violation::{BoundaryViolation, Violation};

/// Normalizes a file path for consistent cross-platform glob matching.
///
/// Converts Windows backslashes (`\`) to standard slashes (`/`) and strips
/// leading `./` prefixes.
pub fn normalize_path(path: &str) -> String {
    let mut normalized = path.replace('\\', "/");
    while let Some(stripped) = normalized.strip_prefix("./") {
        normalized = stripped.to_string();
    }
    normalized
}

/// Fast glob matcher assigning source files and entities to architectural layers.
#[derive(Debug, Clone)]
pub struct LayerMatcher {
    /// Compiled glob set matching all configured layer patterns.
    glob_set: GlobSet,
    /// Maps each glob pattern index to its corresponding architectural layer index.
    pattern_to_layer_id: Vec<usize>,
    /// Array of declared layer names indexed by layer ID.
    layer_names: Vec<String>,
    /// Map of layer name to layer ID for fast lookup.
    layer_indices: HashMap<String, usize>,
}

impl LayerMatcher {
    /// Compiles a new `LayerMatcher` from a slice of layer definitions.
    pub fn new(layers: &[LayerDefinition]) -> Result<Self> {
        let mut builder = GlobSetBuilder::new();
        let mut pattern_to_layer_id = Vec::new();
        let mut layer_names = Vec::with_capacity(layers.len());
        let mut layer_indices = HashMap::with_capacity(layers.len());

        for (idx, layer) in layers.iter().enumerate() {
            layer_names.push(layer.name.clone());
            layer_indices.insert(layer.name.clone(), idx);

            for pattern in &layer.patterns {
                let glob = Glob::new(pattern).map_err(|e| {
                    ArchonError::ConfigError(format!(
                        "Invalid glob pattern '{}' in layer '{}': {}",
                        pattern, layer.name, e
                    ))
                })?;
                builder.add(glob);
                pattern_to_layer_id.push(idx);
            }
        }

        let glob_set = builder.build().map_err(|e| {
            ArchonError::ConfigError(format!("Failed to build GlobSet for layer matcher: {}", e))
        })?;

        Ok(Self {
            glob_set,
            pattern_to_layer_id,
            layer_names,
            layer_indices,
        })
    }

    /// Resolves the layer index (`LayerId`) for the given file path.
    pub fn resolve_layer_id(&self, file_path: &str) -> Option<usize> {
        let normalized = normalize_path(file_path);
        let matches = self.glob_set.matches(&normalized);
        if let Some(&idx) = matches.first() {
            return Some(self.pattern_to_layer_id[idx]);
        }
        if !normalized.ends_with('/') {
            let with_slash = format!("{}/", normalized);
            let matches_slash = self.glob_set.matches(&with_slash);
            if let Some(&idx) = matches_slash.first() {
                return Some(self.pattern_to_layer_id[idx]);
            }
        }
        None
    }

    /// Resolves the architectural layer name for the given file path.
    pub fn resolve_layer(&self, file_path: &str) -> Option<&str> {
        self.resolve_layer_id(file_path)
            .map(|id| self.layer_names[id].as_str())
    }

    /// Resolves the architectural layer index for a `GraphNode`.
    pub fn resolve_node_layer_id(&self, node: &GraphNode) -> Option<usize> {
        if let Some(ref layer) = node.layer {
            return self.layer_indices.get(layer.as_str()).copied();
        }

        if let Some(ref path) = node.file_path {
            if let Some(id) = self.resolve_layer_id(path) {
                return Some(id);
            }
        }

        if let Some(id) = self.resolve_layer_id(&node.name) {
            return Some(id);
        }
        if let Some(id) = self.resolve_layer_id(&node.id) {
            return Some(id);
        }

        if let Some(pos) = node.id.find("::") {
            let prefix = &node.id[..pos];
            if let Some(id) = self.resolve_layer_id(prefix) {
                return Some(id);
            }
        }

        None
    }

    /// Resolves the architectural layer name of a `GraphNode`.
    pub fn resolve_node_layer<'a>(&'a self, node: &'a GraphNode) -> Option<&'a str> {
        if let Some(ref layer) = node.layer {
            return Some(layer.as_str());
        }

        self.resolve_node_layer_id(node)
            .map(|id| self.layer_names[id].as_str())
    }

    /// Returns the layer name for the given layer ID.
    pub fn layer_name(&self, id: usize) -> &str {
        &self.layer_names[id]
    }

    /// Returns the total count of declared layers.
    pub fn layer_count(&self) -> usize {
        self.layer_names.len()
    }

    /// Returns true if the specified layer name is registered in this matcher.
    pub fn is_known_layer(&self, layer: &str) -> bool {
        self.layer_indices.contains_key(layer)
    }

    /// Populates or updates the `layer` field on all nodes in `graph` matching configured patterns.
    pub fn assign_layers(&self, graph: &mut CodeGraph) {
        for node in graph.raw_graph_mut().node_weights_mut() {
            if node.layer.is_none() {
                if let Some(ref path) = node.file_path {
                    if let Some(layer) = self.resolve_layer(path) {
                        node.layer = Some(layer.to_string());
                        continue;
                    }
                }

                if let Some(layer) = self.resolve_layer(&node.name) {
                    node.layer = Some(layer.to_string());
                    continue;
                }
                if let Some(layer) = self.resolve_layer(&node.id) {
                    node.layer = Some(layer.to_string());
                    continue;
                }

                if let Some(pos) = node.id.find("::") {
                    let prefix = &node.id[..pos];
                    if let Some(layer) = self.resolve_layer(prefix) {
                        node.layer = Some(layer.to_string());
                    }
                }
            }
        }
    }
}

/// Internal precomputed violation constraint for a specific `(from_layer, to_layer)` pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrecomputedConstraint {
    /// Violating rule name or identifier.
    pub rule_name: Option<String>,
    /// Violation severity.
    pub severity: RuleSeverity,
    /// Human-readable diagnostic message.
    pub message: String,
}

/// High-performance boundary rule evaluator caching layer constraints in a flat matrix.
#[derive(Debug, Clone)]
pub struct BoundaryEvaluator {
    /// Number of architectural layers.
    num_layers: usize,
    /// Flat $N \times N$ constraint matrix: `matrix[from_id * num_layers + to_id]`.
    matrix: Vec<Vec<PrecomputedConstraint>>,
}

impl BoundaryEvaluator {
    /// Precomputes and indexes all layer boundary constraints defined in `config`.
    pub fn new(config: &ArchonConfig) -> Result<Self> {
        let num_layers = config.layers.len();
        let mut matrix = vec![Vec::new(); num_layers * num_layers];

        let layer_names: Vec<String> = config.layers.iter().map(|l| l.name.clone()).collect();
        let layer_indices: HashMap<&str, usize> = layer_names
            .iter()
            .enumerate()
            .map(|(idx, name)| (name.as_str(), idx))
            .collect();

        // Evaluate pair (from, to) across all declared layers
        for (from_idx, from) in layer_names.iter().enumerate() {
            for (to_idx, to) in layer_names.iter().enumerate() {
                let mut constraints = Vec::new();
                let is_self = from_idx == to_idx;

                // 1. Check explicit rules in config.rules
                for rule in &config.rules {
                    if rule.severity == RuleSeverity::Off {
                        continue;
                    }

                    let matches_from = rule.from == *from || rule.from == "*";
                    if !matches_from {
                        continue;
                    }

                    // Deny check
                    let is_explicitly_denied = rule.deny.iter().any(|d| d == to || d == "*")
                        || ((rule.to.as_deref() == Some(to) || rule.to.as_deref() == Some("*"))
                            && rule.mode.unwrap_or(RuleMode::Deny) == RuleMode::Deny);

                    if is_explicitly_denied {
                        let msg = rule.message.clone().unwrap_or_else(|| {
                            format!(
                                "Dependency from layer '{}' to layer '{}' is explicitly forbidden{}",
                                from,
                                to,
                                rule.name
                                    .as_ref()
                                    .map(|n| format!(" by rule '{}'", n))
                                    .unwrap_or_default()
                            )
                        });

                        constraints.push(PrecomputedConstraint {
                            rule_name: rule.name.clone(),
                            severity: rule.severity,
                            message: msg,
                        });
                        continue;
                    }

                    // Allow check (only applies if target is not self or if rule has explicit allow)
                    let has_allow_list = !rule.allow.is_empty()
                        || (rule.to.is_some() && rule.mode == Some(RuleMode::Allow))
                        || (rule.deny.is_empty() && rule.to.is_none() && rule.mode.is_none());

                    if has_allow_list && !is_self {
                        let is_allowed = rule.allow.iter().any(|a| a == to || a == "*")
                            || ((rule.to.as_deref() == Some(to)
                                || rule.to.as_deref() == Some("*"))
                                && rule.mode == Some(RuleMode::Allow));

                        if !is_allowed {
                            let msg = rule.message.clone().unwrap_or_else(|| {
                                format!(
                                    "Layer '{}' is not allowed to depend on layer '{}'{}",
                                    from,
                                    to,
                                    rule.name
                                        .as_ref()
                                        .map(|n| format!(" by rule '{}'", n))
                                        .unwrap_or_default()
                                )
                            });

                            constraints.push(PrecomputedConstraint {
                                rule_name: rule.name.clone(),
                                severity: rule.severity,
                                message: msg,
                            });
                        }
                    }
                }

                // 2. Check layer-level `allowed_dependencies` if no explicit rule already failed with Error
                let has_error = constraints
                    .iter()
                    .any(|c| c.severity == RuleSeverity::Error);
                if !has_error && !is_self {
                    if let Some(layer_def) = config.layers.iter().find(|l| l.name == *from) {
                        if !layer_def.allowed_dependencies.is_empty() {
                            let is_allowed = layer_def
                                .allowed_dependencies
                                .iter()
                                .any(|d| d == to || d == "*");

                            if !is_allowed {
                                constraints.push(PrecomputedConstraint {
                                    rule_name: Some(format!("{}_allowed_dependencies", from)),
                                    severity: RuleSeverity::Error,
                                    message: format!(
                                        "Layer '{}' is not permitted to depend on layer '{}' (allowed: [{}])",
                                        from,
                                        to,
                                        layer_def.allowed_dependencies.join(", ")
                                    ),
                                });
                            }
                        }
                    }
                }

                if !constraints.is_empty() {
                    matrix[from_idx * num_layers + to_idx] = constraints;
                }
            }
        }

        let _ = layer_indices;
        Ok(Self { num_layers, matrix })
    }

    /// Returns precomputed constraints for the given layer IDs.
    #[inline(always)]
    pub fn get_constraints(&self, from_id: usize, to_id: usize) -> &[PrecomputedConstraint] {
        if from_id < self.num_layers && to_id < self.num_layers {
            &self.matrix[from_id * self.num_layers + to_id]
        } else {
            &[]
        }
    }

    /// Evaluates cross-layer boundary constraints over all edges in `graph`.
    ///
    /// Emits a list of `BoundaryViolation` diagnostics for every illegal cross-layer dependency.
    pub fn check_boundaries(
        &self,
        graph: &CodeGraph,
        matcher: &LayerMatcher,
    ) -> Vec<BoundaryViolation> {
        let raw_graph = graph.raw_graph();
        let node_bound = raw_graph.node_bound();

        // Precompute node layer IDs once for all nodes in graph ($O(V)$ instead of $O(E)$ hash lookups)
        let mut node_layer_ids: Vec<Option<usize>> = vec![None; node_bound];
        for node_idx in raw_graph.node_indices() {
            let node = &raw_graph[node_idx];
            node_layer_ids[node_idx.index()] = matcher.resolve_node_layer_id(node);
        }

        let mut violations = Vec::new();
        // Fast integer-based dedup set: (source_node_idx, target_node_idx, line, col, constraint_idx)
        let mut seen = HashSet::new();

        for edge_ref in raw_graph.edge_references() {
            let src_idx = edge_ref.source();
            let tgt_idx = edge_ref.target();

            let Some(from_id) = node_layer_ids[src_idx.index()] else {
                continue;
            };
            let Some(to_id) = node_layer_ids[tgt_idx.index()] else {
                continue;
            };

            let constraints = self.get_constraints(from_id, to_id);
            if constraints.is_empty() {
                continue;
            }

            let source_node = &raw_graph[src_idx];
            let target_node = &raw_graph[tgt_idx];
            let edge = edge_ref.weight();

            let from_layer = matcher.layer_name(from_id);
            let to_layer = matcher.layer_name(to_id);

            let from_file = source_node.file_path.as_deref().unwrap_or(
                if source_node.kind == GraphNodeKind::File {
                    &source_node.name
                } else {
                    &source_node.id
                },
            );

            let to_file = target_node.file_path.clone().or_else(|| {
                if target_node.kind == GraphNodeKind::File {
                    Some(target_node.name.clone())
                } else {
                    None
                }
            });

            let target_symbol = Some(target_node.name.clone());

            for (c_idx, constraint) in constraints.iter().enumerate() {
                if !edge.call_sites.is_empty() {
                    for span in &edge.call_sites {
                        let dedup_key = (
                            src_idx.index(),
                            tgt_idx.index(),
                            Some(span.start.line),
                            Some(span.start.column),
                            c_idx,
                        );

                        if seen.insert(dedup_key) {
                            let mut v = BoundaryViolation::new(
                                from_layer,
                                to_layer,
                                from_file,
                                constraint.severity,
                                &constraint.message,
                            )
                            .with_span(*span);

                            if let Some(ref tf) = to_file {
                                v = v.with_to_file(tf);
                            }
                            if let Some(ref sym) = target_symbol {
                                v = v.with_target_symbol(sym);
                            }
                            if let Some(ref rn) = constraint.rule_name {
                                v = v.with_rule_name(rn);
                            }

                            violations.push(v);
                        }
                    }
                } else {
                    let (line, column) = match source_node.span {
                        Some(s) => (Some(s.start.line), Some(s.start.column)),
                        None => (None, None),
                    };

                    let dedup_key = (src_idx.index(), tgt_idx.index(), line, column, c_idx);

                    if seen.insert(dedup_key) {
                        let mut v = BoundaryViolation::new(
                            from_layer,
                            to_layer,
                            from_file,
                            constraint.severity,
                            &constraint.message,
                        );

                        if let Some(ref tf) = to_file {
                            v = v.with_to_file(tf);
                        }
                        if let Some(ref sym) = target_symbol {
                            v = v.with_target_symbol(sym);
                        }
                        if let Some(s) = source_node.span {
                            v = v.with_span(s);
                        }
                        if let Some(ref rn) = constraint.rule_name {
                            v = v.with_rule_name(rn);
                        }

                        violations.push(v);
                    }
                }
            }
        }

        // Sort violations deterministically by file, line, column, rule
        violations.sort_by(|a, b| {
            a.from_file
                .cmp(&b.from_file)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.column.cmp(&b.column))
                .then_with(|| a.rule_name.cmp(&b.rule_name))
                .then_with(|| a.to_layer.cmp(&b.to_layer))
        });

        violations
    }

    /// Evaluates cross-layer boundary constraints and converts them to generic `Violation` items.
    pub fn evaluate(&self, graph: &CodeGraph, matcher: &LayerMatcher) -> Vec<Violation> {
        self.check_boundaries(graph, matcher)
            .into_iter()
            .map(Violation::from)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleDefinition;
    use crate::graph::edge::GraphEdge;
    use crate::types::relation::DependencyKind;
    use crate::types::span::Position;
    use crate::types::Span;

    #[test]
    fn test_path_normalization() {
        assert_eq!(
            normalize_path("src\\domain\\models\\user.rs"),
            "src/domain/models/user.rs"
        );
        assert_eq!(
            normalize_path(".\\src\\domain\\user.rs"),
            "src/domain/user.rs"
        );
        assert_eq!(normalize_path("./src/domain/user.rs"), "src/domain/user.rs");
    }

    #[test]
    fn test_layer_matcher_assignment_and_resolution() {
        let layers = vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("application", vec!["src/application/**".to_string()]),
            LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
            LayerDefinition::new(
                "presentation",
                vec!["src/presentation/**".to_string(), "src/ui/**".to_string()],
            ),
        ];

        let matcher = LayerMatcher::new(&layers).expect("valid layer matcher");

        assert_eq!(
            matcher.resolve_layer("src/domain/models/user.rs"),
            Some("domain")
        );
        assert_eq!(
            matcher.resolve_layer("src/application/services/user_service.rs"),
            Some("application")
        );
        assert_eq!(
            matcher.resolve_layer("src/infrastructure/db/connection.rs"),
            Some("infrastructure")
        );
        assert_eq!(
            matcher.resolve_layer("src/presentation/controllers/user_controller.rs"),
            Some("presentation")
        );
        assert_eq!(
            matcher.resolve_layer("src/ui/components/Button.tsx"),
            Some("presentation")
        );
        assert_eq!(matcher.resolve_layer("build.rs"), None);

        let mut graph = CodeGraph::new();
        graph.add_or_get_node(GraphNode::file_node("src/domain/user.rs"));
        graph.add_or_get_node(GraphNode::file_node("src/infrastructure/db.rs"));

        matcher.assign_layers(&mut graph);

        assert_eq!(
            graph
                .get_node("src/domain/user.rs")
                .unwrap()
                .layer
                .as_deref(),
            Some("domain")
        );
        assert_eq!(
            graph
                .get_node("src/infrastructure/db.rs")
                .unwrap()
                .layer
                .as_deref(),
            Some("infrastructure")
        );
    }

    #[test]
    fn test_boundary_evaluator_basic_violation() {
        let layers = vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infrastructure", vec!["src/infrastructure/**".to_string()]),
        ];

        let rules = vec![
            RuleDefinition::deny("domain", vec!["infrastructure".to_string()])
                .with_name("Domain Isolation")
                .with_severity(RuleSeverity::Error)
                .with_message("Domain must not import Infrastructure"),
        ];

        let config = ArchonConfig {
            layers,
            rules,
            ..Default::default()
        };

        let matcher = LayerMatcher::new(&config.layers).unwrap();
        let evaluator = BoundaryEvaluator::new(&config).unwrap();

        let mut graph = CodeGraph::new();
        graph.add_or_get_node(GraphNode::file_node("src/domain/order.rs"));
        graph.add_or_get_node(GraphNode::file_node("src/infrastructure/db.rs"));

        let span = Span::new(Position::new(10, 1, 100), Position::new(10, 30, 129));
        let edge = GraphEdge::new(DependencyKind::RuntimeImport).with_call_site(span);
        graph
            .add_edge("src/domain/order.rs", "src/infrastructure/db.rs", edge)
            .unwrap();

        let violations = evaluator.check_boundaries(&graph, &matcher);
        assert_eq!(violations.len(), 1);
        let v = &violations[0];
        assert_eq!(v.from_layer, "domain");
        assert_eq!(v.to_layer, "infrastructure");
        assert_eq!(v.from_file, "src/domain/order.rs");
        assert_eq!(v.line, Some(10));
        assert_eq!(v.column, Some(1));
        assert_eq!(v.severity, RuleSeverity::Error);
        assert_eq!(v.rule_name.as_deref(), Some("Domain Isolation"));
        assert_eq!(v.message, "Domain must not import Infrastructure");
    }
}
