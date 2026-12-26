//! Server state management, in-memory document buffers, and background graph updates.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use archon_core::cache::{
    compute_config_hash, compute_content_hash, CacheEngine, DEFAULT_CACHE_PATH,
};
use archon_core::config::{find_config_file, from_file, ArchonConfig};
use archon_core::graph::{CodeGraph, CodeGraphBuilder};
use archon_core::rules::RuleEngine;
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};
use archon_parser::resolver::{ResolvedTarget, ResolverFactory};
use globset::{Glob, GlobSet, GlobSetBuilder};
use tower_lsp::lsp_types::{
    FileChangeType, FileEvent, Position, Range, TextDocumentContentChangeEvent, Url,
};

/// In-memory buffer for an open document.
#[derive(Debug, Clone)]
pub struct DocumentBuffer {
    /// Document LSP URI.
    pub uri: Url,
    /// Absolute filesystem path.
    pub path: PathBuf,
    /// Normalized relative path from workspace root.
    pub rel_path: String,
    /// Language identifier reported by the LSP client (e.g. "typescript", "rust").
    pub language_id: String,
    /// Monotonically increasing document version.
    pub version: i32,
    /// Current in-memory content of the document.
    pub text: String,
    /// Whether this document has unparsed dirty changes.
    pub is_dirty: bool,
    /// Document version that was last successfully parsed into the graph.
    pub last_parsed_version: Option<i32>,
}

impl DocumentBuffer {
    /// Creates a new document buffer.
    pub fn new(
        uri: Url,
        path: PathBuf,
        rel_path: String,
        language_id: String,
        version: i32,
        text: String,
    ) -> Self {
        Self {
            uri,
            path,
            rel_path,
            language_id,
            version,
            text,
            is_dirty: true,
            last_parsed_version: None,
        }
    }
}

/// Snapshot of `ServerState` inputs required to run a workspace scan off-lock.
#[derive(Debug)]
pub struct WorkspaceScanSnapshot {
    /// Workspace root directory.
    pub root: PathBuf,
    /// Existing loaded configuration, if any.
    pub config: Option<ArchonConfig>,
    /// Open in-memory document contents keyed by relative path.
    pub open_docs: HashMap<String, String>,
    /// Open document versions keyed by relative path at snapshot time.
    pub open_doc_versions: HashMap<String, i32>,
    /// Existing cache engine moved out for reuse during scan.
    pub cache: Option<CacheEngine>,
}

/// Output produced by an off-lock workspace scan.
#[derive(Debug)]
pub struct WorkspaceScanOutput {
    /// Effective configuration used for the scan.
    pub config: ArchonConfig,
    /// Rebuilt architectural dependency graph.
    pub graph: CodeGraph,
    /// Rule engine populated with file suppressions.
    pub engine: RuleEngine,
    /// Updated cache engine.
    pub cache: Option<CacheEngine>,
    /// Discovered workspace source files (relative paths).
    pub discovered_files: HashSet<String>,
    /// Open document versions reflected in this scan.
    pub snapshot_doc_versions: HashMap<String, i32>,
}

/// Global server state managing open documents, active configuration, code graph, and rules.
#[derive(Debug)]
pub struct ServerState {
    /// Workspace root directory path.
    pub workspace_root: Option<PathBuf>,
    /// Open document buffers keyed by their LSP URI.
    pub documents: HashMap<Url, DocumentBuffer>,
    /// Active Archon architectural configuration.
    pub config: Option<ArchonConfig>,
    /// Directed architectural dependency graph.
    pub graph: CodeGraph,
    /// Active architectural boundary and public API rule engine.
    pub engine: Option<RuleEngine>,
    /// Incremental AST and graph cache engine.
    pub cache: Option<CacheEngine>,
    /// Set of discovered workspace source files (relative paths).
    pub discovered_files: HashSet<String>,
    /// Whether initial workspace scan has completed.
    pub scan_completed: bool,
    /// Whether the server has received a shutdown request.
    pub is_shutdown: bool,
}

impl Default for ServerState {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerState {
    /// Creates a new, empty server state.
    pub fn new() -> Self {
        Self {
            workspace_root: None,
            documents: HashMap::new(),
            config: None,
            graph: CodeGraph::new(),
            engine: None,
            cache: None,
            discovered_files: HashSet::new(),
            scan_completed: false,
            is_shutdown: false,
        }
    }

