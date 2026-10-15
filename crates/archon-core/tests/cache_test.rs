//! Integration and unit tests for the content-hashed incremental AST & graph cache engine.

use std::path::PathBuf;
use std::time::Instant;

use archon_core::cache::{
    compute_config_hash, compute_content_hash, compute_content_hash_hex, CacheEngine,
    CacheManifest, CachedFileEntry, CURRENT_CACHE_SCHEMA_VERSION,
};
use archon_core::config::ArchonConfig;
use archon_core::graph::CodeGraphBuilder;
use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::relation::{DependencyEdge, DependencyKind};
use archon_core::types::span::{Position, Span};

fn make_temp_dir(suffix: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "archon_cache_test_{}_{}_{}",
        suffix,
        std::process::id(),
        nanos
    ));
    std::fs::create_dir_all(&dir).expect("failed to create temporary test directory");
    dir
}

fn sample_span() -> Span {
    Span::new(Position::new(1, 1, 0), Position::new(10, 1, 200))
}

fn sample_entity(id: &str, name: &str, kind: EntityKind) -> EntityNode {
    EntityNode::new(id, name, kind, sample_span(), Visibility::Public)
}

#[test]
fn test_cache_hit_and_miss_behavior() {
    let config_hash = 0xcafe_1234;
    let mut engine = CacheEngine::new(config_hash);

    let file_path = "src/services/auth.ts";
    let content = b"export class AuthService { login() {} }";
    let content_hash = compute_content_hash(content);

    // Initial check: miss
    assert!(!engine.is_fresh(file_path, content_hash));
    assert!(engine.get_if_fresh(file_path, content_hash).is_none());
    assert_eq!(engine.hits(), 0);
    assert_eq!(engine.misses(), 1);

    // Insert parsed file
    let entity = sample_entity(
        "src::services::auth::AuthService",
        "AuthService",
        EntityKind::Class,
    );
    let edge = DependencyEdge::new(DependencyKind::RuntimeImport);
    engine.insert(
        file_path,
        content_hash,
        vec![entity.clone()],
        vec![(edge, "src/models/user.ts".to_string())],
        content.len() as u64,
        1_700_000_000,
    );

    // Cache hit on identical content
    assert!(engine.is_fresh(file_path, content_hash));
    let cached = engine
        .get_if_fresh(file_path, content_hash)
        .expect("should return fresh cached entry");
    assert_eq!(cached.path, "src/services/auth.ts");
    assert_eq!(cached.content_hash, content_hash);
    assert_eq!(cached.entities.len(), 1);
    assert_eq!(cached.entities[0].name, "AuthService");
    assert_eq!(cached.dependencies.len(), 1);
    assert_eq!(cached.dependencies[0].1, "src/models/user.ts");
    assert_eq!(engine.hits(), 1);
    assert_eq!(engine.misses(), 1);

    // Cache miss on modified content
    let modified_content = b"export class AuthService { login() {} logout() {} }";
    let modified_hash = compute_content_hash(modified_content);
    assert_ne!(content_hash, modified_hash);
    assert!(!engine.is_fresh(file_path, modified_hash));
    assert!(engine.get_if_fresh(file_path, modified_hash).is_none());
    assert_eq!(engine.hits(), 1);
    assert_eq!(engine.misses(), 2);
    assert!((engine.hit_rate() - 1.0 / 3.0).abs() < 1e-6);
}

