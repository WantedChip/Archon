//! Core architectural analysis engine, graph abstractions, and rule verification for Archon.
//!
//! This crate is decoupled from operating system filesystem I/O (`std::fs`) in its core
//! analysis paths and from native C bindings to maintain `wasm32-unknown-unknown` compatibility.
//! Note: `ConcurrentInterner` and `RuleEngine` use `std::sync::RwLock` internally for thread-safe
//! shared access on multi-threaded native hosts.

pub mod baseline;
pub mod cache;
pub mod config;
pub mod error;
pub mod graph;
pub mod rules;
pub mod types;

pub use baseline::{
    compare, compute_fingerprint, create_baseline, fnv1a_hash, prune, BaselineComparison,
    BaselineMetadata, BaselineStore, BaselineViolation, DEFAULT_BASELINE_PATH,
};
#[cfg(not(target_arch = "wasm32"))]
pub use baseline::{load_baseline, save_baseline};
pub use cache::{
    compute_bytes_hash, compute_config_hash, compute_content_hash, compute_content_hash_hex,
    CacheEngine, CacheManifest, CacheStats, CachedFileEntry, CachedFileMetadata,
    CURRENT_CACHE_SCHEMA_VERSION, CURRENT_TOOL_VERSION, DEFAULT_CACHE_DIR, DEFAULT_CACHE_FILE,
    DEFAULT_CACHE_PATH,
};
#[cfg(not(target_arch = "wasm32"))]
pub use cache::{load_cache, save_cache};
pub use config::{
    ArchonConfig, BaselineConfig, CyclesConfig, LayerDefinition, PublicApiConfig, RuleDefinition,
    RuleMode, RuleSeverity,
};
pub use error::{ArchonError, Result};
pub use graph::{
    layer_color, AggregationMode, CodeGraph, CodeGraphBuilder, CycleBreakPoint, CycleDetector,
    CycleStep, DependencyEdge, DetectedCycle, EdgeKind, ExportConfig, ExportEdge, ExportFormat,
    ExportGraph, ExportNode, ExportOptions, GraphEdge, GraphExporter, GraphNode, GraphNodeKind,
    ImpactAnalyzer, ImpactConfig, JsonEdge, JsonGraph, JsonNode,
};
pub use rules::{
    extract_package_root, get_internal_enclosing_dir, BoundaryEvaluator, BoundaryViolation,
    CycleViolation, DirectiveKind, LayerFacadeInfo, LayerMatcher, PublicApiChecker,
    PublicApiEvaluator, PublicApiViolation, RuleEngine, Suppression, SuppressionScope,
    SuppressionTable, SuppressionViolation, Violation, ViolationSummary,
};
pub use types::{
    global_interner, intern_str, resolve_interned, AffectedEntity, ConcurrentInterner,
    DependencyKind, EntityKind, EntityNode, ImpactReport, ImpactStatistics, ImpactedNode,
    InternedStr, Position, Span, StringInterner, SymbolPath, SymbolTable, Visibility,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_formatting() {
        let err = ArchonError::ParseError("unexpected token".to_string());
        assert_eq!(err.to_string(), "Parse error: unexpected token");
    }

    #[test]
    fn test_dependency_edge_initialization() {
        let edge = DependencyEdge {
            kind: DependencyKind::RuntimeImport,
            count: 3,
            location: None,
        };
        assert_eq!(edge.kind, DependencyKind::RuntimeImport);
        assert_eq!(edge.count, 3);
        assert_eq!(edge.location, None);
    }
}
