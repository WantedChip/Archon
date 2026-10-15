//! Directed dependency graph node representations and entity classification.
//!
//! Models vertices in the `CodeGraph` representing files, modules, types,
//! functions, and symbols, alongside source locations and architectural layer tags.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::types::entity::{EntityKind, EntityNode, Visibility};
use crate::types::span::Span;

/// Structural and semantic classification of a code graph vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GraphNodeKind {
    /// File-level compilation unit or script file.
    File,
    /// Lexical package, namespace, or module boundary.
    Module,
    /// Data type declaration (Class, Struct, Interface, Enum, Record, Union).
    Type,
    /// Callable routine (Function, Method, Routine, Closure).
    Function,
    /// Named variable, constant, field, or generic symbol.
    Symbol,
}

impl GraphNodeKind {
    /// Returns true if this vertex represents a file.
    #[inline]
    pub const fn is_file(&self) -> bool {
        matches!(self, Self::File)
    }

    /// Returns true if this vertex represents a module or namespace.
    #[inline]
    pub const fn is_module(&self) -> bool {
        matches!(self, Self::Module)
    }

    /// Returns true if this vertex represents a class, struct, trait, interface, or enum.
    #[inline]
    pub const fn is_type(&self) -> bool {
        matches!(self, Self::Type)
    }

    /// Returns true if this vertex represents a function or method.
    #[inline]
    pub const fn is_function(&self) -> bool {
        matches!(self, Self::Function)
    }

    /// Returns true if this vertex represents a symbol or variable.
    #[inline]
    pub const fn is_symbol(&self) -> bool {
        matches!(self, Self::Symbol)
    }
}

impl From<EntityKind> for GraphNodeKind {
    fn from(kind: EntityKind) -> Self {
        match kind {
            EntityKind::Module => Self::Module,
            EntityKind::Class | EntityKind::Struct | EntityKind::Interface | EntityKind::Enum => {
                Self::Type
            }
            EntityKind::Function | EntityKind::Method => Self::Function,
            EntityKind::Variable => Self::Symbol,
        }
    }
}

/// A node in the code graph representing an architectural entity or compilation unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    /// Unique identifier across the entire repository or compilation graph.
    pub id: String,
    /// The structural kind of this graph vertex.
    pub kind: GraphNodeKind,
    /// Unqualified or human-readable identifier name.
    pub name: String,
    /// Path of the source file containing this entity, if known.
    pub file_path: Option<String>,
    /// Precise source code span location where this entity is defined.
    pub span: Option<Span>,
    /// Architectural layer tag assigned to this node (e.g. "domain", "infrastructure", "api").
    pub layer: Option<String>,
    /// Access control visibility tier (Public, Internal, Private).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    /// Arbitrary key-value metadata attached to this vertex.
    pub metadata: BTreeMap<String, String>,
}

impl GraphNode {
    /// Creates a new `GraphNode` with default empty metadata and optional fields.
    pub fn new(id: impl Into<String>, kind: GraphNodeKind, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            file_path: None,
            span: None,
            layer: None,
            visibility: None,
            metadata: BTreeMap::new(),
        }
    }

    /// Attaches the source file path to this node.
    pub fn with_file_path(mut self, file_path: impl Into<String>) -> Self {
        self.file_path = Some(file_path.into());
        self
    }

    /// Attaches a source code span to this node.
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Attaches an architectural layer tag to this node.
    pub fn with_layer(mut self, layer: impl Into<String>) -> Self {
        self.layer = Some(layer.into());
        self
    }

    /// Attaches access control visibility to this node.
    pub fn with_visibility(mut self, visibility: Visibility) -> Self {
        self.visibility = Some(visibility);
        self
    }

    /// Adds a single key-value metadata entry.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Replaces or populates all metadata entries.
    pub fn with_all_metadata(mut self, metadata: BTreeMap<String, String>) -> Self {
        self.metadata = metadata;
        self
    }

    /// Creates a file-level `GraphNode` from a file path.
    pub fn file_node(file_path: impl Into<String>) -> Self {
        let path_str = file_path.into();
        Self {
            id: path_str.clone(),
            kind: GraphNodeKind::File,
            name: path_str.clone(),
            file_path: Some(path_str),
            span: None,
            layer: None,
            visibility: None,
            metadata: BTreeMap::new(),
        }
    }
}

