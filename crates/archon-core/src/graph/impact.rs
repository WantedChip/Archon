//! Downstream reachability queries and blast-radius impact analysis.
//!
//! Evaluates the architectural impact of mutating a symbol, file, or component across the codebase.
//! Traverses the directed dependency graph in reverse (`Direction::Incoming`) to identify all
//! immediate and transitive callers, classifying affected consumers into semantic categories
//! (direct consumers, transitive consumers, affected endpoints, and affected test suites) with
//! quantitative propagation metrics.

use std::collections::{HashSet, VecDeque};

use petgraph::graph::NodeIndex;
use petgraph::visit::EdgeRef;
use serde::{Deserialize, Serialize};

use crate::error::{ArchonError, Result};
use crate::graph::edge::DependencyKind;
use crate::graph::node::{GraphNode, GraphNodeKind};
use crate::graph::CodeGraph;
use crate::types::impact::{ImpactReport, ImpactStatistics, ImpactedNode};

/// Configuration options controlling blast-radius reachability analysis.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ImpactConfig {
    /// Maximum directed propagation depth cutoff (`None` for unlimited).
    pub max_depth: Option<usize>,
    /// If true, type-only dependencies (e.g. `import type`) will not propagate impact.
    pub ignore_type_only: bool,
    /// Additional custom glob or substring patterns for identifying test files/nodes.
    pub custom_test_patterns: Vec<String>,
    /// Additional custom glob or substring patterns for identifying endpoint files/nodes.
    pub custom_endpoint_patterns: Vec<String>,
}

impl ImpactConfig {
    /// Creates a new `ImpactConfig` with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the maximum directed traversal depth cutoff.
    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = Some(max_depth);
        self
    }

    /// Configures whether to ignore type-only imports during propagation.
    pub fn with_ignore_type_only(mut self, ignore: bool) -> Self {
        self.ignore_type_only = ignore;
        self
    }

    /// Appends a custom pattern for identifying test files or nodes.
    pub fn with_test_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.custom_test_patterns.push(pattern.into());
        self
    }

    /// Appends a custom pattern for identifying endpoint files or nodes.
    pub fn with_endpoint_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.custom_endpoint_patterns.push(pattern.into());
        self
    }
}

/// Analyzer engine executing reverse reachability queries over the dependency graph.
#[derive(Debug, Clone, Default)]
pub struct ImpactAnalyzer {
    config: ImpactConfig,
}

impl ImpactAnalyzer {
    /// Creates a new `ImpactAnalyzer` with default configuration.
    pub fn new() -> Self {
        Self {
            config: ImpactConfig::default(),
        }
    }

    /// Creates an `ImpactAnalyzer` with custom configuration.
    pub fn with_config(config: ImpactConfig) -> Self {
        Self { config }
    }

