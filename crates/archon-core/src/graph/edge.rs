//! Directed dependency graph edge representations, weights, and classifications.
//!
//! Models weighted relations between vertices carrying dependency semantics (`DependencyKind`),
//! invocation weights, call site source spans, and arbitrary metadata.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use crate::types::relation::{DependencyEdge, DependencyKind};
use crate::types::span::Span;

/// Classification of a dependency relationship between entities.
///
/// Retained for backward compatibility with graph algorithms and legacy edge representations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeKind {
    /// Static module or package import.
    Import,
    /// Function or method invocation.
    Call,
    /// Type inheritance or interface implementation.
    Inherits,
    /// Type reference or usage in signature/annotations.
    TypeReference,
    /// Public symbol re-export or facade exposure.
    Export,
}

impl From<EdgeKind> for DependencyKind {
    fn from(kind: EdgeKind) -> Self {
        match kind {
            EdgeKind::Import => DependencyKind::RuntimeImport,
            EdgeKind::Call => DependencyKind::Call,
            EdgeKind::Inherits => DependencyKind::Extends,
            EdgeKind::TypeReference => DependencyKind::TypeOnlyImport,
            EdgeKind::Export => DependencyKind::RuntimeImport,
        }
    }
}

impl From<DependencyKind> for EdgeKind {
    fn from(kind: DependencyKind) -> Self {
        match kind {
            DependencyKind::RuntimeImport | DependencyKind::DynamicImport => EdgeKind::Import,
            DependencyKind::TypeOnlyImport => EdgeKind::TypeReference,
            DependencyKind::Call => EdgeKind::Call,
            DependencyKind::Extends | DependencyKind::Implements => EdgeKind::Inherits,
            DependencyKind::Instantiates => EdgeKind::Call,
        }
    }
}

/// A weighted directed dependency edge connecting two vertices in the `CodeGraph`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    /// The semantic nature of this dependency.
    pub kind: DependencyKind,
    /// Number of references, invocations, or usage occurrences.
    pub weight: usize,
    /// Exact source code spans of the call sites or reference locations.
    pub call_sites: Vec<Span>,
    /// Extensible key-value metadata attached to this edge.
    pub metadata: BTreeMap<String, String>,
}

