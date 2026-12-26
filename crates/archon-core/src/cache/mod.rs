//! Content-hashed incremental AST and dependency graph cache engine.
//!
//! Provides high-performance persistent caching of parsed file AST entities and extracted
//! graph edges using fast 64-bit XXH3 hashes, supporting sub-15ms warm runs, incremental
//! single-file dirty re-parsing, atomic disk persistence, and automatic corruption recovery.

pub mod entry;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3::xxh3_64;

pub use entry::{
    CacheManifest, CachedFileEntry, CachedFileMetadata, CURRENT_CACHE_SCHEMA_VERSION,
    CURRENT_TOOL_VERSION,
};

use crate::config::ArchonConfig;
use crate::error::{ArchonError, Result};
use crate::rules::boundary::normalize_path;
use crate::types::entity::EntityNode;
use crate::types::relation::DependencyEdge;

/// Default directory for Archon disk cache files.
pub const DEFAULT_CACHE_DIR: &str = ".archon/cache";

/// Default filename for the primary binary cache snapshot.
pub const DEFAULT_CACHE_FILE: &str = "archon_cache.bin";

/// Default full relative path to the binary cache file.
pub const DEFAULT_CACHE_PATH: &str = ".archon/cache/archon_cache.bin";

/// Computes a fast 64-bit XXH3 content hash of the provided byte slice.
#[inline]
pub fn compute_content_hash(content: impl AsRef<[u8]>) -> u64 {
    xxh3_64(content.as_ref())
}

/// Computes a 64-bit XXH3 content hash formatted as a 16-character hexadecimal string.
#[inline]
pub fn compute_content_hash_hex(content: impl AsRef<[u8]>) -> String {
    format!("{:016x}", compute_content_hash(content))
}

/// Computes a 64-bit XXH3 hash from raw bytes (alias for [`compute_content_hash`]).
#[inline]
pub fn compute_bytes_hash(bytes: &[u8]) -> u64 {
    compute_content_hash(bytes)
}

/// Computes a deterministic 64-bit XXH3 hash of an [`ArchonConfig`] configuration instance.
pub fn compute_config_hash(config: &ArchonConfig) -> Result<u64> {
    let json = serde_json::to_vec(config).map_err(|e| {
        ArchonError::CacheError(format!(
            "Failed to serialize ArchonConfig for hash computation: {e}"
        ))
    })?;
    Ok(compute_content_hash(&json))
}

/// Telemetry metrics tracking cache hits, misses, and hit rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CacheStats {
    /// Total number of successful cache hits.
    pub hits: usize,
    /// Total number of cache misses (new or dirty files).
    pub misses: usize,
}

impl CacheStats {
    /// Returns the total number of cache lookups performed.
    #[inline]
    pub const fn total(&self) -> usize {
        self.hits + self.misses
    }

    /// Computes the cache hit rate as a floating-point ratio between 0.0 and 1.0.
    #[inline]
    pub fn hit_rate(&self) -> f64 {
        let total = self.total();
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }

    /// Increments the cache hit counter.
    #[inline]
    pub fn record_hit(&mut self) {
        self.hits = self.hits.saturating_add(1);
    }

    /// Increments the cache miss counter.
    #[inline]
    pub fn record_miss(&mut self) {
        self.misses = self.misses.saturating_add(1);
    }

    /// Resets all hit and miss counters to zero.
    #[inline]
    pub fn reset(&mut self) {
        self.hits = 0;
        self.misses = 0;
    }
}

/// Content-hashed incremental cache engine.
///
/// Coordinates cache freshness checks, dirty file detection, in-memory index retrieval,
/// and atomic disk persistence.
#[derive(Debug, Clone)]
pub struct CacheEngine {
    manifest: CacheManifest,
    config_hash: u64,
    stats: CacheStats,
    cache_path: PathBuf,
}

impl CacheEngine {
    /// Initializes a new, empty `CacheEngine` configured with the default cache path.
    pub fn new(config_hash: u64) -> Self {
        Self::with_path(DEFAULT_CACHE_PATH, config_hash)
    }