    /// Sets the maximum traversal depth cutoff.
    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.config.max_depth = Some(max_depth);
        self
    }

    /// Configures whether type-only dependencies should be ignored during propagation.
    pub fn with_ignore_type_only(mut self, ignore: bool) -> Self {
        self.config.ignore_type_only = ignore;
        self
    }

    /// Returns a reference to the active configuration.
    pub fn config(&self) -> &ImpactConfig {
        &self.config
    }

    /// Returns a mutable reference to the active configuration.
    pub fn config_mut(&mut self) -> &mut ImpactConfig {
        &mut self.config
    }

    /// Analyzes the downstream blast-radius of mutating the specified target symbol, file, or component.
    ///
    /// Resolves `target_query` to matching graph vertices (exact node ID, file path, symbol path, or name)
    /// and performs reverse breadth-first traversal over incoming dependency edges.
    pub fn analyze(&self, graph: &CodeGraph, target_query: &str) -> Result<ImpactReport> {
        let seed_indices = self.resolve_targets(graph, target_query);
        if seed_indices.is_empty() {
            return Err(ArchonError::GraphError(format!(
                "Target entity '{}' not found in dependency graph",
                target_query
            )));
        }

        self.analyze_seeds(graph, target_query, &seed_indices)
    }

    /// Analyzes the downstream blast-radius starting directly from a specific node index.
    pub fn analyze_node(&self, graph: &CodeGraph, node_idx: NodeIndex) -> Result<ImpactReport> {
        let node = graph.get_node_by_index(node_idx).ok_or_else(|| {
            ArchonError::GraphError(format!("Node index {:?} not found in graph", node_idx))
        })?;

        self.analyze_seeds(graph, &node.id, &[node_idx])
    }

    /// Analyzes the downstream blast-radius starting from multiple seed node indices.
    pub fn analyze_seeds(
        &self,
        graph: &CodeGraph,
        target_name: &str,
        seed_indices: &[NodeIndex],
    ) -> Result<ImpactReport> {
        let raw_graph = graph.raw_graph();
        let mut report = ImpactReport::new(target_name);

        // Select the primary target node representation
        if !seed_indices.is_empty() {
            let primary_node = seed_indices
                .iter()
                .find_map(|&idx| {
                    let n = &raw_graph[idx];
                    if n.kind == GraphNodeKind::File {
                        Some(n)
                    } else {
                        None
                    }
                })
                .unwrap_or(&raw_graph[seed_indices[0]]);

            report.target_node = Some(ImpactedNode::from_graph_node(
                primary_node,
                0,
                vec![primary_node.id.clone()],
            ));
        }

        // Initialize visited set with all seed vertices to prevent re-visiting targets
        let mut visited: HashSet<NodeIndex> = seed_indices.iter().copied().collect();
        let mut queue: VecDeque<(NodeIndex, usize, Vec<String>)> = VecDeque::new();

        for &seed_idx in seed_indices {
            let node = &raw_graph[seed_idx];
            queue.push_back((seed_idx, 0, vec![node.id.clone()]));
        }

        let mut direct_consumers = Vec::new();
        let mut transitive_consumers = Vec::new();
        let mut affected_endpoints = Vec::new();
        let mut affected_tests = Vec::new();

        while let Some((curr_idx, curr_depth, curr_path)) = queue.pop_front() {
            // If depth limit is reached, do not expand neighbors further
            if let Some(max_depth) = self.config.max_depth {
                if curr_depth >= max_depth {
                    continue;
                }
            }

            // Traverse all incoming edges (dependents/callers)
            for edge_ref in raw_graph.edges_directed(curr_idx, petgraph::Direction::Incoming) {
                // Filter out type-only dependencies if configured
                if self.config.ignore_type_only
                    && edge_ref.weight().kind == DependencyKind::TypeOnlyImport
                {
                    // Check if there is another non-type-only edge from the same source
                    let source_idx = edge_ref.source();
                    let has_runtime_edge = raw_graph
                        .edges_directed(curr_idx, petgraph::Direction::Incoming)
                        .any(|e| {
                            e.source() == source_idx
                                && e.weight().kind != DependencyKind::TypeOnlyImport
                        });

                    if !has_runtime_edge {
                        continue;
                    }
                }

                let source_idx = edge_ref.source();
                if visited.insert(source_idx) {
                    let next_depth = curr_depth + 1;
                    let source_node = &raw_graph[source_idx];

                    let mut next_path = curr_path.clone();
                    next_path.push(source_node.id.clone());

                    let impacted_node =
                        ImpactedNode::from_graph_node(source_node, next_depth, next_path.clone());

                    // Categorize: direct vs transitive
                    if next_depth == 1 {
                        direct_consumers.push(impacted_node.clone());
                    } else {
                        transitive_consumers.push(impacted_node.clone());
                    }

                    // Semantic categorization: test vs endpoint
                    if self.is_test_entity(source_node) {
                        affected_tests.push(impacted_node.clone());
                    } else if self.is_endpoint_entity(source_node) {
                        affected_endpoints.push(impacted_node.clone());
                    }

                    queue.push_back((source_idx, next_depth, next_path));
                }
            }
        }

        // Sort consumer lists deterministically: depth ascending, then id ascending
        let sort_impacted = |a: &ImpactedNode, b: &ImpactedNode| {
            a.depth.cmp(&b.depth).then_with(|| a.id.cmp(&b.id))
        };
        direct_consumers.sort_by(sort_impacted);
        transitive_consumers.sort_by(sort_impacted);
        affected_endpoints.sort_by(sort_impacted);
        affected_tests.sort_by(sort_impacted);

        // Deduplicate affected unique source files
        let mut affected_files_set = HashSet::new();
        for node in direct_consumers.iter().chain(transitive_consumers.iter()) {
            if let Some(ref fp) = node.file_path {
                if !fp.is_empty() {
                    affected_files_set.insert(fp.clone());
                }
            } else if node.kind == GraphNodeKind::File && !node.id.is_empty() {
                affected_files_set.insert(node.id.clone());
            }
        }
        let mut affected_files: Vec<String> = affected_files_set.into_iter().collect();
        affected_files.sort();

        // Calculate repository-wide file count
        let mut repo_files_set = HashSet::new();
        for node in graph.nodes() {
            if let Some(ref fp) = node.file_path {
                if !fp.is_empty() {
                    repo_files_set.insert(fp.clone());
                }
            } else if node.kind == GraphNodeKind::File && !node.id.is_empty() {
                repo_files_set.insert(node.id.clone());
            }
        }

        let total_repo_nodes = graph.node_count();
        let total_repo_files = repo_files_set.len();
        let total_affected_nodes = direct_consumers.len() + transitive_consumers.len();
        let total_affected_files = affected_files.len();
        let direct_consumers_count = direct_consumers.len();
        let transitive_consumers_count = transitive_consumers.len();
        let affected_endpoints_count = affected_endpoints.len();
        let affected_tests_count = affected_tests.len();

        let max_depth_of_propagation = direct_consumers
            .iter()
            .chain(transitive_consumers.iter())
            .map(|n| n.depth)
            .max()
            .unwrap_or(0);

        let percentage_of_repo_impacted = if total_repo_nodes == 0 {
            0.0
        } else {
            ((total_affected_nodes as f64) / (total_repo_nodes as f64)) * 100.0
        };

        report.direct_consumers = direct_consumers;
        report.transitive_consumers = transitive_consumers;
        report.affected_endpoints = affected_endpoints;
        report.affected_tests = affected_tests;
        report.affected_files = affected_files;
        report.statistics = ImpactStatistics {
            total_affected_nodes,
            total_affected_files,
            direct_consumers_count,
            transitive_consumers_count,
            affected_endpoints_count,
            affected_tests_count,
            percentage_of_repo_impacted,
            max_depth_of_propagation,
            total_repo_nodes,
            total_repo_files,
        };

        Ok(report)
    }

    /// Resolves target query string into candidate graph node indices.
    ///
    /// Resolution precedence:
    /// 1. Exact node ID match
    /// 2. Normalized path/ID match (converting backslashes, stripping `./`)
    /// 3. Symbol delimiter syntax (`path::symbol` or `path#symbol`)
    /// 4. File path match (returns all nodes declared within the file, or the file node)
    /// 5. Node display name match
    pub fn resolve_targets(&self, graph: &CodeGraph, target_query: &str) -> Vec<NodeIndex> {
        let trimmed = target_query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }

        // 1. Exact node ID match
        if let Some(idx) = graph.get_node_index(trimmed) {
            return vec![idx];
        }

        // 2. Normalized path/ID
        let norm_query = normalize_query_path(trimmed);
        if let Some(idx) = graph.get_node_index(&norm_query) {
            return vec![idx];
        }

        // 3. Symbol delimiter `::` or `#`
        if let Some((file_part, sym_part)) =
            trimmed.split_once("::").or_else(|| trimmed.split_once('#'))
        {
            let norm_file = normalize_query_path(file_part);
            let sym_name = sym_part.trim();

            let matched: Vec<NodeIndex> = graph
                .raw_graph()
                .node_indices()
                .filter(|&idx| {
                    let node = &graph.raw_graph()[idx];
                    let name_match = node.name == sym_name || node.id.ends_with(sym_name);
                    let file_match = node
                        .file_path
                        .as_deref()
                        .map(|fp| normalize_query_path(fp) == norm_file)
                        .unwrap_or(false)
                        || normalize_query_path(&node.id).contains(&norm_file);
                    name_match && file_match
                })
                .collect();

            if !matched.is_empty() {
                return matched;
            }
        }

        // 4. File path matching
        let file_matches: Vec<NodeIndex> = graph
            .raw_graph()
            .node_indices()
            .filter(|&idx| {
                let node = &graph.raw_graph()[idx];
                let is_file_node = node.kind == GraphNodeKind::File
                    && (normalize_query_path(&node.id) == norm_query
                        || normalize_query_path(&node.name) == norm_query);
                let is_file_child = node
                    .file_path
                    .as_deref()
                    .map(|fp| normalize_query_path(fp) == norm_query)
                    .unwrap_or(false);

                is_file_node || is_file_child
            })
            .collect();

        if !file_matches.is_empty() {
            return file_matches;
        }

        // 5. Unqualified node name match
        let name_matches: Vec<NodeIndex> = graph
            .raw_graph()
            .node_indices()
            .filter(|&idx| graph.raw_graph()[idx].name == trimmed)
            .collect();

        name_matches
    }

    /// Evaluates whether a graph node represents a test file or test suite.
    pub fn is_test_entity(&self, node: &GraphNode) -> bool {
        // Check architectural layer tag
        if let Some(ref layer) = node.layer {
            let layer_lower = layer.to_lowercase();
            if layer_lower == "test" || layer_lower == "tests" || layer_lower == "testing" {
                return true;
            }
        }

        // Check metadata flags
        if let Some(val) = node
            .metadata
            .get("is_test")
            .or_else(|| node.metadata.get("test"))
        {
            if val == "true" {
                return true;
            }
        }

        // Check file path, id, and name patterns
        let check_str = |s: &str| {
            let lower = s.to_lowercase().replace('\\', "/");
            lower.contains(".test.")
                || lower.contains("_test.")
                || lower.contains(".spec.")
                || lower.contains("_spec.")
                || lower.contains("/tests/")
                || lower.contains("/test/")
                || lower.contains("/testing/")
                || lower.starts_with("tests/")
                || lower.starts_with("test/")
                || lower.starts_with("test_")
                || lower.ends_with("_test.rs")
                || lower.ends_with("_test.go")
                || lower.ends_with("_test.py")
                || lower.ends_with(".test.ts")
                || lower.ends_with(".test.js")
                || lower.ends_with(".spec.ts")
                || lower.ends_with(".spec.js")
        };

        if let Some(ref fp) = node.file_path {
            if check_str(fp) {
                return true;
            }
        }

        if check_str(&node.id) || check_str(&node.name) {
            return true;
        }

        // Check custom configured test patterns
        for pattern in &self.config.custom_test_patterns {
            let p_lower = pattern.to_lowercase();
            if let Some(ref fp) = node.file_path {
                if fp.to_lowercase().contains(&p_lower) {
                    return true;
                }
            }
            if node.id.to_lowercase().contains(&p_lower) {
                return true;
            }
        }

        false
    }

    /// Evaluates whether a graph node represents an API endpoint, controller, or route handler.
    pub fn is_endpoint_entity(&self, node: &GraphNode) -> bool {
        // Test files are never classified as production endpoints
        if self.is_test_entity(node) {
            return false;
        }

        // Check architectural layer tag
        if let Some(ref layer) = node.layer {
            let layer_lower = layer.to_lowercase();
            match layer_lower.as_str() {
                "api" | "presentation" | "ui" | "web" | "routes" | "controllers" | "endpoints"
                | "handlers" | "delivery" | "http" | "rest" | "graphql" => return true,
                _ => {
                    if layer_lower.contains("api")
                        || layer_lower.contains("route")
                        || layer_lower.contains("controller")
                        || layer_lower.contains("endpoint")
                    {
                        return true;
                    }
                }
            }
        }

        // Check metadata flags
        if let Some(val) = node
            .metadata
            .get("is_endpoint")
            .or_else(|| node.metadata.get("endpoint"))
        {
            if val == "true" {
                return true;
            }
        }
        if node.metadata.contains_key("route") || node.metadata.contains_key("http_method") {
            return true;
        }

        // Check file path, id, and name patterns
        let check_str = |s: &str| {
            let lower = s.to_lowercase().replace('\\', "/");
            lower.contains("/routes/")
                || lower.contains("/controllers/")
                || lower.contains("/handlers/")
                || lower.contains("/endpoints/")
                || lower.contains("/api/")
                || lower.contains("/pages/")
                || lower.contains("/views/")
                || lower.starts_with("routes/")
                || lower.starts_with("controllers/")
                || lower.starts_with("handlers/")
                || lower.starts_with("api/")
                || lower.ends_with("controller.ts")
                || lower.ends_with("controller.rs")
                || lower.ends_with("controller.go")
                || lower.ends_with("controller.py")
                || lower.ends_with("handler.ts")
                || lower.ends_with("handler.go")
                || lower.ends_with("handler.rs")
                || lower.ends_with("routes.ts")
                || lower.ends_with("router.ts")
        };

        if let Some(ref fp) = node.file_path {
            if check_str(fp) {
                return true;
            }
        }

        if check_str(&node.id) {
            return true;
        }

        // Check identifier naming conventions
        let name = &node.name;
        if name.ends_with("Controller")
            || name.ends_with("Handler")
            || name.ends_with("Endpoint")
            || name.ends_with("Route")
            || name.ends_with("Routes")
            || name.ends_with("Router")
            || name.ends_with("Resource")
            || name.ends_with("View")
            || name.ends_with("Page")
            || name.ends_with("Resolver")
        {
            return true;
        }

        // Check custom configured endpoint patterns
        for pattern in &self.config.custom_endpoint_patterns {
            let p_lower = pattern.to_lowercase();
            if let Some(ref fp) = node.file_path {
                if fp.to_lowercase().contains(&p_lower) {
                    return true;
                }
            }
            if node.id.to_lowercase().contains(&p_lower) {
                return true;
            }
        }

        false
    }
}

/// Normalizes path strings across OS separators and leading directory prefixes.
fn normalize_query_path(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    let trimmed = replaced.strip_prefix("./").unwrap_or(&replaced);
    trimmed.trim().to_string()
}
