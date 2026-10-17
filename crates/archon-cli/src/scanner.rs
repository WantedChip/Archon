//! Polyglot source file scanner, resolver integration, and CodeGraph ingestion pipeline.
//!
//! Provides high-speed parallel file discovery via `ignore::WalkBuilder`, memory-mapped
//! file buffer reading (`memmap2`) for large source files (>64KB), Rayon-powered multi-file
//! AST parsing and import resolution, and chunked batch ingestion into `CodeGraph`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use archon_core::cache::{
    compute_config_hash, compute_content_hash, CacheEngine, CacheStats, DEFAULT_CACHE_PATH,
};
use archon_core::config::ArchonConfig;
use archon_core::graph::{CodeGraph, CodeGraphBuilder};
use archon_core::rules::RuleEngine;
use archon_parser::parallel::{parse_source_by_extension, FileBuffer};
use archon_parser::resolver::ResolvedTarget;
use globset::{Glob, GlobSet, GlobSetBuilder};
use rayon::prelude::*;

/// Discovered source code file metadata.
#[derive(Debug, Clone)]
pub struct DiscoveredFile {
    /// Absolute or canonical path on disk.
    pub abs_path: PathBuf,
    /// Normalized forward-slash relative path from the project root.
    pub rel_path: String,
    /// Lowercase file extension (e.g. "ts", "rs", "py", "go").
    pub extension: String,
}

/// Output of a repository scan containing the constructed graph, rule engine, and file list.
#[derive(Debug)]
pub struct ScanResult {
    /// Constructed directed dependency graph with layer tags assigned.
    pub graph: CodeGraph,
    /// Configured rule engine initialized with file suppressions parsed.
    pub engine: RuleEngine,
    /// List of relative paths of all discovered and ingested files.
    pub discovered_files: Vec<String>,
    /// Incremental cache hit/miss statistics if caching was enabled.
    pub cache_stats: Option<CacheStats>,
}

/// Discovers polyglot source files in `root` respecting ignore patterns using parallel traversal.
pub fn discover_source_files(
    root: &Path,
    ignore_patterns: &[String],
) -> Result<Vec<DiscoveredFile>> {
    // Compile globset for ignore patterns
    let mut glob_builder = GlobSetBuilder::new();
    for pattern in ignore_patterns {
        if let Ok(glob) = Glob::new(pattern) {
            glob_builder.add(glob);
        }
    }
    let ignore_set: Option<GlobSet> = glob_builder.build().ok();

    if root.is_file() {
        let ext = root
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if is_supported_extension(&ext) {
            let rel_path = root.file_name().unwrap().to_string_lossy().to_string();
            return Ok(vec![DiscoveredFile {
                abs_path: root.to_path_buf(),
                rel_path,
                extension: ext,
            }]);
        }
        return Ok(Vec::new());
    }

    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .hidden(true)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true);

    let ignore_set_filter = ignore_set.clone();
    let root_buf = root.to_path_buf();
    builder.filter_entry(move |entry| {
        if entry.depth() == 0 {
            return true;
        }
        let file_name = entry.file_name().to_string_lossy();
        if file_name.starts_with('.') && file_name != "." {
            return false;
        }
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            let dirname = file_name.to_lowercase();
            if matches!(
                dirname.as_str(),
                "node_modules"
                    | "target"
                    | "dist"
                    | "build"
                    | "vendor"
                    | "__pycache__"
                    | ".venv"
                    | "venv"
                    | ".git"
                    | ".agents"
                    | ".archon"
            ) {
                return false;
            }

            if let Some(ref set) = ignore_set_filter {
                let path = entry.path();
                let rel = path.strip_prefix(&root_buf).unwrap_or(path);
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if set.is_match(&rel_str) || set.is_match(format!("{}/", rel_str)) {
                    return false;
                }
            }
        }
        true
    });

    let mut files = Vec::with_capacity(512);
    for entry in builder.build().flatten() {
        if entry.file_type().is_some_and(|ft| ft.is_file()) {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();

            if is_supported_extension(&ext) {
                let rel = path.strip_prefix(root).unwrap_or(path);
                let rel_str = rel.to_string_lossy().replace('\\', "/");

                if let Some(ref set) = ignore_set {
                    if set.is_match(&rel_str) {
                        continue;
                    }
                }

                files.push(DiscoveredFile {
                    abs_path: path.to_path_buf(),
                    rel_path: rel_str,
                    extension: ext,
                });
            }
        }
    }

    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(files)
}

