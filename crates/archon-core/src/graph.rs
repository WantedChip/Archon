//! Graph primitives and edge definitions for architectural dependency graphs.

use serde::{Deserialize, Serialize};

/// Classification of a dependency relationship between entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// Weight assigned to directed dependency edges in the architectural graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyEdge {
    /// The specific relationship kind represented by this edge.
    pub kind: EdgeKind,
    /// Number of occurrences or references contributing to this edge.
    pub count: usize,
}
