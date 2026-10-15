//! Error types and result definitions for Archon core.

use thiserror::Error;

/// Root error type for Archon core analysis and graph operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArchonError {
    /// Failure during AST parsing or grammar traversal.
    #[error("Parse error: {0}")]
    ParseError(String),

    /// Architectural boundary or visibility rule violation.
    #[error("Rule violation: {0}")]
    RuleViolation(String),

    /// Structural or topological error within the dependency graph.
    #[error("Graph error: {0}")]
    GraphError(String),

    /// Circular dependency detected in the module hierarchy.
    #[error("Cycle detected: {0}")]
    CycleDetected(String),

    /// Invalid or malformed configuration schema.
    #[error("Configuration error: {0}")]
    ConfigError(String),

    /// Failure during baseline recording, comparison, or serialization.
    #[error("Baseline error: {0}")]
    BaselineError(String),

    /// Failure during cache serialization, disk persistence, or loading.
    #[error("Cache error: {0}")]
    CacheError(String),
}

/// Convenience result alias for Archon operations.
pub type Result<T> = std::result::Result<T, ArchonError>;
