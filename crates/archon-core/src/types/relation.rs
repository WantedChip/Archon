//! Dependency relation models and architectural edge descriptors.
//!
//! Categorizes directional dependencies (`DependencyKind`) between code entities and modules,
//! maintaining call-site source spans and usage weights via `DependencyEdge`.

use serde::{Deserialize, Serialize};

use super::span::Span;

/// Semantic classification of a directional dependency relationship between entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DependencyKind {
    /// Direct runtime module or package import evaluated on startup.
    RuntimeImport,
    /// Compile-time or type-only import (e.g. TypeScript `import type`, Python `TYPE_CHECKING`).
    TypeOnlyImport,
    /// Dynamic or lazy runtime import (e.g. dynamic `import()`, deferred require).
    DynamicImport,
    /// Function, method, or macro invocation.
    Call,
    /// Class inheritance or struct extension.
    Extends,
    /// Interface or protocol contract implementation.
    Implements,
    /// Object instantiation or constructor invocation.
    Instantiates,
}

impl DependencyKind {
    /// Returns true if this dependency exists solely for compile-time type verification.
    #[inline]
    pub const fn is_type_only(&self) -> bool {
        matches!(self, Self::TypeOnlyImport)
    }

    /// Returns true if this dependency executes or links at runtime.
    #[inline]
    pub const fn is_runtime(&self) -> bool {
        !self.is_type_only()
    }

    /// Returns true if this relationship represents an import directive.
    #[inline]
    pub const fn is_import(&self) -> bool {
        matches!(
            self,
            Self::RuntimeImport | Self::TypeOnlyImport | Self::DynamicImport
        )
    }

    /// Returns true if this relationship represents OOP subtyping or interface contract fulfillment.
    #[inline]
    pub const fn is_inheritance(&self) -> bool {
        matches!(self, Self::Extends | Self::Implements)
    }
}

/// Weighted directed dependency edge connecting two entities in the architectural graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyEdge {
    /// Specific semantic kind of dependency.
    pub kind: DependencyKind,
    /// Total count of occurrences, references, or invocations.
    pub count: usize,
    /// Primary or initial call site location span in source code, if recorded.
    pub location: Option<Span>,
}

impl DependencyEdge {
    /// Creates a new `DependencyEdge` with a default occurrence count of 1 and no call site span.
    #[inline]
    pub const fn new(kind: DependencyKind) -> Self {
        Self {
            kind,
            count: 1,
            location: None,
        }
    }

    /// Creates a `DependencyEdge` with explicit count and location span.
    #[inline]
    pub const fn with_details(kind: DependencyKind, count: usize, location: Option<Span>) -> Self {
        Self {
            kind,
            count,
            location,
        }
    }

    /// Configures the occurrence count for this edge.
    #[inline]
    pub const fn with_count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// Configures the call site location span for this edge.
    #[inline]
    pub const fn with_location(mut self, location: Span) -> Self {
        self.location = Some(location);
        self
    }

    /// Increments the occurrence count by 1 (saturating at `usize::MAX`).
    #[inline]
    pub fn increment(&mut self) {
        self.count = self.count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::span::Position;

    #[test]
    fn test_dependency_kind_predicates() {
        assert!(DependencyKind::TypeOnlyImport.is_type_only());
        assert!(!DependencyKind::TypeOnlyImport.is_runtime());
        assert!(DependencyKind::TypeOnlyImport.is_import());
        assert!(!DependencyKind::TypeOnlyImport.is_inheritance());

        assert!(DependencyKind::RuntimeImport.is_runtime());
        assert!(!DependencyKind::RuntimeImport.is_type_only());
        assert!(DependencyKind::RuntimeImport.is_import());

        assert!(DependencyKind::DynamicImport.is_runtime());
        assert!(DependencyKind::DynamicImport.is_import());

        assert!(DependencyKind::Call.is_runtime());
        assert!(!DependencyKind::Call.is_import());

        assert!(DependencyKind::Extends.is_inheritance());
        assert!(DependencyKind::Implements.is_inheritance());
        assert!(!DependencyKind::Instantiates.is_inheritance());
        assert!(DependencyKind::Instantiates.is_runtime());
    }

    #[test]
    fn test_dependency_edge_builder_and_increment() {
        let span = Span::new(Position::new(14, 5, 220), Position::new(14, 30, 245));
        let mut edge = DependencyEdge::new(DependencyKind::Call)
            .with_count(2)
            .with_location(span);

        assert_eq!(edge.kind, DependencyKind::Call);
        assert_eq!(edge.count, 2);
        assert_eq!(edge.location, Some(span));

        edge.increment();
        assert_eq!(edge.count, 3);
    }

    #[test]
    fn test_dependency_edge_serde_roundtrip() {
        let span = Span::new(Position::new(3, 1, 40), Position::new(3, 25, 64));
        let edge = DependencyEdge::with_details(DependencyKind::RuntimeImport, 5, Some(span));

        let json = serde_json::to_string(&edge).expect("edge serialization succeeds");
        let deserialized: DependencyEdge =
            serde_json::from_str(&json).expect("edge deserialization succeeds");

        assert_eq!(edge, deserialized);
    }
}