impl GraphEdge {
    /// Creates a new `GraphEdge` with an initial weight of 1 and empty call sites and metadata.
    pub fn new(kind: DependencyKind) -> Self {
        Self {
            kind,
            weight: 1,
            call_sites: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }

    /// Sets the weight of this edge.
    pub fn with_weight(mut self, weight: usize) -> Self {
        self.weight = weight;
        self
    }

    /// Appends a call site span to this edge.
    pub fn with_call_site(mut self, span: Span) -> Self {
        self.call_sites.push(span);
        self
    }

    /// Appends multiple call site spans to this edge.
    pub fn with_call_sites(mut self, spans: impl IntoIterator<Item = Span>) -> Self {
        self.call_sites.extend(spans);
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

    /// Increments the weight by 1 (saturating at `usize::MAX`).
    pub fn increment_weight(&mut self) {
        self.weight = self.weight.saturating_add(1);
    }

    /// Records a new call site span and increments the weight.
    pub fn add_call_site(&mut self, span: Span) {
        self.call_sites.push(span);
        self.increment_weight();
    }

    /// Marks this edge as an explicit re-export statement.
    pub fn with_reexport(mut self, is_reexport: bool) -> Self {
        if is_reexport {
            self.metadata
                .insert("is_reexport".to_string(), "true".to_string());
        } else {
            self.metadata.remove("is_reexport");
        }
        self
    }

    /// Returns true if this edge represents an explicit re-export statement.
    pub fn is_reexport(&self) -> bool {
        self.metadata.get("is_reexport").map(String::as_str) == Some("true")
            || self.metadata.get("reexport").map(String::as_str) == Some("true")
    }
}

impl From<DependencyEdge> for GraphEdge {
    fn from(edge: DependencyEdge) -> Self {
        Self {
            kind: edge.kind,
            weight: edge.count,
            call_sites: edge.location.into_iter().collect(),
            metadata: BTreeMap::new(),
        }
    }
}

impl From<&DependencyEdge> for GraphEdge {
    fn from(edge: &DependencyEdge) -> Self {
        Self {
            kind: edge.kind,
            weight: edge.count,
            call_sites: edge.location.into_iter().collect(),
            metadata: BTreeMap::new(),
        }
    }
}

impl From<GraphEdge> for DependencyEdge {
    fn from(edge: GraphEdge) -> Self {
        Self {
            kind: edge.kind,
            count: edge.weight,
            location: edge.call_sites.first().copied(),
        }
    }
}

impl From<EdgeKind> for GraphEdge {
    fn from(kind: EdgeKind) -> Self {
        Self::new(DependencyKind::from(kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::span::Position;

    #[test]
    fn test_edge_kind_conversions() {
        assert_eq!(
            DependencyKind::from(EdgeKind::Import),
            DependencyKind::RuntimeImport
        );
        assert_eq!(DependencyKind::from(EdgeKind::Call), DependencyKind::Call);
        assert_eq!(
            DependencyKind::from(EdgeKind::Inherits),
            DependencyKind::Extends
        );
        assert_eq!(
            DependencyKind::from(EdgeKind::TypeReference),
            DependencyKind::TypeOnlyImport
        );
        assert_eq!(
            DependencyKind::from(EdgeKind::Export),
            DependencyKind::RuntimeImport
        );

        assert_eq!(
            EdgeKind::from(DependencyKind::RuntimeImport),
            EdgeKind::Import
        );
        assert_eq!(
            EdgeKind::from(DependencyKind::DynamicImport),
            EdgeKind::Import
        );
        assert_eq!(
            EdgeKind::from(DependencyKind::TypeOnlyImport),
            EdgeKind::TypeReference
        );
        assert_eq!(EdgeKind::from(DependencyKind::Call), EdgeKind::Call);
        assert_eq!(EdgeKind::from(DependencyKind::Extends), EdgeKind::Inherits);
        assert_eq!(
            EdgeKind::from(DependencyKind::Implements),
            EdgeKind::Inherits
        );
        assert_eq!(EdgeKind::from(DependencyKind::Instantiates), EdgeKind::Call);
    }

    #[test]
    fn test_graph_edge_builder_and_increment() {
        let span = Span::new(Position::new(10, 2, 100), Position::new(10, 20, 118));
        let mut edge = GraphEdge::new(DependencyKind::Call)
            .with_weight(2)
            .with_call_site(span)
            .with_metadata("dynamic", "false");

        assert_eq!(edge.kind, DependencyKind::Call);
        assert_eq!(edge.weight, 2);
        assert_eq!(edge.call_sites, vec![span]);
        assert_eq!(
            edge.metadata.get("dynamic").map(String::as_str),
            Some("false")
        );

        edge.increment_weight();
        assert_eq!(edge.weight, 3);

        let span2 = Span::new(Position::new(12, 2, 130), Position::new(12, 20, 148));
        edge.add_call_site(span2);
        assert_eq!(edge.weight, 4);
        assert_eq!(edge.call_sites.len(), 2);
    }

    #[test]
    fn test_graph_edge_serde_roundtrip() {
        let span = Span::new(Position::new(1, 1, 0), Position::new(1, 10, 9));
        let edge = GraphEdge::new(DependencyKind::Extends)
            .with_weight(5)
            .with_call_site(span)
            .with_metadata("base", "EventEmitter");

        let json = serde_json::to_string(&edge).expect("edge serialization succeeds");
        let deserialized: GraphEdge =
            serde_json::from_str(&json).expect("edge deserialization succeeds");

        assert_eq!(edge, deserialized);
    }
}
