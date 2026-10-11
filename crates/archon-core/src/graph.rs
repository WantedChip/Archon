//! Graph primitives and edge definitions for architectural dependency graphs.

use serde::{Deserialize, Serialize};

pub use crate::types::relation::{DependencyEdge, DependencyKind};

/// Classification of a dependency relationship between entities.
///
/// Retained for backward compatibility with graph algorithms and legacy edge representations.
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
