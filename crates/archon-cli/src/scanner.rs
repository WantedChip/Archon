//! Polyglot source file scanner, resolver integration, and CodeGraph ingestion pipeline.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use archon_core::cache::{
    compute_config_hash, compute_content_hash, CacheEngine, CacheStats, DEFAULT_CACHE_PATH,
};
use archon_core::config::ArchonConfig;
use archon_core::graph::{CodeGraph, CodeGraphBuilder};
use archon_core::rules::RuleEngine;
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};
use archon_parser::resolver::{ResolvedTarget, ResolverFactory};
use globset::{Glob, GlobSet, GlobSetBuilder};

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

/// Discovers polyglot source files in `root` respecting ignore patterns.
pub fn discover_source_files(
    root: &Path,
    ignore_patterns: &[String],
) -> Result<Vec<DiscoveredFile>> {
    let mut files = Vec::new();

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
            files.push(DiscoveredFile {
                abs_path: root.to_path_buf(),
                rel_path,
                extension: ext,
            });
        }
        return Ok(files);
    }

    walk_dir_recursive(root, root, &ignore_set, &mut files)?;
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(files)
}

fn walk_dir_recursive(
    dir: &Path,
    root: &Path,
    ignore_set: &Option<GlobSet>,
    results: &mut Vec<DiscoveredFile>,
) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");

        // Skip hidden files/directories except "." root
        if file_name.starts_with('.') && file_name != "." {
            continue;
        }

        // Standard ignore directories
        if path.is_dir() {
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
                continue;
            }

            let rel = path.strip_prefix(root).unwrap_or(&path);
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if let Some(set) = ignore_set {
                if set.is_match(&rel_str) || set.is_match(format!("{}/", rel_str)) {
                    continue;
                }
            }

            walk_dir_recursive(&path, root, ignore_set, results)?;
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();

            if is_supported_extension(&ext) {
                let rel = path.strip_prefix(root).unwrap_or(&path);
                let rel_str = rel.to_string_lossy().replace('\\', "/");

                if let Some(set) = ignore_set {
                    if set.is_match(&rel_str) {
                        continue;
                    }
                }

                results.push(DiscoveredFile {
                    abs_path: path,
                    rel_path: rel_str,
                    extension: ext,
                });
            }
        }
    }

    Ok(())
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

    let mut builder = CodeGraphBuilder::new();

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

    let ts_parser = TypeScriptParser::new();
    let py_parser = PythonParser::new();
    let go_parser = GoParser::new();
    let rs_parser = RustParser::new();

    for file in &files {
        let content = match std::fs::read_to_string(&file.abs_path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(
                    "Skipping unreadable file '{}': {}",
                    file.abs_path.display(),
                    e
                );
                continue;
            }
        };

        // Always parse suppressions from file content
        engine.parse_file_suppressions(&file.rel_path, &content);

        let content_hash = compute_content_hash(content.as_bytes());

        // Check incremental cache hit
        let mut cache_hit = false;
        if let Some(ref mut cache) = cache_engine {
            if let Some(entry) = cache.get_if_fresh(&file.rel_path, content_hash) {
                let _ = builder.ingest_cached_entry(entry, None);
                cache_hit = true;
            }
        }

        if cache_hit {
            continue;
        }

        // Parse file using appropriate AST parser
        let parse_result = match file.extension.as_str() {
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => {
                ts_parser.parse(&file.rel_path, &content)
            }
            "py" | "pyi" => py_parser.parse(&file.rel_path, &content),
            "go" => go_parser.parse(&file.rel_path, &content),
            "rs" => rs_parser.parse(&file.rel_path, &content),
            _ => continue,
        };

        let parse_result = match parse_result {
            Ok(pr) => pr,
            Err(e) => {
                tracing::warn!("Parsing warning in '{}': {}", file.rel_path, e);
                continue;
            }
        };

        // Resolve import targets to normalized workspace paths
        let resolver = ResolverFactory::for_file(&file.abs_path, root).ok();
        let mut deps_for_builder = Vec::with_capacity(parse_result.dependencies.len());
        let mut deps_for_cache = Vec::with_capacity(parse_result.dependencies.len());

        for dep in &parse_result.dependencies {
            let resolved_target = if let Some(ref res) = resolver {
                match res.resolve(&file.abs_path, &dep.target) {
                    Ok(resolved) => match resolved.target {
                        ResolvedTarget::File(p) => {
                            if let Ok(rel) = p.strip_prefix(root) {
                                rel.to_string_lossy().replace('\\', "/")
                            } else {
                                p.to_string_lossy().replace('\\', "/")
                            }
                        }
                        ResolvedTarget::Directory(p) => {
                            if let Ok(rel) = p.strip_prefix(root) {
                                rel.to_string_lossy().replace('\\', "/")
                            } else {
                                p.to_string_lossy().replace('\\', "/")
                            }
                        }
                        ResolvedTarget::External(pkg) => pkg,
                    },
                    Err(_) => dep.target.clone(),
                }
            } else {
                dep.target.clone()
            };

            deps_for_builder.push((resolved_target.clone(), dep.kind, Some(dep.span)));
            deps_for_cache.push((dep.edge.clone(), resolved_target));
        }

        builder
            .ingest_file(
                &file.rel_path,
                &parse_result.entities,
                &deps_for_builder,
                None,
            )
            .with_context(|| format!("Failed to ingest '{}' into graph", file.rel_path))?;

        if let Some(ref mut cache) = cache_engine {
            let metadata = std::fs::metadata(&file.abs_path).ok();
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let timestamp = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            cache.insert(
                &file.rel_path,
                content_hash,
                parse_result.entities,
                deps_for_cache,
                size,
                timestamp,
            );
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
