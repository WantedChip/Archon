//! Entity models representing AST syntactic and semantic declarations.
//!
//! Defines the core vocabulary of code entities (`EntityKind`), access levels (`Visibility`),
//! and intermediate representation nodes (`EntityNode`) extracted by polyglot language parsers.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::span::Span;

/// Syntactic and semantic classification of a code entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntityKind {
    /// File, package, or namespace boundary (e.g. Rust module, TS module, Python file).
    Module,
    /// Object-oriented class declaration.
    Class,
    /// Struct or record type declaration (e.g. Rust struct, Go struct).
    Struct,
    /// Standalone function or routine declaration.
    Function,
    /// Method or member function associated with a class, struct, or interface.
    Method,
    /// Interface, protocol, or trait declaration.
    Interface,
    /// Enumerated type declaration.
    Enum,
    /// Top-level or exported variable, constant, or field.
    Variable,
}

/// Access modifier and visibility boundary for an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Visibility {
    /// Accessible across crate, package, or module boundaries (e.g. `pub`, `export`).
    Public,
    /// Accessible only within the enclosing lexical scope or file.
    Private,
    /// Accessible within the containing package, module hierarchy, or internal facade.
    Internal,
}

impl Visibility {
    /// Returns true if the entity has public visibility.
    #[inline]
    pub const fn is_public(&self) -> bool {
        matches!(self, Self::Public)
    }

    /// Returns true if the entity has private visibility.
    #[inline]
    pub const fn is_private(&self) -> bool {
        matches!(self, Self::Private)
    }

    /// Returns true if the entity has internal package/module visibility.
    #[inline]
    pub const fn is_internal(&self) -> bool {
        matches!(self, Self::Internal)
    }
}

/// Normalized AST intermediate representation (IR) node representing an extracted code entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityNode {
    /// Fully-qualified or scoped unique identifier (e.g. "crate::models::User").
    pub id: String,
    /// Simple unqualified identifier name (e.g. "User").
    pub name: String,
    /// The structural kind of this entity.
    pub kind: EntityKind,
    /// Source code location span where this entity is defined.
    pub span: Span,
    /// Documentation comments associated with this entity.
    pub doc_comments: Vec<String>,
    /// Access control visibility tier.
    pub visibility: Visibility,
    /// Extensible key-value metadata (e.g. decorators, pragmas, compiler attributes).
    pub metadata: BTreeMap<String, String>,
}

impl EntityNode {
    /// Constructs a new `EntityNode` with empty doc comments and metadata.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: EntityKind,
        span: Span,
        visibility: Visibility,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            span,
            doc_comments: Vec::new(),
            visibility,
            metadata: BTreeMap::new(),
        }
    }

    /// Appends a single doc comment line or block.
    pub fn with_doc_comment(mut self, comment: impl Into<String>) -> Self {
        self.doc_comments.push(comment.into());
        self
    }

    /// Appends multiple doc comments.
    pub fn with_doc_comments(
        mut self,
        comments: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.doc_comments
            .extend(comments.into_iter().map(Into::into));
        self
    }

    /// Adds a key-value pair to the entity's metadata map.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::span::Position;

    #[test]
    fn test_visibility_predicates() {
        assert!(Visibility::Public.is_public());
        assert!(!Visibility::Public.is_private());
        assert!(!Visibility::Public.is_internal());

        assert!(Visibility::Private.is_private());
        assert!(!Visibility::Private.is_public());

        assert!(Visibility::Internal.is_internal());
        assert!(!Visibility::Internal.is_public());
    }

    #[test]
    fn test_entity_node_builder() {
        let span = Span::new(Position::new(10, 1, 100), Position::new(20, 1, 300));
        let node = EntityNode::new(
            "app::services::AuthService",
            "AuthService",
            EntityKind::Class,
            span,
            Visibility::Public,
        )
        .with_doc_comment("Authentication service handling user sessions.")
        .with_metadata("framework", "actix")
        .with_metadata("deprecated", "false");

        assert_eq!(node.id, "app::services::AuthService");
        assert_eq!(node.name, "AuthService");
        assert_eq!(node.kind, EntityKind::Class);
        assert_eq!(node.span, span);
        assert_eq!(node.visibility, Visibility::Public);
        assert_eq!(
            node.doc_comments,
            vec!["Authentication service handling user sessions."]
        );
        assert_eq!(
            node.metadata.get("framework").map(String::as_str),
            Some("actix")
        );
        assert_eq!(
            node.metadata.get("deprecated").map(String::as_str),
            Some("false")
        );
    }

    #[test]
    fn test_entity_kind_variants() {
        let kinds = [
            EntityKind::Module,
            EntityKind::Class,
            EntityKind::Struct,
            EntityKind::Function,
            EntityKind::Method,
            EntityKind::Interface,
            EntityKind::Enum,
            EntityKind::Variable,
        ];
        assert_eq!(kinds.len(), 8);
    }

    #[test]
    fn test_entity_node_serde_roundtrip() {
        let span = Span::new(Position::new(1, 1, 0), Position::new(5, 1, 80));
        let node = EntityNode::new(
            "core::types::Span",
            "Span",
            EntityKind::Struct,
            span,
            Visibility::Public,
        )
        .with_doc_comments(vec!["Line 1 doc", "Line 2 doc"])
        .with_metadata("author", "WantedChip");

        let json = serde_json::to_string(&node).expect("entity serialization succeeds");
        let deserialized: EntityNode =
            serde_json::from_str(&json).expect("entity deserialization succeeds");

        assert_eq!(node, deserialized);
    }
}