    /// Initializes a new `CacheEngine` pointing to a custom cache file path.
    pub fn with_path(cache_path: impl Into<PathBuf>, config_hash: u64) -> Self {
        Self {
            manifest: CacheManifest::new(config_hash),
            config_hash,
            stats: CacheStats::default(),
            cache_path: cache_path.into(),
        }
    }

    /// Constructs a `CacheEngine` wrapping an existing `CacheManifest`.
    pub fn from_manifest(manifest: CacheManifest, cache_path: impl Into<PathBuf>) -> Self {
        let config_hash = manifest.config_hash;
        Self {
            manifest,
            config_hash,
            stats: CacheStats::default(),
            cache_path: cache_path.into(),
        }
    }

    /// Returns the active configuration hash expected by this engine.
    #[inline]
    pub const fn config_hash(&self) -> u64 {
        self.config_hash
    }

    /// Returns the current cache file path.
    #[inline]
    pub fn cache_path(&self) -> &Path {
        &self.cache_path
    }

    /// Sets a new cache file path.
    pub fn set_cache_path(&mut self, path: impl Into<PathBuf>) {
        self.cache_path = path.into();
    }

    /// Returns a shared reference to the underlying cache manifest.
    #[inline]
    pub const fn manifest(&self) -> &CacheManifest {
        &self.manifest
    }

    /// Returns a mutable reference to the underlying cache manifest.
    #[inline]
    pub fn manifest_mut(&mut self) -> &mut CacheManifest {
        &mut self.manifest
    }

    /// Returns a reference to the map of cached file entries.
    #[inline]
    pub const fn entries(&self) -> &BTreeMap<String, CachedFileEntry> {
        &self.manifest.entries
    }

    /// Returns the number of cached file entries.
    #[inline]
    pub fn len(&self) -> usize {
        self.manifest.len()
    }

