//! Cached AST and dependency edge representations for incremental builds.
//!
//! Models serialized file cache records ([`CachedFileEntry`]), cache metadata ([`CachedFileMetadata`]),
//! and complete project-level cache indexes ([`CacheManifest`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{ArchonError, Result};
use crate::rules::boundary::normalize_path;
use crate::types::entity::EntityNode;
use crate::types::relation::{DependencyEdge, DependencyKind};
use crate::types::span::Span;

/// Current binary cache schema version.
///
/// Incremented when structural changes are made to cache entry representations,
/// invalidating older disk cache files cleanly and triggering automatic re-generation.
pub const CURRENT_CACHE_SCHEMA_VERSION: u32 = 1;

/// Current Archon package version string.
pub const CURRENT_TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

/// File-level filesystem metadata recorded at cache insertion time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CachedFileMetadata {
    /// File size in bytes.
    pub size: u64,
    /// Last modified Unix epoch timestamp in seconds.
    pub timestamp: u64,
}

/// Cached AST entities, dependency relations, and content hash for a single source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedFileEntry {
    /// Normalized source file path relative to repository root (e.g. `src/auth/service.ts`).
    pub path: String,
    /// 64-bit XXH3 content hash of the source file bytes.
    pub content_hash: u64,
    /// 64-bit XXH3 hash of the active Archon configuration.
    pub config_hash: u64,
    /// Extracted AST entity declarations within the file.
    pub entities: Vec<EntityNode>,
    /// Outbound dependency edges paired with the target module or symbol ID.
    pub dependencies: Vec<(DependencyEdge, String)>,
    /// File size in bytes at the time of caching.
    pub size: u64,
    /// Modification timestamp recorded at the time of caching.
    pub timestamp: u64,
    /// Structured metadata container.
    pub metadata: CachedFileMetadata,
}

impl CachedFileEntry {
    /// Constructs a new `CachedFileEntry` with normalized path and metadata.
    pub fn new(
        path: impl Into<String>,
        content_hash: u64,
        config_hash: u64,
        entities: Vec<EntityNode>,
        dependencies: Vec<(DependencyEdge, String)>,
        size: u64,
        timestamp: u64,
    ) -> Self {
        let normalized = normalize_path(&path.into());
        Self {
            path: normalized,
            content_hash,
            config_hash,
            entities,
            dependencies,
            size,
            timestamp,
            metadata: CachedFileMetadata { size, timestamp },
        }
    }

    /// Formats the 64-bit content hash as a 16-character hexadecimal string.
    #[inline]
    pub fn content_hash_hex(&self) -> String {
        format!("{:016x}", self.content_hash)
    }

    /// Formats the 64-bit config hash as a 16-character hexadecimal string.
    #[inline]
    pub fn config_hash_hex(&self) -> String {
        format!("{:016x}", self.config_hash)
    }

    /// Returns true if both the content hash and config hash match the provided active values.
    #[inline]
    pub fn is_fresh(&self, current_content_hash: u64, current_config_hash: u64) -> bool {
        self.content_hash == current_content_hash && self.config_hash == current_config_hash
    }

    /// Returns true if the file content hash matches the provided active content hash.
    #[inline]
    pub fn is_content_fresh(&self, current_content_hash: u64) -> bool {
        self.content_hash == current_content_hash
    }

    /// Returns true if the configuration hash matches the provided active config hash.
    #[inline]
    pub fn is_config_fresh(&self, current_config_hash: u64) -> bool {
        self.config_hash == current_config_hash
    }

    /// Appends an AST entity to this cache entry.
    pub fn with_entity(mut self, entity: EntityNode) -> Self {
        self.entities.push(entity);
        self
    }

    /// Appends multiple AST entities to this cache entry.
    pub fn with_entities(mut self, entities: impl IntoIterator<Item = EntityNode>) -> Self {
        self.entities.extend(entities);
        self
    }

    /// Appends a dependency edge paired with its target identifier.
    pub fn with_dependency(mut self, edge: DependencyEdge, target: impl Into<String>) -> Self {
        self.dependencies.push((edge, target.into()));
        self
    }

    /// Appends multiple dependency edges.
    pub fn with_dependencies(
        mut self,
        deps: impl IntoIterator<Item = (DependencyEdge, String)>,
    ) -> Self {
        self.dependencies.extend(deps);
        self
    }

    /// Appends a dependency relation with target ID, kind, and optional call site span.
    pub fn with_relation(
        mut self,
        target: impl Into<String>,
        kind: DependencyKind,
        span: Option<Span>,
    ) -> Self {
        let mut edge = DependencyEdge::new(kind);
        if let Some(s) = span {
            edge = edge.with_location(s);
        }
        self.dependencies.push((edge, target.into()));
        self
    }

    /// Updates the recorded file metadata (size and modification timestamp).
    pub fn with_metadata(mut self, size: u64, timestamp: u64) -> Self {
        self.size = size;
        self.timestamp = timestamp;
        self.metadata = CachedFileMetadata { size, timestamp };
        self
    }
}

/// Top-level cache manifest storing the version, configuration hash, and all cached file entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheManifest {
    /// Schema version for binary compatibility verification.
    pub schema_version: u32,
    /// 64-bit XXH3 hash of the active configuration schema.
    pub config_hash: u64,
    /// Tool version that produced the cache snapshot.
    pub tool_version: String,
    /// Map of normalized file paths to cached file entries.
    pub entries: BTreeMap<String, CachedFileEntry>,
}