/// Checks whether a given file extension is supported by Archon's parsers.
#[inline]
pub fn is_supported_extension(ext: &str) -> bool {
    matches!(
        ext,
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" | "py" | "pyi" | "go" | "rs"
    )
}

/// Scans the repository starting at `root`, parses source files, and constructs a tagged `CodeGraph`.
pub fn scan_and_build_graph(
    root: &Path,
    config: &ArchonConfig,
    no_cache: bool,
) -> Result<ScanResult> {
    let files = discover_source_files(root, &config.ignore)?;
    let mut engine = RuleEngine::new(config.clone())
        .map_err(|e| anyhow::anyhow!("Failed to initialize rule engine: {e}"))?;

    let mut cache_engine = if !no_cache {
        let config_hash = compute_config_hash(config)
            .map_err(|e| anyhow::anyhow!("Failed to compute config hash: {e}"))?;
        let cache_path = root.join(DEFAULT_CACHE_PATH);
        let mut cache = CacheEngine::load_from_disk(&cache_path, config_hash)
            .unwrap_or_else(|_| CacheEngine::with_path(cache_path, config_hash));
        cache.set_config_hash(config_hash);
        Some(cache)
    } else {
        None
    };

    enum ProcessedFile {
        Cached {
            entry: archon_core::cache::CachedFileEntry,
            suppressions: archon_core::rules::SuppressionTable,
        },
        Parsed {
            rel_path: String,
            entities: Vec<archon_core::types::EntityNode>,
            deps_for_builder: Vec<(
                String,
                archon_core::types::DependencyKind,
                Option<archon_core::types::Span>,
            )>,
            deps_for_cache: Vec<(archon_core::types::DependencyEdge, String)>,
            suppressions: archon_core::rules::SuppressionTable,
            content_hash: u64,
            size: u64,
            timestamp: u64,
        },
        Skipped,
    }

    // Pre-initialize language resolvers once for the workspace root to eliminate redundant disk I/O
    let ts_resolver = archon_parser::resolver::TypeScriptResolver::new(root);
    let py_resolver = archon_parser::resolver::PythonResolver::new(root);
    let go_resolver = archon_parser::resolver::GoResolver::new(root);
    let rs_resolver = archon_parser::resolver::RustResolver::new(root);

    // Parallel multi-file parsing and dependency extraction across CPU cores
    let processed_results: Vec<ProcessedFile> = files
        .par_iter()
        .map(|file| {
            // Memory-mapped buffer for large source files (>64KB), heap string for small files
            let buffer = match FileBuffer::open(&file.abs_path) {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!(
                        "Skipping unreadable file '{}': {}",
                        file.abs_path.display(),
                        e
                    );
                    return ProcessedFile::Skipped;
                }
            };

            let content = match buffer.as_str() {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(
                        "Skipping non-UTF8 file '{}': {}",
                        file.abs_path.display(),
                        e
                    );
                    return ProcessedFile::Skipped;
                }
            };

            // Parse file suppressions in parallel only if comment pragma is present
            let mut suppressions =
                archon_core::rules::SuppressionTable::new(config.require_ignore_reason);
            if content.contains("archon-ignore") {
                suppressions.parse_file(&file.rel_path, content);
            }

            let content_hash = compute_content_hash(buffer.as_bytes());

            // Check incremental cache hit
            if let Some(ref cache) = cache_engine {
                if cache.is_fresh(&file.rel_path, content_hash) {
                    if let Some(entry) = cache.get_entry(&file.rel_path) {
                        return ProcessedFile::Cached {
                            entry: entry.clone(),
                            suppressions,
                        };
                    }
                }
            }

            // Parse AST using polyglot Tree-Sitter parsers
            let parse_result = match parse_source_by_extension(&file.rel_path, content) {
                Ok(pr) => pr,
                Err(e) => {
                    tracing::warn!("Parsing warning in '{}': {}", file.rel_path, e);
                    return ProcessedFile::Skipped;
                }
            };

            // Select resolver based on file extension
            let resolver: &dyn archon_parser::resolver::PathResolver = match file.extension.as_str()
            {
                "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => &ts_resolver,
                "py" | "pyi" => &py_resolver,
                "go" => &go_resolver,
                "rs" => &rs_resolver,
                _ => &ts_resolver,
            };

            let mut deps_for_builder = Vec::with_capacity(parse_result.dependencies.len());
            let mut deps_for_cache = Vec::with_capacity(parse_result.dependencies.len());

            for dep in &parse_result.dependencies {
                let resolved_target = match resolver.resolve(&file.abs_path, &dep.target) {
                    Ok(resolved) => match resolved.target {
                        ResolvedTarget::File(p) | ResolvedTarget::Directory(p) => {
                            if let Ok(rel) = p.strip_prefix(root) {
                                rel.to_string_lossy().replace('\\', "/")
                            } else {
                                p.to_string_lossy().replace('\\', "/")
                            }
                        }
                        ResolvedTarget::External(pkg) => pkg,
                    },
                    Err(_) => dep.target.clone(),
                };

                deps_for_builder.push((resolved_target.clone(), dep.kind, Some(dep.span)));
                deps_for_cache.push((dep.edge.clone(), resolved_target));
            }

            let metadata = std::fs::metadata(&file.abs_path).ok();
            let size = metadata
                .as_ref()
                .map(|m| m.len())
                .unwrap_or(buffer.len() as u64);
            let timestamp = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            ProcessedFile::Parsed {
                rel_path: file.rel_path.clone(),
                entities: parse_result.entities,
                deps_for_builder,
                deps_for_cache,
                suppressions,
                content_hash,
                size,
                timestamp,
            }
        })
        .collect();

    // Estimate capacity to eliminate vector reallocations during graph construction
    let mut total_nodes = files.len();
    let mut total_edges = 0;
    for item in &processed_results {
        match item {
            ProcessedFile::Cached { entry, .. } => {
                total_nodes += entry.entities.len();
                total_edges += entry.dependencies.len();
            }
            ProcessedFile::Parsed {
                entities,
                deps_for_builder,
                ..
            } => {
                total_nodes += entities.len();
                total_edges += deps_for_builder.len();
            }
            ProcessedFile::Skipped => {}
        }
    }

    let mut builder = CodeGraphBuilder::with_capacity(total_nodes, total_edges);

    // Aggregate extracted IR entities and suppressions into CodeGraph and RuleEngine
    for item in processed_results {
        match item {
            ProcessedFile::Cached {
                entry,
                suppressions,
            } => {
                if !suppressions.is_empty() {
                    engine.register_suppressions(suppressions);
                }
                if let Some(ref mut cache) = cache_engine {
                    cache.record_hit();
                }
                let _ = builder.ingest_cached_entry(&entry, None);
            }
            ProcessedFile::Parsed {
                rel_path,
                entities,
                deps_for_builder,
                deps_for_cache,
                suppressions,
                content_hash,
                size,
                timestamp,
            } => {
                if !suppressions.is_empty() {
                    engine.register_suppressions(suppressions);
                }
                if let Some(ref mut cache) = cache_engine {
                    cache.record_miss();
                    cache.insert(
                        &rel_path,
                        content_hash,
                        entities.clone(),
                        deps_for_cache,
                        size,
                        timestamp,
                    );
                }
                builder
                    .ingest_file(&rel_path, &entities, &deps_for_builder, None)
                    .with_context(|| format!("Failed to ingest '{rel_path}' into graph"))?;
            }
            ProcessedFile::Skipped => {}
        }
    }

    let cache_stats = if let Some(ref cache) = cache_engine {
        let stats = cache.stats();
        let _ = cache.save_to_disk();
        Some(stats)
    } else {
        None
    };

    let mut graph = builder.build();
    engine.assign_layers(&mut graph);

    let discovered_files = files.into_iter().map(|f| f.rel_path).collect();

    Ok(ScanResult {
        graph,
        engine,
        discovered_files,
        cache_stats,
    })
}