    /// Creates a server state configured with a specific workspace root.
    pub fn with_workspace_root(root: PathBuf) -> Self {
        let mut state = Self::new();
        state.set_workspace_root(root);
        state
    }

    /// Sets the workspace root directory.
    pub fn set_workspace_root(&mut self, root: PathBuf) {
        self.workspace_root = Some(root);
    }

    /// Converts an LSP URI to an absolute path and relative path for this workspace.
    pub fn resolve_uri_paths(&self, uri: &Url) -> (PathBuf, String) {
        let path = url_to_path(uri).unwrap_or_else(|| PathBuf::from(uri.path()));
        let rel_path = path_to_rel_path(&path, self.workspace_root.as_deref());
        (path, rel_path)
    }

    /// Loads active `ArchonConfig` from the workspace or default fallback.
    ///
    /// Returns `Ok(ArchonConfig::default())` when no config file exists, and returns `Err`
    /// if a discovered config file fails to parse or validate.
    pub fn load_config(&mut self) -> Result<ArchonConfig> {
        let config = if let Some(ref root) = self.workspace_root {
            load_config_from_root(root)?
        } else {
            ArchonConfig::default()
        };

        let engine = RuleEngine::new(config.clone())
            .map_err(|e| anyhow::anyhow!("Failed to initialize rule engine: {e}"))?;

        if !self.graph.is_empty() {
            engine.assign_layers(&mut self.graph);
        }

        if let Some(ref root) = self.workspace_root {
            if let Ok(config_hash) = compute_config_hash(&config) {
                let cache_path = root.join(DEFAULT_CACHE_PATH);
                let cache = CacheEngine::load_from_disk(&cache_path, config_hash)
                    .unwrap_or_else(|_| CacheEngine::with_path(cache_path, config_hash));
                self.cache = Some(cache);
            }
        }

        self.config = Some(config.clone());
        self.engine = Some(engine);
        Ok(config)
    }

    /// Captures a snapshot of state inputs so a workspace scan can run off-lock.
    pub fn scan_snapshot(&mut self) -> Option<WorkspaceScanSnapshot> {
        let root = self.workspace_root.clone()?;
        let mut open_docs = HashMap::with_capacity(self.documents.len());
        let mut open_doc_versions = HashMap::with_capacity(self.documents.len());
        for buf in self.documents.values() {
            open_docs.insert(buf.rel_path.clone(), buf.text.clone());
            open_doc_versions.insert(buf.rel_path.clone(), buf.version);
        }
        Some(WorkspaceScanSnapshot {
            root,
            config: self.config.clone(),
            open_docs,
            open_doc_versions,
            cache: self.cache.take(),
        })
    }