impl CacheManifest {
    /// Initializes a new empty `CacheManifest` with the current schema version and tool version.
    pub fn new(config_hash: u64) -> Self {
        Self {
            schema_version: CURRENT_CACHE_SCHEMA_VERSION,
            config_hash,
            tool_version: CURRENT_TOOL_VERSION.to_string(),
            entries: BTreeMap::new(),
        }
    }

    /// Overrides the recorded tool version string.
    pub fn with_tool_version(mut self, version: impl Into<String>) -> Self {
        self.tool_version = version.into();
        self
    }

    /// Inserts or replaces a cached file entry, ensuring the path is normalized.
    pub fn insert(&mut self, mut entry: CachedFileEntry) {
        entry.path = normalize_path(&entry.path);
        self.entries.insert(entry.path.clone(), entry);
    }

    /// Retrieves a cached file entry by path, normalizing cross-platform separators.
    pub fn get(&self, path: &str) -> Option<&CachedFileEntry> {
        let normalized = normalize_path(path);
        self.entries.get(&normalized)
    }

    /// Retrieves a mutable reference to a cached file entry by path.
    pub fn get_mut(&mut self, path: &str) -> Option<&mut CachedFileEntry> {
        let normalized = normalize_path(path);
        self.entries.get_mut(&normalized)
    }

    /// Removes a cached file entry by path, returning the removed entry if present.
    pub fn remove(&mut self, path: &str) -> Option<CachedFileEntry> {
        let normalized = normalize_path(path);
        self.entries.remove(&normalized)
    }

    /// Checks whether an entry exists for the given path.
    pub fn contains_file(&self, path: &str) -> bool {
        let normalized = normalize_path(path);
        self.entries.contains_key(&normalized)
    }

    /// Returns the number of cached file entries.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if there are no cached file entries.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clears all cached file entries.
    #[inline]
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Serializes this manifest to compact binary format using Bincode.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        bincode::serialize(self).map_err(|e| {
            ArchonError::CacheError(format!(
                "Failed to serialize cache manifest to bincode: {e}"
            ))
        })
    }

    /// Deserializes a manifest from Bincode binary bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        bincode::deserialize(bytes).map_err(|e| {
            ArchonError::CacheError(format!(
                "Failed to deserialize cache manifest from bincode: {e}"
            ))
        })
    }

    /// Serializes this manifest to compact binary format (alias for [`to_bytes`]).
    #[inline]
    pub fn to_bincode(&self) -> Result<Vec<u8>> {
        self.to_bytes()
    }

    /// Deserializes a manifest from Bincode binary bytes (alias for [`from_bytes`]).
    #[inline]
    pub fn from_bincode(bytes: &[u8]) -> Result<Self> {
        Self::from_bytes(bytes)
    }

    /// Serializes this manifest to pretty-printed JSON.
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| {
            ArchonError::CacheError(format!("Failed to serialize cache manifest to JSON: {e}"))
        })
    }

    /// Deserializes a manifest from a JSON string.
    pub fn from_json(json: &str) -> Result<Self> {
        serde_json::from_str(json).map_err(|e| {
            ArchonError::CacheError(format!(
                "Failed to deserialize cache manifest from JSON: {e}"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::entity::{EntityKind, Visibility};
    use crate::types::span::Position;

    #[test]
    fn test_cached_file_entry_freshness() {
        let span = Span::new(Position::new(1, 1, 0), Position::new(10, 1, 120));
        let entity = EntityNode::new(
            "src::auth::AuthService",
            "AuthService",
            EntityKind::Class,
            span,
            Visibility::Public,
        );
        let edge = DependencyEdge::new(DependencyKind::RuntimeImport);

        let entry = CachedFileEntry::new(
            "src/auth/service.ts",
            0x1234_5678_9abc_def0,
            0xcafe_babe_dead_beef,
            vec![entity],
            vec![(edge, "src/models/user.ts".to_string())],
            1024,
            1_700_000_000,
        );

        assert_eq!(entry.path, "src/auth/service.ts");
        assert_eq!(entry.content_hash_hex(), "123456789abcdef0");
        assert_eq!(entry.config_hash_hex(), "cafebabedeadbeef");
        assert!(entry.is_fresh(0x1234_5678_9abc_def0, 0xcafe_babe_dead_beef));
        assert!(!entry.is_fresh(0x9999, 0xcafe_babe_dead_beef));
        assert!(!entry.is_fresh(0x1234_5678_9abc_def0, 0x9999));
        assert_eq!(entry.size, 1024);
        assert_eq!(entry.timestamp, 1_700_000_000);
        assert_eq!(entry.metadata.size, 1024);
        assert_eq!(entry.metadata.timestamp, 1_700_000_000);
    }

    #[test]
    fn test_manifest_bincode_and_json_roundtrip() {
        let mut manifest = CacheManifest::new(0xdead_beef);
        let entry = CachedFileEntry::new(
            r"src\lib.rs",
            0x1111_2222_3333_4444,
            0xdead_beef,
            vec![],
            vec![],
            512,
            1_690_000_000,
        );
        manifest.insert(entry);

        assert!(manifest.contains_file("src/lib.rs"));
        assert!(manifest.contains_file(r"src\lib.rs"));
        assert_eq!(manifest.len(), 1);

        // Bincode roundtrip
        let bytes = manifest.to_bytes().expect("bincode serialization succeeds");
        let decoded = CacheManifest::from_bytes(&bytes).expect("bincode deserialization succeeds");
        assert_eq!(manifest, decoded);

        // JSON roundtrip
        let json = manifest.to_json().expect("json serialization succeeds");
        let json_decoded = CacheManifest::from_json(&json).expect("json deserialization succeeds");
        assert_eq!(manifest, json_decoded);
    }
}
