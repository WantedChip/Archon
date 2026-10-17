//! High-level builder and ingestion utilities for constructing `CodeGraph` instances.
//!
//! Provides convenient interfaces for incremental file-based ingestion, entity linking,
//! and dependency relationship population.

use crate::error::Result;
use crate::graph::edge::GraphEdge;
use crate::graph::node::{GraphNode, GraphNodeKind};
use crate::graph::CodeGraph;
use crate::types::entity::EntityNode;
use crate::types::relation::DependencyKind;
use crate::types::span::Span;
use petgraph::graph::NodeIndex;
use petgraph::stable_graph::EdgeIndex;

/// Ingestion and construction builder for `CodeGraph`.
#[derive(Debug, Clone, Default)]
pub struct CodeGraphBuilder {
    graph: CodeGraph,
}

impl CodeGraphBuilder {
    /// Creates a new, empty `CodeGraphBuilder`.
    pub fn new() -> Self {
        Self {
            graph: CodeGraph::new(),
        }
    }

    /// Creates a new `CodeGraphBuilder` with pre-allocated node and edge capacities.
    pub fn with_capacity(nodes: usize, edges: usize) -> Self {
        Self {
            graph: CodeGraph::with_capacity(nodes, edges),
        }
    }

    /// Initializes a builder wrapping an existing `CodeGraph`.
    pub fn with_graph(graph: CodeGraph) -> Self {
        Self { graph }
    }

    /// Adds or updates a node in the graph, returning its `NodeIndex`.
    pub fn add_node(&mut self, node: GraphNode) -> NodeIndex {
        self.graph.add_or_get_node(node)
    }

    /// Adds a file-level vertex for the specified path and optional layer.
    pub fn add_file(&mut self, file_path: impl Into<String>, layer: Option<&str>) -> NodeIndex {
        let path = file_path.into();
        let mut node = GraphNode::file_node(&path);
        if let Some(l) = layer {
            node = node.with_layer(l);
        }
        self.graph.add_or_get_node(node)
    }

    /// Adds an AST `EntityNode` as a `GraphNode` with optional file path and layer.
    pub fn add_entity(
        &mut self,
        entity: &EntityNode,
        file_path: Option<&str>,
        layer: Option<&str>,
    ) -> NodeIndex {
        let mut node = GraphNode::from(entity);
        if let Some(fp) = file_path {
            node = node.with_file_path(fp);
        }
        if let Some(l) = layer {
            node = node.with_layer(l);
        }
        self.graph.add_or_get_node(node)
    }

