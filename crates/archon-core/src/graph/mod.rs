//! Directed dependency graph data structures, algorithms, and traversal operations.
//!
//! Provides `CodeGraph`, a directed architectural dependency graph backed by `petgraph::stable_graph::StableDiGraph`,
//! supporting incremental file subgraph removal, dependency queries, path finding, and Serde serialization.

pub mod builder;
pub mod cycle;
pub mod edge;
pub mod export;
pub mod impact;
pub mod node;

pub use builder::CodeGraphBuilder;
pub use cycle::{CycleBreakPoint, CycleDetector, CycleStep, DetectedCycle};
pub use edge::{DependencyEdge, DependencyKind, EdgeKind, GraphEdge};
pub use export::{
    layer_color, AggregationMode, ExportConfig, ExportEdge, ExportFormat, ExportGraph, ExportNode,
    ExportOptions, GraphExporter, JsonEdge, JsonGraph, JsonNode,
};
pub use impact::{ImpactAnalyzer, ImpactConfig};
pub use node::{GraphNode, GraphNodeKind};
pub use petgraph::graph::NodeIndex;
pub use petgraph::stable_graph::EdgeIndex;

use petgraph::stable_graph::StableDiGraph;
use petgraph::visit::{EdgeRef, IntoEdgeReferences};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{HashMap, HashSet, VecDeque};

use crate::error::{ArchonError, Result};
use crate::types::ImpactReport;

/// Directed dependency graph tracking files, syntactic entities, and architectural relations.
///
/// Backed by a `StableDiGraph` to ensure node index stability across incremental file removals
/// and re-linkings. Fast vertex lookups are maintained via an in-memory `id_to_index` index.
#[derive(Debug, Clone)]
pub struct CodeGraph {
    /// Internal stable directed graph storing nodes and edge weights.
    graph: StableDiGraph<GraphNode, GraphEdge>,
    /// Index mapping unique node string IDs to stable `NodeIndex` values.
    id_to_index: HashMap<String, NodeIndex>,
}

impl Default for CodeGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeGraph {
    /// Creates a new, empty `CodeGraph`.
    pub fn new() -> Self {
        Self {
            graph: StableDiGraph::new(),
            id_to_index: HashMap::new(),
        }
    }

    /// Creates a new `CodeGraph` with pre-allocated node and edge capacities.
    pub fn with_capacity(nodes: usize, edges: usize) -> Self {
        Self {
            graph: StableDiGraph::with_capacity(nodes, edges),
            id_to_index: HashMap::with_capacity(nodes),
        }
    }

    /// Inserts a node into the graph if it does not exist, or updates its payload if it already exists.
    ///
    /// Returns the stable `NodeIndex` of the node.
    pub fn add_or_get_node(&mut self, node: GraphNode) -> NodeIndex {
        if let Some(&idx) = self.id_to_index.get(&node.id) {
            self.graph[idx] = node;
            idx
        } else {
            let id = node.id.clone();
            let idx = self.graph.add_node(node);
            self.id_to_index.insert(id, idx);
            idx
        }
    }

    /// Returns a shared reference to the node with the specified ID, if present.
    pub fn get_node(&self, id: &str) -> Option<&GraphNode> {
        self.id_to_index
            .get(id)
            .and_then(|&idx| self.graph.node_weight(idx))
    }

    /// Returns a mutable reference to the node with the specified ID, if present.
    pub fn get_node_mut(&mut self, id: &str) -> Option<&mut GraphNode> {
        if let Some(&idx) = self.id_to_index.get(id) {
            self.graph.node_weight_mut(idx)
        } else {
            None
        }
    }

    /// Returns a shared reference to the node at the specified `NodeIndex`, if valid.
    pub fn get_node_by_index(&self, idx: NodeIndex) -> Option<&GraphNode> {
        self.graph.node_weight(idx)
    }

