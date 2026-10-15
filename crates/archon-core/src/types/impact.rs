//! Blast-radius impact analysis data structures and report models.
//!
//! Models the downstream blast-radius of mutating a symbol, file, or architectural component,
//! categorizing affected consumers into direct, transitive, endpoint, and test groups with
//! quantitative statistics.

use serde::{Deserialize, Serialize};

use crate::graph::node::GraphNodeKind;
use crate::graph::GraphNode;

/// An individual graph entity affected downstream by mutating a target symbol or file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactedNode {
    /// Unique identifier of the graph vertex (e.g. `src/services/user_service.ts::UserService`).
    pub id: String,
    /// Unqualified or display name of the entity.
    pub name: String,
    /// Source file path where this entity is defined, if known.
    pub file_path: Option<String>,
    /// Structural entity classification (File, Module, Type, Function, Symbol).
    pub kind: GraphNodeKind,
    /// Architectural layer assigned to this node, if known.
    pub layer: Option<String>,
    /// Minimum directed distance (hop depth) from the target node (1 for direct consumers).
    pub depth: usize,
    /// True if this node is an immediate consumer of the target (depth == 1).
    pub is_direct: bool,
    /// Directed propagation path sequence of node IDs from the target to this node.
    /// E.g. `["domain/user.ts", "services/user_service.ts", "controllers/user_controller.ts"]`.
    pub call_path: Vec<String>,
}

/// Type alias for backward compatibility and semantic clarity.
pub type AffectedEntity = ImpactedNode;

impl ImpactedNode {
    /// Creates a new `ImpactedNode`.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: GraphNodeKind,
        depth: usize,
        call_path: Vec<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            file_path: None,
            kind,
            layer: None,
            depth,
            is_direct: depth == 1,
            call_path,
        }
    }

    /// Creates an `ImpactedNode` from an existing `GraphNode` with propagation depth and call path.
    pub fn from_graph_node(node: &GraphNode, depth: usize, call_path: Vec<String>) -> Self {
        let file_path = if node.file_path.is_some() {
            node.file_path.clone()
        } else if node.kind == GraphNodeKind::File {
            Some(node.id.clone())
        } else {
            None
        };

        Self {
            id: node.id.clone(),
            name: node.name.clone(),
            file_path,
            kind: node.kind,
            layer: node.layer.clone(),
            depth,
            is_direct: depth == 1,
            call_path,
        }
    }

    /// Attaches a file path to this impacted node.
    pub fn with_file_path(mut self, file_path: impl Into<String>) -> Self {
        self.file_path = Some(file_path.into());
        self
    }

    /// Attaches an architectural layer tag to this impacted node.
    pub fn with_layer(mut self, layer: impl Into<String>) -> Self {
        self.layer = Some(layer.into());
        self
    }
}

/// Quantitative blast-radius telemetry and propagation metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImpactStatistics {
    /// Total number of unique downstream affected nodes (excluding the target).
    pub total_affected_nodes: usize,
    /// Total number of unique downstream source files affected.
    pub total_affected_files: usize,
    /// Number of immediate direct consumers (depth == 1).
    pub direct_consumers_count: usize,
    /// Number of transitive consumers (depth > 1).
    pub transitive_consumers_count: usize,
    /// Number of affected public/external API endpoints, routes, or controllers.
    pub affected_endpoints_count: usize,
    /// Number of affected test suites and test files.
    pub affected_tests_count: usize,
    /// Percentage of the total repository / graph nodes impacted (0.0 to 100.0).
    pub percentage_of_repo_impacted: f64,
    /// Maximum directed propagation depth from the target node.
    pub max_depth_of_propagation: usize,
    /// Total node count in the analyzed repository graph.
    pub total_repo_nodes: usize,
    /// Total file count in the analyzed repository graph.
    pub total_repo_files: usize,
}

impl Default for ImpactStatistics {
    fn default() -> Self {
        Self {
            total_affected_nodes: 0,
            total_affected_files: 0,
            direct_consumers_count: 0,
            transitive_consumers_count: 0,
            affected_endpoints_count: 0,
            affected_tests_count: 0,
            percentage_of_repo_impacted: 0.0,
            max_depth_of_propagation: 0,
            total_repo_nodes: 0,
            total_repo_files: 0,
        }
    }
}

/// Comprehensive blast-radius impact report for a target symbol, file, or component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImpactReport {
    /// The target symbol identifier, file path, or query string analyzed.
    pub target: String,
    /// Resolved target node metadata, if available in the graph.
    pub target_node: Option<ImpactedNode>,
    /// Immediate direct downstream consumers (depth == 1).
    pub direct_consumers: Vec<ImpactedNode>,
    /// Downstream transitive consumers (depth > 1).
    pub transitive_consumers: Vec<ImpactedNode>,
    /// Downstream entities classified as API endpoints, routes, or presentation controllers.
    pub affected_endpoints: Vec<ImpactedNode>,
    /// Downstream entities classified as test suites, specs, or test files.
    pub affected_tests: Vec<ImpactedNode>,
    /// Deduplicated, sorted list of unique file paths containing affected entities.
    pub affected_files: Vec<String>,
    /// Quantitative summary statistics and blast-radius metrics.
    pub statistics: ImpactStatistics,
}

impl ImpactReport {
    /// Creates a new, empty `ImpactReport` for the given target.
    pub fn new(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            target_node: None,
            direct_consumers: Vec::new(),
            transitive_consumers: Vec::new(),
            affected_endpoints: Vec::new(),
            affected_tests: Vec::new(),
            affected_files: Vec::new(),
            statistics: ImpactStatistics::default(),
        }
    }

    /// Returns true if no downstream entities were impacted by mutating the target.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.statistics.total_affected_nodes == 0
    }

    /// Returns true if the specified file path is among the affected files.
    pub fn contains_file(&self, file_path: &str) -> bool {
        self.affected_files.iter().any(|f| f == file_path)
    }

    /// Returns true if the specified node ID is among any affected entities.
    pub fn contains_node(&self, id: &str) -> bool {
        self.direct_consumers.iter().any(|n| n.id == id)
            || self.transitive_consumers.iter().any(|n| n.id == id)
    }

    /// Finds the shortest propagation call path for a given node ID, if affected.
    pub fn call_path_for(&self, id: &str) -> Option<&[String]> {
        self.direct_consumers
            .iter()
            .chain(self.transitive_consumers.iter())
            .find(|n| n.id == id)
            .map(|n| n.call_path.as_slice())
    }

    /// Returns an iterator over all affected nodes (direct followed by transitive).
    pub fn all_affected_nodes(&self) -> impl Iterator<Item = &ImpactedNode> {
        self.direct_consumers
            .iter()
            .chain(self.transitive_consumers.iter())
    }

    /// Generates a concise human-readable textual summary of the blast-radius impact.
    pub fn summary(&self) -> String {
        format!(
            "Impact Report for '{}':\n\
             - Direct Consumers: {}\n\
             - Transitive Consumers: {}\n\
             - Affected Endpoints: {}\n\
             - Affected Tests: {}\n\
             - Total Affected Files: {}\n\
             - Blast Radius: {:.1}% of repository ({} of {} nodes, max depth {})",
            self.target,
            self.statistics.direct_consumers_count,
            self.statistics.transitive_consumers_count,
            self.statistics.affected_endpoints_count,
            self.statistics.affected_tests_count,
            self.statistics.total_affected_files,
            self.statistics.percentage_of_repo_impacted,
            self.statistics.total_affected_nodes,
            self.statistics.total_repo_nodes,
            self.statistics.max_depth_of_propagation,
        )
    }
}