    /// Ingests a collection of AST `EntityNode` declarations.
    pub fn add_entities<'a>(
        &mut self,
        entities: impl IntoIterator<Item = &'a EntityNode>,
        file_path: Option<&str>,
        layer: Option<&str>,
    ) {
        for entity in entities {
            self.add_entity(entity, file_path, layer);
        }
    }

    /// Connects two existing vertices with a directed `GraphEdge`.
    pub fn add_dependency(
        &mut self,
        source_id: &str,
        target_id: &str,
        edge: GraphEdge,
    ) -> Result<EdgeIndex> {
        self.graph.add_edge(source_id, target_id, edge)
    }

    /// Creates and connects a directed edge with the specified kind and optional call site span.
    pub fn add_dependency_relation(
        &mut self,
        source_id: &str,
        target_id: &str,
        kind: DependencyKind,
        span: Option<Span>,
    ) -> Result<EdgeIndex> {
        let mut edge = GraphEdge::new(kind);
        if let Some(s) = span {
            edge = edge.with_call_site(s);
        }
        self.graph.add_edge(source_id, target_id, edge)
    }

    /// Ingests a file compilation unit, its extracted AST entities, and its outbound dependencies.
    ///
    /// If an outbound dependency targets a symbol or module that has not yet been registered,
    /// a placeholder node is inserted so that the edge can be safely anchored.
    pub fn ingest_file(
        &mut self,
        file_path: &str,
        entities: &[EntityNode],
        dependencies: &[(String, DependencyKind, Option<Span>)],
        layer: Option<&str>,
    ) -> Result<()> {
        self.add_file(file_path, layer);

        for entity in entities {
            self.add_entity(entity, Some(file_path), layer);
        }

        for (target_id, kind, span) in dependencies {
            let mut edge = GraphEdge::new(*kind);
            if let Some(s) = *span {
                edge = edge.with_call_site(s);
            }

            if !self.graph.contains_node(target_id) {
                let placeholder =
                    GraphNode::new(target_id, GraphNodeKind::Symbol, target_id.as_str());
                self.graph.add_or_get_node(placeholder);
            }

            self.graph.add_edge(file_path, target_id, edge)?;
        }

        Ok(())
    }

    /// Ingests a file compilation unit with fully constructed `GraphEdge` dependencies.
    pub fn ingest_file_edges(
        &mut self,
        file_path: &str,
        entities: &[EntityNode],
        dependencies: &[(String, GraphEdge)],
        layer: Option<&str>,
    ) -> Result<()> {
        self.add_file(file_path, layer);

        for entity in entities {
            self.add_entity(entity, Some(file_path), layer);
        }

        for (target_id, edge) in dependencies {
            if !self.graph.contains_node(target_id) {
                let placeholder =
                    GraphNode::new(target_id, GraphNodeKind::Symbol, target_id.as_str());
                self.graph.add_or_get_node(placeholder);
            }

            self.graph.add_edge(file_path, target_id, edge.clone())?;
        }

        Ok(())
    }

    /// Ingests a deserialized `CachedFileEntry` directly into the `CodeGraph`.
    pub fn ingest_cached_entry(
        &mut self,
        entry: &crate::cache::CachedFileEntry,
        layer: Option<&str>,
    ) -> Result<()> {
        let deps: Vec<(String, DependencyKind, Option<Span>)> = entry
            .dependencies
            .iter()
            .map(|(edge, target)| (target.clone(), edge.kind, edge.location))
            .collect();
        self.ingest_file(&entry.path, &entry.entities, &deps, layer)
    }

    /// Consumes the builder and returns the constructed `CodeGraph`.
    pub fn build(self) -> CodeGraph {
        self.graph
    }

    /// Returns a shared reference to the underlying `CodeGraph`.
    pub fn graph(&self) -> &CodeGraph {
        &self.graph
    }

    /// Returns a mutable reference to the underlying `CodeGraph`.
    pub fn graph_mut(&mut self) -> &mut CodeGraph {
        &mut self.graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::entity::{EntityKind, Visibility};
    use crate::types::span::Position;

    #[test]
    fn test_builder_file_and_entity_ingestion() {
        let mut builder = CodeGraphBuilder::new();
        let span = Span::new(Position::new(1, 1, 0), Position::new(5, 1, 100));
        let entity = EntityNode::new(
            "app::run",
            "run",
            EntityKind::Function,
            span,
            Visibility::Public,
        );

        builder.add_file("src/main.rs", Some("cli"));
        builder.add_entity(&entity, Some("src/main.rs"), Some("cli"));

        let graph = builder.build();
        assert_eq!(graph.node_count(), 2);
        assert!(graph.contains_node("src/main.rs"));
        assert!(graph.contains_node("app::run"));
    }

    #[test]
    fn test_builder_ingest_file_with_dependencies() {
        let mut builder = CodeGraphBuilder::new();
        let span = Span::new(Position::new(10, 1, 100), Position::new(20, 1, 250));
        let entity = EntityNode::new(
            "core::engine::Engine",
            "Engine",
            EntityKind::Struct,
            span,
            Visibility::Public,
        );

        let deps = vec![
            (
                "core::types::Config".to_string(),
                DependencyKind::RuntimeImport,
                None,
            ),
            (
                "core::utils::logger".to_string(),
                DependencyKind::Call,
                Some(span),
            ),
        ];

        let result = builder.ingest_file("src/engine.rs", &[entity], &deps, Some("core"));
        assert!(result.is_ok());

        let graph = builder.build();
        assert!(graph.contains_node("src/engine.rs"));
        assert!(graph.contains_node("core::engine::Engine"));
        assert!(graph.contains_node("core::types::Config"));
        assert!(graph.contains_node("core::utils::logger"));
        assert_eq!(graph.edge_count(), 2);
    }
}