    /// Returns the `NodeIndex` corresponding to the specified node ID, if present.
    pub fn get_node_index(&self, id: &str) -> Option<NodeIndex> {
        self.id_to_index.get(id).copied()
    }

    /// Returns true if a node with the specified ID exists in the graph.
    pub fn contains_node(&self, id: &str) -> bool {
        self.id_to_index.contains_key(id)
    }

    /// Adds a directed dependency edge from `source_id` to `target_id`.
    ///
    /// Returns an error if either node ID is not present in the graph.
    pub fn add_edge(
        &mut self,
        source_id: &str,
        target_id: &str,
        edge: GraphEdge,
    ) -> Result<EdgeIndex> {
        let source_idx = self.id_to_index.get(source_id).copied().ok_or_else(|| {
            ArchonError::GraphError(format!("Source node '{}' not found in graph", source_id))
        })?;

        let target_idx = self.id_to_index.get(target_id).copied().ok_or_else(|| {
            ArchonError::GraphError(format!("Target node '{}' not found in graph", target_id))
        })?;

        Ok(self.graph.add_edge(source_idx, target_idx, edge))
    }

    /// Removes a node and all of its incident edges by ID.
    ///
    /// Returns the removed `GraphNode` if it was present.
    pub fn remove_node(&mut self, id: &str) -> Option<GraphNode> {
        let idx = self.id_to_index.remove(id)?;
        self.graph.remove_node(idx)
    }

    /// Removes all nodes associated with `file_path` along with their connected edges.
    ///
    /// Matches nodes whose `file_path` equals `file_path`, or file nodes whose `id` or `name`
    /// matches `file_path`. Cleans up the ID lookup index and returns the removed nodes.
    ///
    /// Because `CodeGraph` uses `StableDiGraph`, all other node indices remain intact.
    pub fn remove_file_subgraph(&mut self, file_path: &str) -> Vec<GraphNode> {
        let to_remove: Vec<(String, NodeIndex)> = self
            .graph
            .node_indices()
            .filter_map(|idx| {
                let node = &self.graph[idx];
                let is_match = node.file_path.as_deref() == Some(file_path)
                    || (node.kind == GraphNodeKind::File
                        && (node.id == file_path || node.name == file_path));
                if is_match {
                    Some((node.id.clone(), idx))
                } else {
                    None
                }
            })
            .collect();

        let mut removed = Vec::with_capacity(to_remove.len());
        for (id, idx) in to_remove {
            self.id_to_index.remove(&id);
            if let Some(node) = self.graph.remove_node(idx) {
                removed.push(node);
            }
        }
        removed
    }

    /// Returns all outbound dependencies (target node and edge weight) originating from the specified node ID.
    pub fn outgoing_dependencies(&self, id: &str) -> Vec<(&GraphNode, &GraphEdge)> {
        let Some(&idx) = self.id_to_index.get(id) else {
            return Vec::new();
        };

        self.graph
            .edges_directed(idx, petgraph::Direction::Outgoing)
            .filter_map(|e| {
                let target_node = self.graph.node_weight(e.target())?;
                Some((target_node, e.weight()))
            })
            .collect()
    }

    /// Returns all inbound dependents (source node and edge weight) pointing into the specified node ID.
    pub fn incoming_dependents(&self, id: &str) -> Vec<(&GraphNode, &GraphEdge)> {
        let Some(&idx) = self.id_to_index.get(id) else {
            return Vec::new();
        };

        self.graph
            .edges_directed(idx, petgraph::Direction::Incoming)
            .filter_map(|e| {
                let source_node = self.graph.node_weight(e.source())?;
                Some((source_node, e.weight()))
            })
            .collect()
    }