    /// Returns true if there are no cached entries.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.manifest.is_empty()
    }

    /// Returns the current cache telemetry statistics.
    #[inline]
    pub const fn stats(&self) -> CacheStats {
        self.stats
    }

    /// Returns the total number of cache hits.
    #[inline]
    pub const fn hits(&self) -> usize {
        self.stats.hits
    }

    /// Returns the total number of cache misses.
    #[inline]
    pub const fn misses(&self) -> usize {
        self.stats.misses
    }

    /// Computes the current cache hit rate.
    #[inline]
    pub fn hit_rate(&self) -> f64 {
        self.stats.hit_rate()
    }

    /// Resets the hit and miss telemetry counters.
    #[inline]
    pub fn reset_stats(&mut self) {
        self.stats.reset();
    }

    /// Increments the cache hit counter.
    #[inline]
    pub fn record_hit(&mut self) {
        self.stats.record_hit();
    }

    /// Increments the cache miss counter.
    #[inline]
    pub fn record_miss(&mut self) {
        self.stats.record_miss();
    }

    /// Updates the active configuration hash.
    ///
    /// If the configuration hash differs from the existing manifest, all cached entries
    /// are automatically invalidated to ensure architectural rule consistency.
    pub fn set_config_hash(&mut self, new_config_hash: u64) {
        if self.config_hash != new_config_hash || self.manifest.config_hash != new_config_hash {
            self.config_hash = new_config_hash;
            self.manifest.config_hash = new_config_hash;
            self.manifest.clear();
        }
    }

    /// Retrieves a cached file entry without modifying telemetry or checking freshness.
    pub fn get_entry(&self, path: &str) -> Option<&CachedFileEntry> {
        self.manifest.get(path)
    }

    /// Checks whether a cached entry exists for `path` and has matching content and config hashes.
    pub fn is_fresh(&self, path: &str, content_hash: u64) -> bool {
        if self.manifest.config_hash != self.config_hash {
            return false;
        }
        if let Some(entry) = self.manifest.get(path) {
            entry.is_fresh(content_hash, self.config_hash)
        } else {
            false
        }
    }

    /// Retrieves the cached entry if it is fresh, recording a cache hit or miss accordingly.
    ///
    /// Returns `Some(&CachedFileEntry)` if the file is cached and unchanged; returns `None`
    /// if the file is missing or dirty.
    pub fn get_if_fresh(&mut self, path: &str, content_hash: u64) -> Option<&CachedFileEntry> {
        let normalized = normalize_path(path);
        let fresh = if let Some(entry) = self.manifest.entries.get(&normalized) {
            entry.is_fresh(content_hash, self.config_hash)
                && self.manifest.config_hash == self.config_hash
        } else {
            false
        };

        if fresh {
            self.stats.record_hit();
            self.manifest.entries.get(&normalized)
        } else {
            self.stats.record_miss();
            None
        }
    }

    /// Inserts or replaces a cached file entry.
    pub fn update_entry(&mut self, entry: CachedFileEntry) {
        self.manifest.insert(entry);
    }

    /// Alias for [`update_entry`].
    #[inline]
    pub fn insert_entry(&mut self, entry: CachedFileEntry) {
        self.update_entry(entry);
    }

    /// Constructs and inserts a new cache entry using the engine's active configuration hash.
    pub fn insert(
        &mut self,
        path: impl Into<String>,
        content_hash: u64,
        entities: Vec<EntityNode>,
        dependencies: Vec<(DependencyEdge, String)>,
        size: u64,
        timestamp: u64,
    ) {
        let entry = CachedFileEntry::new(
            path,
            content_hash,
            self.config_hash,
            entities,
            dependencies,
            size,
            timestamp,
        );
        self.update_entry(entry);
    }

    /// Removes a cached file entry by path.
    ///
    /// Returns `true` if an entry was present and removed.
    pub fn invalidate_file(&mut self, path: &str) -> bool {
        self.manifest.remove(path).is_some()
    }

    /// Retains only cached entries whose normalized path exists in `valid_paths`.
    ///
    /// Returns the number of pruned entries.
    pub fn retain_paths(&mut self, valid_paths: &std::collections::HashSet<String>) -> usize {
        let normalized_valid: std::collections::HashSet<String> =
            valid_paths.iter().map(|p| normalize_path(p)).collect();
        let before = self.manifest.entries.len();
        self.manifest
            .entries
            .retain(|k, _| normalized_valid.contains(k));
        before.saturating_sub(self.manifest.entries.len())
    }

    /// Clears all cached file entries from memory.
    pub fn clear(&mut self) {
        self.manifest.clear();
    }

    /// Cleans the cache by clearing in-memory entries, resetting telemetry, and deleting
    /// the persistent cache file on disk if present.
    pub fn clean(&mut self) -> Result<()> {
        self.manifest.clear();
        self.stats.reset();

        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.cache_path.exists() {
                std::fs::remove_file(&self.cache_path).map_err(|e| {
                    ArchonError::CacheError(format!(
                        "Failed to remove cache file at {}: {e}",
                        self.cache_path.display()
                    ))
                })?;
            }
        }

        Ok(())
    }

    /// Persists the cache manifest to disk atomically at the configured cache path.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_to_disk(&self) -> Result<()> {
        self.save_to_path(&self.cache_path)
    }

    /// Persists the cache manifest to disk atomically at the designated path.
    ///
    /// Writes serialization bytes to a temporary sibling file and renames it to replace
    /// the target file, ensuring atomicity against power failure or concurrent readers.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_to_path(&self, path: impl AsRef<Path>) -> Result<()> {
        let target = path.as_ref();
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    ArchonError::CacheError(format!(
                        "Failed to create cache directory {}: {e}",
                        parent.display()
                    ))
                })?;
            }
        }

        let bytes = self.manifest.to_bytes()?;

        let parent_dir = target.parent().unwrap_or_else(|| Path::new("."));
        let tmp_filename = format!(
            ".archon_cache_{}_{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let tmp_path = parent_dir.join(tmp_filename);

        if let Err(e) = std::fs::write(&tmp_path, &bytes) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(ArchonError::CacheError(format!(
                "Failed to write temporary cache file {}: {e}",
                tmp_path.display()
            )));
        }

        // Replace target file atomically; if rename fails because target already exists (e.g. Windows),
        // move target to a temporary backup before renaming the new file into place, restoring on failure.
        if let Err(e) = std::fs::rename(&tmp_path, target) {
            if target.exists() {
                let bak_filename = format!(
                    ".archon_cache_{}_{}.bak",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                );
                let bak_path = parent_dir.join(bak_filename);

                if let Err(bak_err) = std::fs::rename(target, &bak_path) {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(ArchonError::CacheError(format!(
                        "Failed to move existing cache file {} to backup {}: {bak_err} (initial error: {e})",
                        target.display(),
                        bak_path.display()
                    )));
                }

                if let Err(retry_err) = std::fs::rename(&tmp_path, target) {
                    // Attempt to restore previous cache file from backup
                    let _ = std::fs::rename(&bak_path, target);
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(ArchonError::CacheError(format!(
                        "Failed to replace cache file {} with {}: {retry_err} (initial error: {e})",
                        target.display(),
                        tmp_path.display()
                    )));
                }

                let _ = std::fs::remove_file(&bak_path);
            } else {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(ArchonError::CacheError(format!(
                    "Failed to rename temporary cache file {} to {}: {e}",
                    tmp_path.display(),
                    target.display()
                )));
            }
        }

        Ok(())
    }

    /// Loads a cache engine from disk with automatic corruption recovery.
    ///
    /// If the cache file does not exist, is corrupted/truncated, has an incompatible
    /// schema version, or has a mismatched configuration hash, the cache is safely
    /// discarded and a fresh clean engine is returned without error or panic.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_disk(path: impl AsRef<Path>, config_hash: u64) -> Result<Self> {
        let p = path.as_ref();
        if !p.exists() {
            return Ok(Self::with_path(p, config_hash));
        }

        let bytes = match std::fs::read(p) {
            Ok(b) => b,
            Err(_) => {
                return Ok(Self::with_path(p, config_hash));
            }
        };

        let manifest = match CacheManifest::from_bytes(&bytes) {
            Ok(m) => m,
            Err(_) => {
                // Corrupted or truncated: initialize clean cache without error
                return Ok(Self::with_path(p, config_hash));
            }
        };

        if manifest.schema_version != CURRENT_CACHE_SCHEMA_VERSION {
            // Schema mismatch: initialize clean cache
            return Ok(Self::with_path(p, config_hash));
        }

        if manifest.config_hash != config_hash {
            // Config mismatch: initialize clean cache
            return Ok(Self::with_path(p, config_hash));
        }

        Ok(Self {
            manifest,
            config_hash,
            stats: CacheStats::default(),
            cache_path: p.to_path_buf(),
        })
    }

    /// Loads a cache engine from disk or returns a clean engine if loading fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_or_create(path: impl AsRef<Path>, config_hash: u64) -> Self {
        let p = path.as_ref();
        Self::load_from_disk(p, config_hash).unwrap_or_else(|_| Self::with_path(p, config_hash))
    }

    /// Loads a cache engine from the default cache file path (`.archon/cache/archon_cache.bin`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_default(config_hash: u64) -> Result<Self> {
        Self::load_from_disk(DEFAULT_CACHE_PATH, config_hash)
    }
}