impl From<&EntityNode> for GraphNode {
    fn from(entity: &EntityNode) -> Self {
        Self {
            id: entity.id.clone(),
            kind: GraphNodeKind::from(entity.kind),
            name: entity.name.clone(),
            file_path: None,
            span: Some(entity.span),
            layer: None,
            visibility: Some(entity.visibility),
            metadata: entity.metadata.clone(),
        }
    }
}

impl From<EntityNode> for GraphNode {
    fn from(entity: EntityNode) -> Self {
        Self {
            id: entity.id,
            kind: GraphNodeKind::from(entity.kind),
            name: entity.name,
            file_path: None,
            span: Some(entity.span),
            layer: None,
            visibility: Some(entity.visibility),
            metadata: entity.metadata,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::entity::Visibility;
    use crate::types::span::Position;

    #[test]
    fn test_graph_node_kind_conversions() {
        assert_eq!(
            GraphNodeKind::from(EntityKind::Module),
            GraphNodeKind::Module
        );
        assert_eq!(GraphNodeKind::from(EntityKind::Class), GraphNodeKind::Type);
        assert_eq!(GraphNodeKind::from(EntityKind::Struct), GraphNodeKind::Type);
        assert_eq!(
            GraphNodeKind::from(EntityKind::Interface),
            GraphNodeKind::Type
        );
        assert_eq!(GraphNodeKind::from(EntityKind::Enum), GraphNodeKind::Type);
        assert_eq!(
            GraphNodeKind::from(EntityKind::Function),
            GraphNodeKind::Function
        );
        assert_eq!(
            GraphNodeKind::from(EntityKind::Method),
            GraphNodeKind::Function
        );
        assert_eq!(
            GraphNodeKind::from(EntityKind::Variable),
            GraphNodeKind::Symbol
        );
    }

    #[test]
    fn test_graph_node_builder() {
        let span = Span::new(Position::new(1, 1, 0), Position::new(10, 1, 150));
        let node = GraphNode::new("app::User", GraphNodeKind::Type, "User")
            .with_file_path("src/models.rs")
            .with_span(span)
            .with_layer("domain")
            .with_metadata("orm", "diesel");

        assert_eq!(node.id, "app::User");
        assert_eq!(node.name, "User");
        assert_eq!(node.kind, GraphNodeKind::Type);
        assert_eq!(node.file_path, Some("src/models.rs".to_string()));
        assert_eq!(node.span, Some(span));
        assert_eq!(node.layer, Some("domain".to_string()));
        assert_eq!(node.metadata.get("orm").map(String::as_str), Some("diesel"));
    }

    #[test]
    fn test_graph_node_from_entity() {
        let span = Span::new(Position::new(5, 1, 50), Position::new(8, 1, 120));
        let entity = EntityNode::new(
            "svc::Auth",
            "Auth",
            EntityKind::Class,
            span,
            Visibility::Public,
        )
        .with_metadata("scope", "singleton");

        let node = GraphNode::from(&entity)
            .with_file_path("src/auth.ts")
            .with_layer("application");

        assert_eq!(node.id, "svc::Auth");
        assert_eq!(node.kind, GraphNodeKind::Type);
        assert_eq!(node.file_path, Some("src/auth.ts".to_string()));
        assert_eq!(node.layer, Some("application".to_string()));
        assert_eq!(
            node.metadata.get("scope").map(String::as_str),
            Some("singleton")
        );
    }
}