    /// Finds a shortest directed path from `source_id` to `target_id` using breadth-first search.
    ///
    /// Returns `Some(Vec<&GraphNode>)` representing the sequence of nodes along the path
    /// (inclusive of source and target), or `None` if no path connects them.
    pub fn find_path(&self, source_id: &str, target_id: &str) -> Option<Vec<&GraphNode>> {
        let start_idx = self.get_node_index(source_id)?;
        let end_idx = self.get_node_index(target_id)?;

        if start_idx == end_idx {
            return Some(vec![self.get_node(source_id)?]);
        }

        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        let mut parent_map = HashMap::new();

        queue.push_back(start_idx);
        visited.insert(start_idx);

        let mut found = false;
        while let Some(current) = queue.pop_front() {
            if current == end_idx {
                found = true;
                break;
            }

            for neighbor in self
                .graph
                .neighbors_directed(current, petgraph::Direction::Outgoing)
            {
                if visited.insert(neighbor) {
                    parent_map.insert(neighbor, current);
                    if neighbor == end_idx {
                        found = true;
                        break;
                    }
                    queue.push_back(neighbor);
                }
            }

            if found {
                break;
            }
        }

        if !found {
            return None;
        }

        let mut path_indices = Vec::new();
        let mut curr = end_idx;
        path_indices.push(curr);
        while curr != start_idx {
            curr = *parent_map.get(&curr)?;
            path_indices.push(curr);
        }
        path_indices.reverse();

        Some(
            path_indices
                .into_iter()
                .filter_map(|idx| self.graph.node_weight(idx))
                .collect(),
        )
    }

    /// Filters all edges in the graph matching the specified `DependencyKind`.
    ///
    /// Returns tuples of `(source_node_index, target_node_index, &GraphEdge)`.
    pub fn filter_by_kind(&self, kind: DependencyKind) -> Vec<(NodeIndex, NodeIndex, &GraphEdge)> {
        self.graph
            .edge_references()
            .filter(|e| e.weight().kind == kind)
            .map(|e| (e.source(), e.target(), e.weight()))
            .collect()
    }