/// Convenience function to load a cache engine from disk.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_cache(path: impl AsRef<Path>, config_hash: u64) -> Result<CacheEngine> {
    CacheEngine::load_from_disk(path, config_hash)
}

/// Convenience function to persist a cache engine to disk.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_cache(engine: &CacheEngine) -> Result<()> {
    engine.save_to_disk()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::entity::{EntityKind, Visibility};
    use crate::types::relation::DependencyKind;
    use crate::types::span::{Position, Span};

    #[test]
    fn test_xxh3_hash_computation() {
        let content1 = b"import { auth } from './auth';";
        let content2 = b"import { auth } from './auth';";
        let content3 = b"import { auth } from './auth_v2';";

        let hash1 = compute_content_hash(content1);
        let hash2 = compute_content_hash(content2);
        let hash3 = compute_content_hash(content3);

        assert_eq!(hash1, hash2);
        assert_ne!(hash1, hash3);
        assert_eq!(compute_content_hash_hex(content1).len(), 16);
    }

    #[test]
    fn test_cache_hit_and_miss_tracking() {
        let mut engine = CacheEngine::new(0xabcd_1234);
        let file_path = "src/services/user.ts";
        let content = b"export class UserService {}";
        let content_hash = compute_content_hash(content);

        // Initially not in cache -> miss
        assert!(!engine.is_fresh(file_path, content_hash));
        assert!(engine.get_if_fresh(file_path, content_hash).is_none());
        assert_eq!(engine.hits(), 0);
        assert_eq!(engine.misses(), 1);

        // Insert entry
        let span = Span::new(Position::new(1, 1, 0), Position::new(1, 28, 27));
        let entity = EntityNode::new(
            "src::services::user::UserService",
            "UserService",
            EntityKind::Class,
            span,
            Visibility::Public,
        );
        let edge = DependencyEdge::new(DependencyKind::RuntimeImport);

        engine.insert(
            file_path,
            content_hash,
            vec![entity],
            vec![(edge, "src/models/user.ts".to_string())],
            content.len() as u64,
            1_700_000_000,
        );

        // Now fresh -> hit
        assert!(engine.is_fresh(file_path, content_hash));
        let cached = engine
            .get_if_fresh(file_path, content_hash)
            .expect("entry should be fresh and returned");
        assert_eq!(cached.path, "src/services/user.ts");
        assert_eq!(cached.entities.len(), 1);
        assert_eq!(cached.dependencies.len(), 1);
        assert_eq!(engine.hits(), 1);
        assert_eq!(engine.misses(), 1);
        assert!((engine.hit_rate() - 0.5).abs() < f64::EPSILON);

        // Modified content -> miss
        let modified_hash = compute_content_hash(b"export class UserService { id: string; }");
        assert!(!engine.is_fresh(file_path, modified_hash));
        assert!(engine.get_if_fresh(file_path, modified_hash).is_none());
        assert_eq!(engine.hits(), 1);
        assert_eq!(engine.misses(), 2);
    }

    #[test]
    fn test_cache_invalidation_routines() {
        let mut engine = CacheEngine::new(0x1111);
        engine.insert("src/a.ts", 0xaaa, vec![], vec![], 10, 100);
        engine.insert("src/b.ts", 0xbbb, vec![], vec![], 20, 200);

        assert_eq!(engine.len(), 2);

        // Invalidate single file
        assert!(engine.invalidate_file("src/a.ts"));
        assert_eq!(engine.len(), 1);
        assert!(!engine.manifest().contains_file("src/a.ts"));
        assert!(engine.manifest().contains_file("src/b.ts"));

        // Clear in-memory
        engine.clear();
        assert!(engine.is_empty());
    }

    #[test]
    fn test_config_hash_invalidation() {
        let mut engine = CacheEngine::new(0x1000);
        engine.insert("src/main.rs", 0x999, vec![], vec![], 100, 100);
        assert_eq!(engine.len(), 1);

        // Change config hash -> all entries invalidated
        engine.set_config_hash(0x2000);
        assert_eq!(engine.len(), 0);
        assert_eq!(engine.config_hash(), 0x2000);
    }

    #[test]
    fn test_retain_paths_prunes_stale_entries() {
        let mut engine = CacheEngine::new(0x1234);
        engine.insert("src/keep.ts", 0x1, vec![], vec![], 10, 100);
        engine.insert("src/drop.ts", 0x2, vec![], vec![], 10, 100);
        engine.insert("src/also_keep.ts", 0x3, vec![], vec![], 10, 100);

        let mut valid = std::collections::HashSet::new();
        valid.insert(r".\src\keep.ts".to_string());
        valid.insert("src/also_keep.ts".to_string());

        let pruned = engine.retain_paths(&valid);
        assert_eq!(pruned, 1);
        assert_eq!(engine.len(), 2);
        assert!(engine.manifest().contains_file("src/keep.ts"));
        assert!(engine.manifest().contains_file("src/also_keep.ts"));
        assert!(!engine.manifest().contains_file("src/drop.ts"));
    }
}