    /// Executes a workspace scan using the provided snapshot without holding any state lock.
    pub fn perform_workspace_scan(snapshot: WorkspaceScanSnapshot) -> Result<WorkspaceScanOutput> {
        let root = snapshot.root;
        let config = match snapshot.config {
            Some(c) => c,
            None => load_config_from_root(&root)?,
        };

        let files = discover_source_files(&root, &config.ignore)?;

        let mut engine = RuleEngine::new(config.clone())
            .map_err(|e| anyhow::anyhow!("Failed to initialize rule engine: {e}"))?;

        let mut builder = CodeGraphBuilder::new();

        let mut cache_engine = snapshot.cache.or_else(|| {
            compute_config_hash(&config).ok().map(|config_hash| {
                let cache_path = root.join(DEFAULT_CACHE_PATH);
                CacheEngine::load_from_disk(&cache_path, config_hash)
                    .unwrap_or_else(|_| CacheEngine::with_path(cache_path, config_hash))
            })
        });

        let ts_parser = TypeScriptParser::new();
        let py_parser = PythonParser::new();
        let go_parser = GoParser::new();
        let rs_parser = RustParser::new();

        let mut discovered = HashSet::with_capacity(files.len());

        for file in &files {
            discovered.insert(file.rel_path.clone());

            // If document is open in memory, prioritize its in-memory buffer
            let open_text = snapshot.open_docs.get(&file.rel_path);
            let content = if let Some(buf_text) = open_text {
                buf_text.clone()
            } else {
                match std::fs::read_to_string(&file.abs_path) {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::warn!(
                            "Skipping unreadable file '{}': {}",
                            file.abs_path.display(),
                            e
                        );
                        continue;
                    }
                }
            };

            // Ingest inline suppressions
            engine.replace_file_suppressions(&file.rel_path, &content);

            let content_hash = compute_content_hash(content.as_bytes());

            // Check cache hit if not open in memory
            let is_open = open_text.is_some();
            let mut cache_hit = false;
            if !is_open {
                if let Some(ref mut cache) = cache_engine {
                    if let Some(entry) = cache.get_if_fresh(&file.rel_path, content_hash) {
                        let _ = builder.ingest_cached_entry(entry, None);
                        cache_hit = true;
                    }
                }
            }

            if cache_hit {
                continue;
            }

            // Parse AST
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

            let resolver = ResolverFactory::for_file(&file.abs_path, &root).ok();
            let mut deps_for_builder = Vec::with_capacity(parse_result.dependencies.len());
            let mut deps_for_cache = Vec::with_capacity(parse_result.dependencies.len());

            for dep in &parse_result.dependencies {
                let resolved_target = if let Some(ref res) = resolver {
                    match res.resolve(&file.abs_path, &dep.target) {
                        Ok(resolved) => match resolved.target {
                            ResolvedTarget::File(p) | ResolvedTarget::Directory(p) => {
                                if let Ok(rel) = p.strip_prefix(&root) {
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

        if let Some(ref cache) = cache_engine {
            let _ = cache.save_to_disk();
        }

        let mut graph = builder.build();
        engine.assign_layers(&mut graph);

        Ok(WorkspaceScanOutput {
            config,
            graph,
            engine,
            cache: cache_engine,
            discovered_files: discovered,
            snapshot_doc_versions: snapshot.open_doc_versions,
        })
    }

    /// Swaps the output of an off-lock workspace scan into this state and replays any
    /// open documents that were opened or updated while the scan was running.
    pub fn apply_scan_output(&mut self, output: WorkspaceScanOutput) {
        self.config = Some(output.config);
        self.graph = output.graph;
        self.engine = Some(output.engine);
        self.cache = output.cache;
        self.discovered_files = output.discovered_files;
        self.scan_completed = true;

        let stale_uris: Vec<Url> = self
            .documents
            .values()
            .filter(|buf| output.snapshot_doc_versions.get(&buf.rel_path) != Some(&buf.version))
            .map(|buf| buf.uri.clone())
            .collect();

        for uri in stale_uris {
            if let Err(e) = self.parse_document_internal(&uri) {
                tracing::warn!("Failed to replay open document '{}' after scan: {}", uri, e);
            }
        }
    }

    /// Performs a full workspace scan over source files, populating the `CodeGraph` and `RuleEngine`.
    pub fn scan_workspace(&mut self) -> Result<()> {
        let Some(snapshot) = self.scan_snapshot() else {
            self.scan_completed = true;
            return Ok(());
        };
        let output = Self::perform_workspace_scan(snapshot)?;
        self.apply_scan_output(output);
        Ok(())
    }

    /// Opens a document and stores it in the active in-memory document buffers,
    /// re-parsing and updating the `CodeGraph`.
    pub fn open_document(
        &mut self,
        uri: Url,
        version: i32,
        language_id: String,
        text: String,
    ) -> Result<()> {
        let (path, rel_path) = self.resolve_uri_paths(&uri);
        let mut buffer =
            DocumentBuffer::new(uri.clone(), path, rel_path, language_id, version, text);
        buffer.is_dirty = false;
        buffer.last_parsed_version = Some(version);

        self.documents.insert(uri.clone(), buffer);
        self.parse_document_internal(&uri)
    }

    /// Updates the in-memory content of an open document buffer, marking it dirty.
    pub fn update_document_content(
        &mut self,
        uri: &Url,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
    ) -> Result<()> {
        let buffer = self
            .documents
            .get_mut(uri)
            .ok_or_else(|| anyhow::anyhow!("Document not open: {uri}"))?;

        apply_content_changes(&mut buffer.text, &changes);
        buffer.version = version;
        buffer.is_dirty = true;

        Ok(())
    }

    /// Parses a dirty document buffer and updates the `CodeGraph` and `RuleEngine`.
    pub fn parse_document(&mut self, uri: &Url) -> Result<()> {
        self.parse_document_internal(uri)
    }

    fn parse_document_internal(&mut self, uri: &Url) -> Result<()> {
        let buffer = match self.documents.get(uri) {
            Some(b) => b.clone(),
            None => return Ok(()),
        };

        if self.engine.is_none() {
            let _ = self.load_config();
        }

        let parse_result =
            match parse_source(&buffer.rel_path, &buffer.text, Some(&buffer.language_id)) {
                Ok(pr) => pr,
                Err(e) => {
                    tracing::warn!("Parsing error in '{}': {}", buffer.rel_path, e);
                    return Ok(());
                }
            };

        // Capture existing incoming edges to this file so dependencies from other files are preserved
        let incoming_edges: Vec<(String, archon_core::graph::GraphEdge)> = self
            .graph
            .incoming_dependents(&buffer.rel_path)
            .into_iter()
            .map(|(node, edge)| (node.id.clone(), edge.clone()))
            .collect();

        // Remove old file subgraph from CodeGraph
        self.graph.remove_file_subgraph(&buffer.rel_path);

        // Resolve dependencies
        let resolver = self
            .workspace_root
            .as_ref()
            .and_then(|root| ResolverFactory::for_file(&buffer.path, root).ok());

        let mut deps_for_builder = Vec::with_capacity(parse_result.dependencies.len());
        for dep in &parse_result.dependencies {
            let resolved_target = if let (Some(ref res), Some(ref root)) =
                (&resolver, self.workspace_root.as_ref())
            {
                match res.resolve(&buffer.path, &dep.target) {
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
                }
            } else {
                dep.target.clone()
            };

            deps_for_builder.push((resolved_target, dep.kind, Some(dep.span)));
        }

        // Re-ingest file into CodeGraph
        let mut builder = CodeGraphBuilder::with_graph(std::mem::take(&mut self.graph));

        for (target, _, _) in &deps_for_builder {
            let ext = Path::new(target)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if is_supported_extension(&ext) {
                builder.add_file(target, None);
            }
        }

        builder
            .ingest_file(
                &buffer.rel_path,
                &parse_result.entities,
                &deps_for_builder,
                None,
            )
            .with_context(|| format!("Failed to ingest '{}' into graph", buffer.rel_path))?;

        // Restore incoming edges from other files
        for (source_id, edge) in incoming_edges {
            if source_id != buffer.rel_path {
                let _ = builder.add_dependency(&source_id, &buffer.rel_path, edge);
            }
        }

        self.graph = builder.build();

        // Update rule engine suppressions and re-assign layers
        if let Some(ref mut engine) = self.engine {
            engine.replace_file_suppressions(&buffer.rel_path, &buffer.text);
            engine.assign_layers(&mut self.graph);
        }

        // Mark buffer clean
        if let Some(buf) = self.documents.get_mut(uri) {
            buf.is_dirty = false;
            buf.last_parsed_version = Some(buf.version);
        }

        Ok(())
    }

    /// Closes an open document buffer, reverting the in-memory graph to the disk version.
    pub fn close_document(&mut self, uri: &Url) -> Result<()> {
        let removed = self.documents.remove(uri);

        if let Some(buf) = removed {
            // Revert document to disk version if file exists
            if buf.path.exists() {
                if let Ok(content) = std::fs::read_to_string(&buf.path) {
                    if let Ok(pr) = parse_source(&buf.rel_path, &content, Some(&buf.language_id)) {
                        self.graph.remove_file_subgraph(&buf.rel_path);

                        let resolver = self
                            .workspace_root
                            .as_ref()
                            .and_then(|root| ResolverFactory::for_file(&buf.path, root).ok());

                        let mut deps = Vec::with_capacity(pr.dependencies.len());
                        for dep in &pr.dependencies {
                            let target = if let (Some(ref res), Some(ref root)) =
                                (&resolver, self.workspace_root.as_ref())
                            {
                                match res.resolve(&buf.path, &dep.target) {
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
                                }
                            } else {
                                dep.target.clone()
                            };
                            deps.push((target, dep.kind, Some(dep.span)));
                        }

                        let mut builder =
                            CodeGraphBuilder::with_graph(std::mem::take(&mut self.graph));

                        for (target, _, _) in &deps {
                            let ext = Path::new(target)
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_lowercase();
                            if is_supported_extension(&ext) {
                                builder.add_file(target, None);
                            }
                        }

                        let _ = builder.ingest_file(&buf.rel_path, &pr.entities, &deps, None);
                        self.graph = builder.build();

                        if let Some(ref mut engine) = self.engine {
                            engine.replace_file_suppressions(&buf.rel_path, &content);
                            engine.assign_layers(&mut self.graph);
                        }
                    }
                }
            } else {
                // If file no longer exists, remove from graph and suppressions
                self.graph.remove_file_subgraph(&buf.rel_path);
                if let Some(ref mut engine) = self.engine {
                    engine.remove_file_suppressions(&buf.rel_path);
                    engine.assign_layers(&mut self.graph);
                }
            }
        }

        Ok(())
    }

    /// Handles file system events for watched workspace files.
    pub fn handle_watched_files_change(&mut self, changes: Vec<FileEvent>) -> Result<()> {
        let mut config_changed = false;

        for event in changes {
            let (path, rel_path) = self.resolve_uri_paths(&event.uri);
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();

            if file_name.starts_with("archon.config.") {
                config_changed = true;
                continue;
            }

            match event.typ {
                FileChangeType::DELETED => {
                    self.graph.remove_file_subgraph(&rel_path);
                    self.discovered_files.remove(&rel_path);
                    if let Some(ref mut engine) = self.engine {
                        engine.remove_file_suppressions(&rel_path);
                    }
                }
                FileChangeType::CREATED | FileChangeType::CHANGED
                    if !self.documents.contains_key(&event.uri) && path.exists() =>
                {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        if let Ok(pr) = parse_source(&rel_path, &content, None) {
                            self.graph.remove_file_subgraph(&rel_path);

                            let resolver = self
                                .workspace_root
                                .as_ref()
                                .and_then(|root| ResolverFactory::for_file(&path, root).ok());

                            let mut deps = Vec::with_capacity(pr.dependencies.len());
                            for dep in &pr.dependencies {
                                let target = if let (Some(ref res), Some(ref root)) =
                                    (&resolver, self.workspace_root.as_ref())
                                {
                                    match res.resolve(&path, &dep.target) {
                                        Ok(resolved) => match resolved.target {
                                            ResolvedTarget::File(p)
                                            | ResolvedTarget::Directory(p) => {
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
                                deps.push((target, dep.kind, Some(dep.span)));
                            }

                            let mut builder =
                                CodeGraphBuilder::with_graph(std::mem::take(&mut self.graph));
                            let _ = builder.ingest_file(&rel_path, &pr.entities, &deps, None);
                            self.graph = builder.build();

                            if let Some(ref mut engine) = self.engine {
                                engine.replace_file_suppressions(&rel_path, &content);
                                engine.assign_layers(&mut self.graph);
                            }
                            self.discovered_files.insert(rel_path);
                        }
                    }
                }
                _ => {}
            }
        }

        if config_changed {
            self.load_config()?;
            self.scan_workspace()?;
        }

        Ok(())
    }

    /// Handles LSP server shutdown request.
    pub fn shutdown(&mut self) {
        self.is_shutdown = true;
        if let Some(ref cache) = self.cache {
            let _ = cache.save_to_disk();
        }
    }

    /// Returns a document buffer by URI, if open.
    pub fn get_document(&self, uri: &Url) -> Option<&DocumentBuffer> {
        self.documents.get(uri)
    }

    /// Returns a mutable document buffer by URI, if open.
    pub fn get_document_mut(&mut self, uri: &Url) -> Option<&mut DocumentBuffer> {
        self.documents.get_mut(uri)
    }

    /// Finds an open document buffer by relative path.
    pub fn get_document_by_rel_path(&self, rel_path: &str) -> Option<&DocumentBuffer> {
        self.documents.values().find(|b| b.rel_path == rel_path)
    }

    /// Evaluates all active architectural violations and circular dependencies across the graph.
    pub fn evaluate_violations(&mut self) -> Vec<archon_core::rules::violation::Violation> {
        if self.engine.is_none() {
            let _ = self.load_config();
        }
        let Some(ref engine) = self.engine else {
            return Vec::new();
        };

        let mut violations = engine.evaluate(&self.graph);
        let cycles_enabled = self
            .config
            .as_ref()
            .map(|c| c.cycles.enabled)
            .unwrap_or(true);

        if cycles_enabled {
            violations.extend(engine.check_cycle_violations(&self.graph));
        }
        violations
    }

    /// Evaluates all active architectural violations across the graph without mutating state.
    pub fn evaluate_violations_ref(&self) -> Vec<archon_core::rules::violation::Violation> {
        let Some(ref engine) = self.engine else {
            return Vec::new();
        };

        let mut violations = engine.evaluate(&self.graph);
        let cycles_enabled = self
            .config
            .as_ref()
            .map(|c| c.cycles.enabled)
            .unwrap_or(true);

        if cycles_enabled {
            violations.extend(engine.check_cycle_violations(&self.graph));
        }
        violations
    }
}

/// Applies LSP text document content changes to a document buffer string.
pub fn apply_content_changes(text: &mut String, changes: &[TextDocumentContentChangeEvent]) {
    for change in changes {
        if let Some(range) = change.range {
            let (start, end) = range_to_byte_offsets(text, range);
            if start <= end && end <= text.len() {
                text.replace_range(start..end, &change.text);
            } else {
                *text = change.text.clone();
            }
        } else {
            *text = change.text.clone();
        }
    }
}

/// Converts an LSP `Range` into start and end byte offsets within `text`.
pub fn range_to_byte_offsets(text: &str, range: Range) -> (usize, usize) {
    let start = position_to_byte_offset(text, range.start);
    let end = position_to_byte_offset(text, range.end);
    (start, end.max(start))
}

/// Converts a 0-based LSP `Position` to a byte offset within `text`.
pub fn position_to_byte_offset(text: &str, position: Position) -> usize {
    let mut current_offset = 0;

    for (current_line, line) in text.split_inclusive('\n').enumerate() {
        if current_line as u32 == position.line {
            let mut char_count = 0;
            for (idx, ch) in line.char_indices() {
                if char_count >= position.character {
                    return current_offset + idx;
                }
                char_count += ch.len_utf16() as u32;
            }
            return current_offset + line.len();
        }
        current_offset += line.len();
    }

    text.len()
}

/// Discovered source code file metadata.
#[derive(Debug, Clone)]
pub struct DiscoveredFile {
    /// Absolute path on disk.
    pub abs_path: PathBuf,
    /// Normalized forward-slash relative path from the project root.
    pub rel_path: String,
    /// Lowercase file extension.
    pub extension: String,
}

/// Discovers polyglot source files in `root` respecting ignore patterns.
pub fn discover_source_files(
    root: &Path,
    ignore_patterns: &[String],
) -> Result<Vec<DiscoveredFile>> {
    let mut files = Vec::new();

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
            let rel_path = root
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| root.to_string_lossy().replace('\\', "/"));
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

        if file_name.starts_with('.') && file_name != "." {
            continue;
        }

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

/// Parses polyglot source code using the appropriate Tree-Sitter parser.
pub fn parse_source(
    rel_path: &str,
    content: &str,
    language_id: Option<&str>,
) -> Result<archon_parser::languages::ParseResult> {
    let ext = Path::new(rel_path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => {
            let parser = TypeScriptParser::new();
            parser
                .parse(rel_path, content)
                .map_err(|e| anyhow::anyhow!("{e}"))
        }
        "py" | "pyi" => {
            let parser = PythonParser::new();
            parser
                .parse(rel_path, content)
                .map_err(|e| anyhow::anyhow!("{e}"))
        }
        "go" => {
            let parser = GoParser::new();
            parser
                .parse(rel_path, content)
                .map_err(|e| anyhow::anyhow!("{e}"))
        }
        "rs" => {
            let parser = RustParser::new();
            parser
                .parse(rel_path, content)
                .map_err(|e| anyhow::anyhow!("{e}"))
        }
        _ => {
            if let Some(lang) = language_id {
                match lang {
                    "typescript" | "typescriptreact" | "javascript" | "javascriptreact" => {
                        let parser = TypeScriptParser::new();
                        parser
                            .parse(rel_path, content)
                            .map_err(|e| anyhow::anyhow!("{e}"))
                    }
                    "python" => {
                        let parser = PythonParser::new();
                        parser
                            .parse(rel_path, content)
                            .map_err(|e| anyhow::anyhow!("{e}"))
                    }
                    "go" => {
                        let parser = GoParser::new();
                        parser
                            .parse(rel_path, content)
                            .map_err(|e| anyhow::anyhow!("{e}"))
                    }
                    "rust" => {
                        let parser = RustParser::new();
                        parser
                            .parse(rel_path, content)
                            .map_err(|e| anyhow::anyhow!("{e}"))
                    }
                    _ => Err(anyhow::anyhow!("Unsupported language identifier: {lang}")),
                }
            } else {
                Err(anyhow::anyhow!("Unsupported file extension: {ext}"))
            }
        }
    }
}

/// Converts an LSP URI to a local filesystem `PathBuf`.
pub fn url_to_path(uri: &Url) -> Option<PathBuf> {
    if let Ok(p) = uri.to_file_path() {
        Some(p)
    } else {
        let path_str = uri.path().trim_start_matches('/');
        Some(PathBuf::from(path_str))
    }
}

/// Loads an `ArchonConfig` from `root`, returning `Ok(ArchonConfig::default())` when no
/// config file exists and returning an error if an existing config file fails to parse or validate.
fn load_config_from_root(root: &Path) -> Result<ArchonConfig> {
    if let Some(config_path) = find_config_file(root) {
        from_file(&config_path).map_err(|e| {
            anyhow::anyhow!(
                "Failed to load Archon config '{}': {e}",
                config_path.display()
            )
        })
    } else {
        Ok(ArchonConfig::default())
    }
}

/// Converts a filesystem path to a normalized relative path from `workspace_root`.
pub fn path_to_rel_path(path: &Path, workspace_root: Option<&Path>) -> String {
    if let Some(root) = workspace_root {
        if let Ok(rel) = path.strip_prefix(root) {
            return rel
                .to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches('/')
                .to_string();
        }
    }
    let s = path.to_string_lossy().replace('\\', "/");
    s.trim_start_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_apply_content_changes_full() {
        let mut text = "initial content".to_string();
        let changes = vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "new full content".to_string(),
        }];
        apply_content_changes(&mut text, &changes);
        assert_eq!(text, "new full content");
    }

    #[test]
    fn test_apply_content_changes_incremental() {
        let mut text = "hello world\nsecond line".to_string();
        let changes = vec![TextDocumentContentChangeEvent {
            range: Some(Range {
                start: Position {
                    line: 0,
                    character: 6,
                },
                end: Position {
                    line: 0,
                    character: 11,
                },
            }),
            range_length: None,
            text: "archon".to_string(),
        }];
        apply_content_changes(&mut text, &changes);
        assert_eq!(text, "hello archon\nsecond line");
    }

    #[test]
    fn test_document_lifecycle_in_state() {
        let mut state = ServerState::new();
        let uri = Url::parse("file:///workspace/src/domain.ts").unwrap();
        let content = "export class DomainEntity {}\n".to_string();

        // 1. Open
        state
            .open_document(uri.clone(), 1, "typescript".to_string(), content)
            .unwrap();
        assert!(state.documents.contains_key(&uri));
        assert!(!state.documents.get(&uri).unwrap().is_dirty);
        assert_eq!(state.documents.get(&uri).unwrap().version, 1);
        assert!(state.graph.contains_node("workspace/src/domain.ts"));

        // 2. Change
        let edit = vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "export class DomainEntity {}\nexport class AggregateRoot {}\n".to_string(),
        }];
        state.update_document_content(&uri, 2, edit).unwrap();
        assert!(state.documents.get(&uri).unwrap().is_dirty);
        assert_eq!(state.documents.get(&uri).unwrap().version, 2);

        // 3. Re-parse
        state.parse_document(&uri).unwrap();
        assert!(!state.documents.get(&uri).unwrap().is_dirty);
        assert_eq!(
            state.documents.get(&uri).unwrap().last_parsed_version,
            Some(2)
        );

        // 4. Close
        state.close_document(&uri).unwrap();
        assert!(!state.documents.contains_key(&uri));
    }
}