    /// Returns the total number of nodes in the graph.
    #[inline]
    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Returns the total number of edges in the graph.
    #[inline]
    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Returns true if the graph contains no nodes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.graph.node_count() == 0
    }

    /// Returns true if a directed edge exists from `source_id` to `target_id`.
    pub fn contains_edge(&self, source_id: &str, target_id: &str) -> bool {
        let Some(&s) = self.id_to_index.get(source_id) else {
            return false;
        };
        let Some(&t) = self.id_to_index.get(target_id) else {
            return false;
        };
        self.graph.contains_edge(s, t)
    }

    /// Finds a shared reference to the first edge between `source_id` and `target_id`, if one exists.
    pub fn find_edge(&self, source_id: &str, target_id: &str) -> Option<&GraphEdge> {
        let s = self.id_to_index.get(source_id).copied()?;
        let t = self.id_to_index.get(target_id).copied()?;
        self.graph
            .find_edge(s, t)
            .and_then(|e| self.graph.edge_weight(e))
    }

    /// Finds a mutable reference to the first edge between `source_id` and `target_id`, if one exists.
    pub fn find_edge_mut(&mut self, source_id: &str, target_id: &str) -> Option<&mut GraphEdge> {
        let s = self.id_to_index.get(source_id).copied()?;
        let t = self.id_to_index.get(target_id).copied()?;
        let e = self.graph.find_edge(s, t)?;
        self.graph.edge_weight_mut(e)
    }

    /// Returns all directed edges connecting `source_id` to `target_id`.
    pub fn find_all_edges<'a>(&'a self, source_id: &str, target_id: &str) -> Vec<&'a GraphEdge> {
        let Some(&s) = self.id_to_index.get(source_id) else {
            return Vec::new();
        };
        let Some(&t) = self.id_to_index.get(target_id) else {
            return Vec::new();
        };

        self.graph
            .edges_connecting(s, t)
            .map(|e| e.weight())
            .collect()
    }

    /// Traces a chain of re-export edges starting from `start_id`, returning the ordered sequence of nodes visited.
    ///
    /// Detects cycles to prevent infinite loops, terminating when a node has no outgoing re-export edges.
    pub fn resolve_reexport_chain<'a>(&'a self, start_id: &str) -> Vec<&'a GraphNode> {
        let mut chain = Vec::new();
        let mut visited = HashSet::new();
        let mut curr_id = start_id;

        while let Some(node) = self.get_node(curr_id) {
            if !visited.insert(curr_id) {
                // Circular re-export loop encountered; terminate
                break;
            }
            chain.push(node);

            // Find next hop via an outgoing re-export edge
            let mut next_hop = None;
            for (target_node, edge) in self.outgoing_dependencies(curr_id) {
                if edge.is_reexport() {
                    next_hop = Some(target_node.id.as_str());
                    break;
                }
            }

            match next_hop {
                Some(next) => curr_id = next,
                None => break,
            }
        }

        chain
    }

    /// Resolves the true originating definition node at the end of a barrel re-export chain (`A -> B -> C`).
    ///
    /// If `start_id` has no outbound re-exports, returns `self.get_node(start_id)`.
    pub fn resolve_originating_definition<'a>(&'a self, start_id: &str) -> Option<&'a GraphNode> {
        let chain = self.resolve_reexport_chain(start_id);
        chain.last().copied()
    }

    /// Returns an iterator over all nodes in the graph.
    pub fn nodes(&self) -> impl Iterator<Item = &GraphNode> {
        self.graph.node_weights()
    }

    /// Returns an iterator over all directed edges in the graph as `(source_node, target_node, edge_weight)`.
    pub fn edges(&self) -> impl Iterator<Item = (&GraphNode, &GraphNode, &GraphEdge)> {
        self.graph
            .edge_references()
            .map(|e| (&self.graph[e.source()], &self.graph[e.target()], e.weight()))
    }

    /// Returns a shared reference to the underlying `StableDiGraph`.
    pub fn raw_graph(&self) -> &StableDiGraph<GraphNode, GraphEdge> {
        &self.graph
    }

    /// Returns a mutable reference to the underlying `StableDiGraph`.
    pub fn raw_graph_mut(&mut self) -> &mut StableDiGraph<GraphNode, GraphEdge> {
        &mut self.graph
    }

    /// Returns a shared reference to the ID-to-index lookup map.
    pub fn id_to_index(&self) -> &HashMap<String, NodeIndex> {
        &self.id_to_index
    }

    /// Clears all nodes and edges from the graph.
    pub fn clear(&mut self) {
        self.graph.clear();
        self.id_to_index.clear();
    }

    /// Analyzes the downstream blast-radius impact of mutating the specified symbol or file.
    pub fn analyze_impact(&self, target: &str) -> Result<ImpactReport> {
        ImpactAnalyzer::new().analyze(self, target)
    }

    /// Analyzes the downstream blast-radius impact with custom configuration.
    pub fn analyze_impact_with_config(
        &self,
        target: &str,
        config: ImpactConfig,
    ) -> Result<ImpactReport> {
        ImpactAnalyzer::with_config(config).analyze(self, target)
    }

    /// Exports the graph to Mermaid diagram format using the provided options.
    pub fn export_mermaid(&self, options: &ExportOptions) -> Result<String> {
        GraphExporter::new(options.clone()).export_mermaid(self)
    }

    /// Exports the graph to Graphviz DOT syntax using the provided options.
    pub fn export_dot(&self, options: &ExportOptions) -> Result<String> {
        GraphExporter::new(options.clone()).export_dot(self)
    }

    /// Exports the graph to node-link JSON format using the provided options.
    pub fn export_json(&self, options: &ExportOptions) -> Result<String> {
        GraphExporter::new(options.clone()).export_json(self)
    }

    /// Exports the graph with custom options and target format.
    pub fn export_with_options(&self, options: &ExportOptions) -> Result<String> {
        GraphExporter::new(options.clone()).export(self)
    }

    /// Exports the graph to the specified format with default options.
    pub fn export(&self, format: ExportFormat) -> Result<String> {
        let options = ExportOptions::new(format);
        GraphExporter::new(options).export(self)
    }

    /// Convenience method to generate default Mermaid flowchart (`flowchart TD`).
    pub fn to_mermaid(&self) -> Result<String> {
        self.export_mermaid(&ExportOptions::mermaid())
    }

    /// Convenience method to generate default Graphviz DOT syntax.
    pub fn to_dot(&self) -> Result<String> {
        self.export_dot(&ExportOptions::dot())
    }

    /// Convenience method to generate default node-link JSON.
    pub fn to_json(&self) -> Result<String> {
        self.export_json(&ExportOptions::json())
    }
}