#[test]
fn test_warm_cache_retrieval_speed() {
    let config_hash = 0x9999_8888;
    let mut engine = CacheEngine::new(config_hash);

    let num_files = 1_000;
    let mut file_hashes = Vec::with_capacity(num_files);

    for i in 0..num_files {
        let path = format!("src/module_{}/file_{}.ts", i / 10, i);
        let content = format!("export const val_{} = {};", i, i);
        let hash = compute_content_hash(content.as_bytes());
        let entity = sample_entity(
            &format!("val_{}", i),
            &format!("val_{}", i),
            EntityKind::Variable,
        );
        let edge = DependencyEdge::new(DependencyKind::RuntimeImport);

        engine.insert(
            &path,
            hash,
            vec![entity],
            vec![(edge, "src/shared/types.ts".to_string())],
            content.len() as u64,
            1_700_000_000,
        );

        file_hashes.push((path, hash));
    }

    assert_eq!(engine.len(), num_files);

    // Warm cache lookup benchmark
    let start = Instant::now();
    for (path, hash) in &file_hashes {
        let entry = engine.get_if_fresh(path, *hash);
        assert!(entry.is_some());
    }
    let elapsed = start.elapsed();

    // Verify retrieval speed is well below 15ms target
    assert!(
        elapsed.as_millis() < 15,
        "Warm cache lookup for {} files took {:?}, expected <15ms",
        num_files,
        elapsed
    );
    assert_eq!(engine.hits(), num_files);
    assert_eq!(engine.misses(), 0);
    assert!((engine.hit_rate() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn test_atomic_disk_save_and_load_roundtrip() {
    let temp_dir = make_temp_dir("roundtrip");
    let cache_file = temp_dir.join("archon_cache.bin");
    let config_hash = 0xfeed_beef;

    let mut engine = CacheEngine::with_path(&cache_file, config_hash);

    // Populate multiple entries
    let entity1 = sample_entity("domain::User", "User", EntityKind::Struct);
    let edge1 = DependencyEdge::new(DependencyKind::Extends);
    engine.insert(
        "crates/domain/src/user.rs",
        0x1111_aaaa,
        vec![entity1],
        vec![(edge1, "domain::Entity".to_string())],
        1024,
        1_680_000_000,
    );

    let entity2 = sample_entity("infra::Repo", "Repo", EntityKind::Struct);
    let edge2 = DependencyEdge::new(DependencyKind::Implements);
    engine.insert(
        "crates/infra/src/repo.rs",
        0x2222_bbbb,
        vec![entity2],
        vec![(edge2, "domain::User".to_string())],
        2048,
        1_680_000_500,
    );

    // Save to disk
    engine.save_to_disk().expect("save_to_disk succeeds");
    assert!(cache_file.exists());

    // Load from disk
    let loaded =
        CacheEngine::load_from_disk(&cache_file, config_hash).expect("load_from_disk succeeds");

    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded.config_hash(), config_hash);

    let user_entry = loaded
        .get_entry("crates/domain/src/user.rs")
        .expect("user entry found");
    assert_eq!(user_entry.content_hash, 0x1111_aaaa);
    assert_eq!(user_entry.size, 1024);
    assert_eq!(user_entry.timestamp, 1_680_000_000);
    assert_eq!(user_entry.entities.len(), 1);
    assert_eq!(user_entry.entities[0].name, "User");
    assert_eq!(user_entry.dependencies.len(), 1);
    assert_eq!(user_entry.dependencies[0].1, "domain::Entity");

    let repo_entry = loaded
        .get_entry("crates/infra/src/repo.rs")
        .expect("repo entry found");
    assert_eq!(repo_entry.content_hash, 0x2222_bbbb);
    assert_eq!(repo_entry.size, 2048);
    assert_eq!(repo_entry.dependencies[0].1, "domain::User");

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_corrupted_truncated_cache_automatic_recovery() {
    let temp_dir = make_temp_dir("corruption");
    let cache_file = temp_dir.join("archon_cache.bin");
    let config_hash = 0x1234_5678;

    // Case 1: Corrupted garbage bytes
    std::fs::write(
        &cache_file,
        b"NOT_A_VALID_BINCODE_OR_CACHE_FILE_AT_ALL_GARBAGE_BYTES_123456789",
    )
    .expect("write garbage bytes");

    let recovered = CacheEngine::load_from_disk(&cache_file, config_hash)
        .expect("load on corrupted file must recover cleanly without error");
    assert!(
        recovered.is_empty(),
        "corrupted cache must yield clean empty engine"
    );
    assert_eq!(recovered.config_hash(), config_hash);

    // Case 2: Truncated file (short byte slice)
    std::fs::write(&cache_file, [0x01, 0x02, 0x03]).expect("write truncated bytes");

    let recovered_trunc = CacheEngine::load_from_disk(&cache_file, config_hash)
        .expect("load on truncated file must recover cleanly without error");
    assert!(
        recovered_trunc.is_empty(),
        "truncated cache must yield clean empty engine"
    );

    // Case 3: Incompatible schema version
    let mut manifest = CacheManifest::new(config_hash);
    manifest.schema_version = CURRENT_CACHE_SCHEMA_VERSION + 99; // Far future schema
    let bytes = manifest
        .to_bytes()
        .expect("manifest serialization succeeds");
    std::fs::write(&cache_file, &bytes).expect("write future schema");

    let recovered_schema = CacheEngine::load_from_disk(&cache_file, config_hash)
        .expect("load on incompatible schema version must recover cleanly");
    assert!(
        recovered_schema.is_empty(),
        "incompatible schema must discard and initialize clean cache"
    );

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_cache_invalidation_on_config_hash_changes() {
    let temp_dir = make_temp_dir("config_change");
    let cache_file = temp_dir.join("archon_cache.bin");
    let original_config_hash = 0xaaaa_bbbb;
    let new_config_hash = 0xcccc_dddd;

    let mut engine = CacheEngine::with_path(&cache_file, original_config_hash);
    engine.insert("src/index.ts", 0x1111, vec![], vec![], 100, 100);
    engine.save_to_disk().expect("save succeeds");

    // Load with new config hash -> invalidated
    let loaded = CacheEngine::load_from_disk(&cache_file, new_config_hash).expect("load succeeds");
    assert!(
        loaded.is_empty(),
        "cache entries must be discarded when configuration hash changes"
    );
    assert_eq!(loaded.config_hash(), new_config_hash);

    // In-memory update
    let mut mem_engine = CacheEngine::new(original_config_hash);
    mem_engine.insert("src/index.ts", 0x1111, vec![], vec![], 100, 100);
    assert_eq!(mem_engine.len(), 1);

    mem_engine.set_config_hash(new_config_hash);
    assert!(mem_engine.is_empty());
    assert_eq!(mem_engine.config_hash(), new_config_hash);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_selective_dirty_file_reparsing() {
    let config_hash = 0x5555_6666;
    let mut engine = CacheEngine::new(config_hash);

    // 3 files in repo
    let file_a = "src/routes/api.ts";
    let file_b = "src/services/data.ts";
    let file_c = "src/utils/math.ts";

    let hash_a = compute_content_hash(b"export const api = true;");
    let hash_b_v1 = compute_content_hash(b"export const data = 1;");
    let hash_c = compute_content_hash(b"export const add = (x, y) => x + y;");

    let entity_a = sample_entity("api", "api", EntityKind::Variable);
    let entity_b_v1 = sample_entity("data_v1", "data", EntityKind::Variable);
    let entity_c = sample_entity("add", "add", EntityKind::Function);

    engine.insert(file_a, hash_a, vec![entity_a.clone()], vec![], 50, 100);
    engine.insert(file_b, hash_b_v1, vec![entity_b_v1], vec![], 60, 100);
    engine.insert(file_c, hash_c, vec![entity_c.clone()], vec![], 70, 100);

    assert_eq!(engine.len(), 3);

    // Developer modifies only file_b
    let hash_b_v2 = compute_content_hash(b"export const data = 2; export const secret = 42;");
    let entity_b_v2_1 = sample_entity("data_v2", "data", EntityKind::Variable);
    let entity_b_v2_2 = sample_entity("secret", "secret", EntityKind::Variable);

    // Check files during incremental run:
    // file_a: unchanged -> cache hit
    assert!(engine.is_fresh(file_a, hash_a));
    let cached_a = engine.get_if_fresh(file_a, hash_a).expect("file_a fresh");
    assert_eq!(cached_a.entities[0].id, "api");

    // file_b: dirty -> cache miss
    assert!(!engine.is_fresh(file_b, hash_b_v2));
    assert!(engine.get_if_fresh(file_b, hash_b_v2).is_none());

    // file_c: unchanged -> cache hit
    assert!(engine.is_fresh(file_c, hash_c));
    let cached_c = engine.get_if_fresh(file_c, hash_c).expect("file_c fresh");
    assert_eq!(cached_c.entities[0].id, "add");

    // Update only dirty file_b
    engine.insert(
        file_b,
        hash_b_v2,
        vec![entity_b_v2_1, entity_b_v2_2],
        vec![],
        80,
        200,
    );

    // Verify cache status:
    // Total files still 3
    assert_eq!(engine.len(), 3);
    // file_a and file_c untouched
    assert!(engine.is_fresh(file_a, hash_a));
    assert!(engine.is_fresh(file_c, hash_c));
    // file_b now fresh with v2
    assert!(engine.is_fresh(file_b, hash_b_v2));
    assert_eq!(engine.get_entry(file_b).unwrap().entities.len(), 2);
}

#[test]
fn test_cache_clean_removes_disk_file() {
    let temp_dir = make_temp_dir("clean");
    let cache_file = temp_dir.join("archon_cache.bin");
    let mut engine = CacheEngine::with_path(&cache_file, 0x1122_3344);

    engine.insert("src/foo.ts", 0x123, vec![], vec![], 10, 10);
    engine.save_to_disk().expect("save succeeds");
    assert!(cache_file.exists());

    // Clean cache
    engine.clean().expect("clean succeeds");
    assert!(
        !cache_file.exists(),
        "cache file on disk must be removed by clean()"
    );
    assert!(
        engine.is_empty(),
        "in-memory entries must be cleared by clean()"
    );
    assert_eq!(engine.hits(), 0);
    assert_eq!(engine.misses(), 0);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_cache_integration_with_codegraph_builder() {
    let span = sample_span();
    let entity = EntityNode::new(
        "app::services::PaymentService",
        "PaymentService",
        EntityKind::Class,
        span,
        Visibility::Public,
    );
    let edge = DependencyEdge::with_details(DependencyKind::RuntimeImport, 2, Some(span));

    let cached_entry = CachedFileEntry::new(
        "src/services/payment.ts",
        0xaaaa_bbbb,
        0xcccc_dddd,
        vec![entity],
        vec![(edge, "src/models/invoice.ts".to_string())],
        512,
        1_700_000_000,
    );

    let mut builder = CodeGraphBuilder::new();
    let result = builder.ingest_cached_entry(&cached_entry, Some("application"));
    assert!(result.is_ok());

    let graph = builder.build();
    assert!(graph.contains_node("src/services/payment.ts"));
    assert!(graph.contains_node("app::services::PaymentService"));
    assert!(graph.contains_node("src/models/invoice.ts"));
    assert_eq!(graph.edge_count(), 1);
}

#[test]
fn test_config_hash_computation() {
    let config = ArchonConfig::default();
    let hash1 = compute_config_hash(&config).expect("hash computation succeeds");
    let hash2 = compute_config_hash(&config).expect("hash computation succeeds");
    assert_eq!(hash1, hash2);

    let mut modified_config = config.clone();
    modified_config.cycles.max_depth = Some(42);
    let modified_hash = compute_config_hash(&modified_config).expect("hash computation succeeds");
    assert_ne!(hash1, modified_hash);
}

#[test]
fn test_content_hash_hex_formatting() {
    let content = b"hello world";
    let hash = compute_content_hash(content);
    let hex = compute_content_hash_hex(content);
    assert_eq!(hex, format!("{:016x}", hash));
    assert_eq!(hex.len(), 16);
}