impl PartialEq for CodeGraph {
    fn eq(&self, other: &Self) -> bool {
        if self.node_count() != other.node_count() || self.edge_count() != other.edge_count() {
            return false;
        }

        let mut self_nodes: Vec<_> = self.graph.node_weights().collect();
        let mut other_nodes: Vec<_> = other.graph.node_weights().collect();
        self_nodes.sort_by(|a, b| a.id.cmp(&b.id));
        other_nodes.sort_by(|a, b| a.id.cmp(&b.id));

        if self_nodes != other_nodes {
            return false;
        }

        let mut self_edges: Vec<_> = self
            .graph
            .edge_references()
            .map(|e| {
                (
                    &self.graph[e.source()].id,
                    &self.graph[e.target()].id,
                    e.weight(),
                )
            })
            .collect();
        let mut other_edges: Vec<_> = other
            .graph
            .edge_references()
            .map(|e| {
                (
                    &other.graph[e.source()].id,
                    &other.graph[e.target()].id,
                    e.weight(),
                )
            })
            .collect();

        self_edges.sort_by(|a, b| {
            a.0.cmp(b.0)
                .then_with(|| a.1.cmp(b.1))
                .then_with(|| a.2.kind.cmp(&b.2.kind))
                .then_with(|| a.2.weight.cmp(&b.2.weight))
        });
        other_edges.sort_by(|a, b| {
            a.0.cmp(b.0)
                .then_with(|| a.1.cmp(b.1))
                .then_with(|| a.2.kind.cmp(&b.2.kind))
                .then_with(|| a.2.weight.cmp(&b.2.weight))
        });

        self_edges == other_edges
    }
}

impl Eq for CodeGraph {}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SerializedCodeGraph {
    nodes: Vec<GraphNode>,
    edges: Vec<SerializedCodeGraphEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SerializedCodeGraphEdge {
    source: String,
    target: String,
    edge: GraphEdge,
}

impl Serialize for CodeGraph {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut nodes: Vec<GraphNode> = self.graph.node_weights().cloned().collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));

        let mut edges = Vec::with_capacity(self.graph.edge_count());
        for edge_ref in self.graph.edge_references() {
            let source_node = &self.graph[edge_ref.source()];
            let target_node = &self.graph[edge_ref.target()];
            edges.push(SerializedCodeGraphEdge {
                source: source_node.id.clone(),
                target: target_node.id.clone(),
                edge: edge_ref.weight().clone(),
            });
        }
        edges.sort_by(|a, b| {
            a.source
                .cmp(&b.source)
                .then_with(|| a.target.cmp(&b.target))
                .then_with(|| a.edge.kind.cmp(&b.edge.kind))
                .then_with(|| a.edge.weight.cmp(&b.edge.weight))
        });

        let repr = SerializedCodeGraph { nodes, edges };
        repr.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for CodeGraph {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = SerializedCodeGraph::deserialize(deserializer)?;
        let mut graph = CodeGraph::new();
        for node in repr.nodes {
            graph.add_or_get_node(node);
        }
        for edge in repr.edges {
            graph
                .add_edge(&edge.source, &edge.target, edge.edge)
                .map_err(serde::de::Error::custom)?;
        }
        Ok(graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codegraph_crud_operations() {
        let mut graph = CodeGraph::new();
        let node_a = GraphNode::new("app::a", GraphNodeKind::Module, "a");
        let node_b = GraphNode::new("app::b", GraphNodeKind::Type, "b");

        let idx_a = graph.add_or_get_node(node_a.clone());
        let idx_b = graph.add_or_get_node(node_b.clone());

        assert_eq!(graph.node_count(), 2);
        assert_eq!(graph.get_node_index("app::a"), Some(idx_a));
        assert_eq!(graph.get_node_index("app::b"), Some(idx_b));
        assert_eq!(graph.get_node("app::a"), Some(&node_a));

        let edge = GraphEdge::new(DependencyKind::RuntimeImport).with_weight(3);
        let edge_idx = graph
            .add_edge("app::a", "app::b", edge.clone())
            .expect("edge added");
        assert_eq!(graph.edge_count(), 1);
        assert!(graph.contains_edge("app::a", "app::b"));
        assert_eq!(graph.find_edge("app::a", "app::b"), Some(&edge));
        let _ = edge_idx;

        let outgoing = graph.outgoing_dependencies("app::a");
        assert_eq!(outgoing.len(), 1);
        assert_eq!(outgoing[0].0.id, "app::b");
        assert_eq!(outgoing[0].1.weight, 3);

        let incoming = graph.incoming_dependents("app::b");
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].0.id, "app::a");
    }

    #[test]
    fn test_codegraph_path_finding() {
        let mut graph = CodeGraph::new();
        graph.add_or_get_node(GraphNode::new("A", GraphNodeKind::Module, "A"));
        graph.add_or_get_node(GraphNode::new("B", GraphNodeKind::Module, "B"));
        graph.add_or_get_node(GraphNode::new("C", GraphNodeKind::Module, "C"));
        graph.add_or_get_node(GraphNode::new("D", GraphNodeKind::Module, "D"));

        graph
            .add_edge("A", "B", GraphEdge::new(DependencyKind::Call))
            .unwrap();
        graph
            .add_edge("B", "C", GraphEdge::new(DependencyKind::Call))
            .unwrap();
        graph
            .add_edge("C", "D", GraphEdge::new(DependencyKind::Call))
            .unwrap();

        let path = graph.find_path("A", "D").expect("path exists");
        let path_ids: Vec<&str> = path.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(path_ids, vec!["A", "B", "C", "D"]);

        let self_path = graph.find_path("B", "B").expect("self path exists");
        assert_eq!(self_path.len(), 1);
        assert_eq!(self_path[0].id, "B");

        assert!(graph.find_path("D", "A").is_none());
    }

    #[test]
    fn test_codegraph_serde_roundtrip() {
        let mut graph = CodeGraph::new();
        graph.add_or_get_node(
            GraphNode::new("pkg::file_a", GraphNodeKind::File, "file_a.rs")
                .with_file_path("file_a.rs")
                .with_layer("domain"),
        );
        graph.add_or_get_node(
            GraphNode::new("pkg::file_b", GraphNodeKind::File, "file_b.rs")
                .with_file_path("file_b.rs")
                .with_layer("api"),
        );

        let edge = GraphEdge::new(DependencyKind::RuntimeImport)
            .with_weight(5)
            .with_metadata("async", "true");
        graph.add_edge("pkg::file_a", "pkg::file_b", edge).unwrap();

        let json = serde_json::to_string(&graph).expect("serialize succeeds");
        let deserialized: CodeGraph = serde_json::from_str(&json).expect("deserialize succeeds");

        assert_eq!(graph, deserialized);
        assert_eq!(deserialized.node_count(), 2);
        assert_eq!(deserialized.edge_count(), 1);
    }
}
