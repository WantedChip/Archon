//! Public API and facade visibility enforcement engine for Archon.
//!
//! Provides [`PublicApiChecker`] and [`PublicApiEvaluator`] for enforcing:
//! - Layer facade entry point boundaries ([`crate::config::LayerDefinition::facade`]).
//! - Global public API entry points ([`crate::config::PublicApiConfig::entry_points`]).
//! - Conventional internal package boundaries (`/internal/` directories in Go, TS, Rust).
//! - Python `__all__` export lists and private module (`_*.py`) isolation.
//! - Symbol-level visibility tiers ([`crate::types::entity::Visibility`]).

use std::collections::{HashMap, HashSet};

use globset::{Glob, GlobSet, GlobSetBuilder};
use petgraph::visit::{EdgeRef, IntoEdgeReferences, NodeIndexable};

use crate::config::{ArchonConfig, PublicApiConfig, RuleSeverity};
use crate::error::{ArchonError, Result};
use crate::graph::{CodeGraph, GraphNodeKind};
use crate::rules::boundary::{normalize_path, LayerMatcher};
use crate::rules::violation::PublicApiViolation;
use crate::types::entity::Visibility;

/// Reason codes for violation deduplication.
const REASON_LAYER_FACADE: usize = 1;
const REASON_ENTRY_POINT: usize = 2;
const REASON_INTERNAL_DIR: usize = 3;
const REASON_PY_PRIVATE_MOD: usize = 4;
const REASON_SYMBOL_VISIBILITY: usize = 5;

/// Deduplication key for public API violations:
/// `(source_node_idx, target_node_idx, line, column, reason_code)`
type DedupKey = (usize, usize, Option<usize>, Option<usize>, usize);

/// Extracts the logical package or module root directory from a normalized file path.
///
/// Handles monorepo conventions (`packages/<pkg>`, `crates/<crate>`, `libs/<lib>`,
/// `apps/<app>`, `pkg/<pkg>`, `modules/<mod>`), `src/<pkg>`, and top-level directory layouts.
pub fn extract_package_root(file_path: &str) -> Option<String> {
    let normalized = normalize_path(file_path);
    let parts: Vec<&str> = normalized.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }

    // Monorepo / multi-package root indicators
    if parts.len() >= 2 {
        let first = parts[0];
        if matches!(
            first,
            "packages" | "crates" | "libs" | "apps" | "pkg" | "modules" | "services" | "components"
        ) {
            return Some(format!("{}/{}", parts[0], parts[1]));
        }
        if first == "src" && parts.len() >= 3 {
            return Some(format!("{}/{}", parts[0], parts[1]));
        }
        if first != "src" {
            return Some(first.to_string());
        }
    }

    if parts.len() >= 2 {
        Some(parts[0].to_string())
    } else {
        None
    }
}

/// Extracts the enclosing package directory for a path containing `/internal/` or starting with `internal/`.
///
/// In Go, Rust, and polyglot conventions, any code under an `internal/` directory is private
/// to the directory tree rooted at the parent of that `internal/` directory.
pub fn get_internal_enclosing_dir(file_path: &str) -> Option<String> {
    let normalized = normalize_path(file_path);
    if let Some(idx) = normalized.find("/internal/") {
        Some(normalized[..idx].to_string())
    } else if normalized.starts_with("internal/") {
        Some(String::new())
    } else if normalized.ends_with("/internal") {
        let idx = normalized.rfind("/internal").unwrap();
        Some(normalized[..idx].to_string())
    } else if normalized == "internal" {
        Some(String::new())
    } else {
        None
    }
}

/// Returns true if a Python file is a private module (starts with `_` and not `__`).
pub fn is_python_private_module(file_path: &str) -> bool {
    let normalized = normalize_path(file_path);
    if !(normalized.ends_with(".py") || normalized.ends_with(".pyi")) {
        return false;
    }
    let filename = match normalized.rfind('/') {
        Some(pos) => &normalized[pos + 1..],
        None => &normalized,
    };
    filename.starts_with('_') && !filename.starts_with("__")
}

/// Returns true if an identifier is an unexported Go identifier (starts with lowercase alphabetic char).
pub fn is_go_unexported_identifier(file_path: &str, symbol: &str) -> bool {
    if !file_path.ends_with(".go") {
        return false;
    }
    if let Some(ch) = symbol.chars().next() {
        ch.is_alphabetic() && ch.is_lowercase()
    } else {
        false
    }
}

/// Information about a designated facade for an architectural layer.
#[derive(Debug, Clone)]
pub struct LayerFacadeInfo {
    /// Name of the architectural layer.
    pub layer_name: String,
    /// Original facade pattern string (e.g. "src/domain/index.ts").
    pub facade_pattern: String,
    /// Normalized facade pattern for exact string comparison.
    pub normalized_pattern: String,
    /// Compiled glob set matching facade files.
    pub glob_set: GlobSet,
}

impl LayerFacadeInfo {
    /// Compiles a new `LayerFacadeInfo` for a layer.
    pub fn new(layer_name: impl Into<String>, facade_pattern: impl Into<String>) -> Result<Self> {
        let name = layer_name.into();
        let pattern = facade_pattern.into();
        let normalized = normalize_path(&pattern);

        let mut builder = GlobSetBuilder::new();
        let glob = Glob::new(&normalized).map_err(|e| {
            ArchonError::ConfigError(format!(
                "Invalid facade pattern '{}' in layer '{}': {}",
                pattern, name, e
            ))
        })?;
        builder.add(glob);
        let glob_set = builder.build().map_err(|e| {
            ArchonError::ConfigError(format!(
                "Failed to build GlobSet for facade in layer '{}': {}",
                name, e
            ))
        })?;

        Ok(Self {
            layer_name: name,
            facade_pattern: pattern,
            normalized_pattern: normalized,
            glob_set,
        })
    }

    /// Checks if the given normalized file path matches this layer's facade.
    pub fn matches(&self, normalized_path: &str) -> bool {
        normalized_path == self.normalized_pattern
            || self.glob_set.is_match(normalized_path)
            || normalized_path.ends_with(&format!("/{}", self.normalized_pattern))
    }
}

/// Public API and facade visibility enforcement engine.
#[derive(Debug, Clone)]
pub struct PublicApiChecker {
    /// Configuration governing public API enforcement.
    config: PublicApiConfig,
    /// Registered layer facades indexed by layer ID.
    layer_facades: HashMap<usize, LayerFacadeInfo>,
    /// Registered layer facades indexed by layer name.
    layer_facades_by_name: HashMap<String, LayerFacadeInfo>,
    /// Compiled entry points glob set.
    entry_points_glob: Option<GlobSet>,
    /// Explicitly registered exported symbols per file/module path: file_path -> Set<symbol_name>.
    exported_symbols: HashMap<String, HashSet<String>>,
    /// Explicitly registered facade files: Set<file_path>.
    registered_facades: HashSet<String>,
}

/// Type alias for [`PublicApiChecker`].
pub type PublicApiEvaluator = PublicApiChecker;

impl PublicApiChecker {
    /// Constructs a new `PublicApiChecker` compiled from an `ArchonConfig`.
    pub fn new(config: &ArchonConfig) -> Result<Self> {
        let mut layer_facades = HashMap::new();
        let mut layer_facades_by_name = HashMap::new();

        for (idx, layer) in config.layers.iter().enumerate() {
            if let Some(ref facade) = layer.facade {
                let info = LayerFacadeInfo::new(&layer.name, facade)?;
                layer_facades.insert(idx, info.clone());
                layer_facades_by_name.insert(layer.name.clone(), info);
            }
        }

        let entry_points_glob = if !config.public_api.entry_points.is_empty() {
            let mut builder = GlobSetBuilder::new();
            for pattern in &config.public_api.entry_points {
                let normalized = normalize_path(pattern);
                let glob = Glob::new(&normalized).map_err(|e| {
                    ArchonError::ConfigError(format!(
                        "Invalid public API entry point pattern '{}': {}",
                        pattern, e
                    ))
                })?;
                builder.add(glob);
            }
            Some(builder.build().map_err(|e| {
                ArchonError::ConfigError(format!(
                    "Failed to build GlobSet for public API entry points: {}",
                    e
                ))
            })?)
        } else {
            None
        };

        Ok(Self {
            config: config.public_api.clone(),
            layer_facades,
            layer_facades_by_name,
            entry_points_glob,
            exported_symbols: HashMap::new(),
            registered_facades: HashSet::new(),
        })
    }

    /// Returns a shared reference to the active `PublicApiConfig`.
    pub fn config(&self) -> &PublicApiConfig {
        &self.config
    }

    /// Returns true if public API or layer facade enforcement is active.
    pub fn is_enabled(&self) -> bool {
        self.config.severity != RuleSeverity::Off
            && (self.config.enabled
                || self.config.enforce_layer_facades
                || !self.layer_facades.is_empty()
                || !self.layer_facades_by_name.is_empty())
    }

    /// Sets whether public API enforcement is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.config.enabled = enabled;
    }

    /// Registers a facade pattern for the specified layer name.
    pub fn register_layer_facade(&mut self, layer_name: &str, facade_pattern: &str) -> Result<()> {
        let info = LayerFacadeInfo::new(layer_name, facade_pattern)?;
        for existing in self.layer_facades.values_mut() {
            if existing.layer_name == layer_name {
                *existing = info.clone();
            }
        }
        self.layer_facades_by_name
            .insert(layer_name.to_string(), info);
        Ok(())
    }

    /// Registers an explicit public facade file path.
    pub fn register_facade_file(&mut self, file_path: &str) {
        let normalized = normalize_path(file_path);
        self.registered_facades.insert(normalized);
    }

    /// Registers exported symbol names for a file or module (e.g. from Python `__all__`).
    pub fn register_exported_symbols(
        &mut self,
        file_or_module: &str,
        symbols: impl IntoIterator<Item = impl Into<String>>,
    ) {
        let normalized = normalize_path(file_or_module);
        let set = self.exported_symbols.entry(normalized).or_default();
        for sym in symbols {
            set.insert(sym.into());
        }
    }

    /// Returns true if the given file path matches an entry point or registered facade.
    pub fn is_entry_point(&self, file_path: &str) -> bool {
        let normalized = normalize_path(file_path);
        if self.registered_facades.contains(&normalized) {
            return true;
        }
        if let Some(ref gs) = self.entry_points_glob {
            if gs.is_match(&normalized) {
                return true;
            }
        }
        false
    }

    /// Evaluates public API and facade visibility rules over all dependency edges in `graph`.
    pub fn check_public_api(
        &self,
        graph: &CodeGraph,
        matcher: &LayerMatcher,
    ) -> Vec<PublicApiViolation> {
        if self.config.severity == RuleSeverity::Off {
            return Vec::new();
        }

        let raw_graph = graph.raw_graph();
        let node_bound = raw_graph.node_bound();

        // Precompute node layer IDs
        let mut node_layer_ids: Vec<Option<usize>> = vec![None; node_bound];
        for node_idx in raw_graph.node_indices() {
            let node = &raw_graph[node_idx];
            node_layer_ids[node_idx.index()] = matcher.resolve_node_layer_id(node);
        }

        let mut violations = Vec::new();
        // Dedup key: (source_node_idx, target_node_idx, line, col, reason_code)
        let mut seen = HashSet::new();

        for edge_ref in raw_graph.edge_references() {
            let src_idx = edge_ref.source();
            let tgt_idx = edge_ref.target();

            let source_node = &raw_graph[src_idx];
            let target_node = &raw_graph[tgt_idx];
            let edge = edge_ref.weight();

            let from_layer_id = node_layer_ids[src_idx.index()];
            let to_layer_id = node_layer_ids[tgt_idx.index()];

            let from_file = source_node.file_path.as_deref().unwrap_or(
                if source_node.kind == GraphNodeKind::File {
                    &source_node.name
                } else {
                    &source_node.id
                },
            );

            let to_file = target_node.file_path.as_deref().unwrap_or(
                if target_node.kind == GraphNodeKind::File {
                    &target_node.name
                } else {
                    &target_node.id
                },
            );

            let norm_from_file = normalize_path(from_file);
            let norm_to_file = normalize_path(to_file);

            let from_pkg = extract_package_root(&norm_from_file);
            let to_pkg = extract_package_root(&norm_to_file);

            let is_same_file = norm_from_file == norm_to_file;
            let is_same_layer = from_layer_id.is_some() && from_layer_id == to_layer_id;
            let is_same_pkg = from_pkg.is_some() && from_pkg == to_pkg;

            let from_layer_name = from_layer_id.map(|id| matcher.layer_name(id).to_string());
            let to_layer_name = to_layer_id.map(|id| matcher.layer_name(id).to_string());

            let target_symbol = if target_node.kind != GraphNodeKind::File {
                Some(target_node.name.clone())
            } else {
                None
            };

            let is_external = match (from_layer_id, to_layer_id) {
                (Some(f), Some(t)) => f != t,
                _ => !is_same_pkg,
            };

            let mut file_violated = false;

            // -----------------------------------------------------------------
            // Check 1: Layer Facade Boundary Check
            // -----------------------------------------------------------------
            if self.config.enforce_layer_facades {
                if let Some(to_id) = to_layer_id {
                    let to_layer = matcher.layer_name(to_id);
                    let facade_info_opt = self
                        .layer_facades_by_name
                        .get(to_layer)
                        .or_else(|| self.layer_facades.get(&to_id));

                    if let Some(facade_info) = facade_info_opt {
                        let is_external_layer = from_layer_id != Some(to_id);
                        if is_external_layer {
                            let is_facade = facade_info.matches(&norm_to_file)
                                || self.registered_facades.contains(&norm_to_file);

                            if !is_facade {
                                file_violated = true;
                                let msg = format!(
                                    "Direct import into layer '{}' at '{}' violates layer facade policy. External access must go through designated facade '{}'.",
                                    to_layer, to_file, facade_info.facade_pattern
                                );

                                self.emit_violation(
                                    &mut violations,
                                    &mut seen,
                                    src_idx.index(),
                                    tgt_idx.index(),
                                    edge,
                                    source_node,
                                    from_file,
                                    to_file,
                                    from_layer_name.as_deref(),
                                    Some(to_layer),
                                    target_symbol.as_deref(),
                                    Some(&facade_info.facade_pattern),
                                    Some(&format!("{}_facade", to_layer)),
                                    msg,
                                    REASON_LAYER_FACADE,
                                );
                            }
                        }
                    }
                }
            }

            // -----------------------------------------------------------------
            // Check 2: Global entry_points Check
            // -----------------------------------------------------------------
            if !file_violated && self.entry_points_glob.is_some() {
                if let (Some(ref fp), Some(ref tp)) = (&from_pkg, &to_pkg) {
                    if fp != tp && !is_same_layer {
                        let is_entry = self.is_entry_point(&norm_to_file);
                        if !is_entry {
                            file_violated = true;
                            let msg = format!(
                                "Direct import of internal file '{}' in package '{}'. External packages must import via designated public entry point.",
                                to_file, tp
                            );

                            self.emit_violation(
                                &mut violations,
                                &mut seen,
                                src_idx.index(),
                                tgt_idx.index(),
                                edge,
                                source_node,
                                from_file,
                                to_file,
                                Some(fp),
                                Some(tp),
                                target_symbol.as_deref(),
                                None,
                                Some("public_api_entry_points"),
                                msg,
                                REASON_ENTRY_POINT,
                            );
                        }
                    }
                }
            }

            // -----------------------------------------------------------------
            // Check 3: Conventional internal/ Directory Check
            // -----------------------------------------------------------------
            if !file_violated {
                if let Some(enclosing) = get_internal_enclosing_dir(&norm_to_file) {
                    let is_enclosed = if enclosing.is_empty() {
                        is_same_pkg || is_same_layer
                    } else {
                        norm_from_file.starts_with(&format!("{}/", enclosing))
                            || norm_from_file == enclosing
                    };

                    if !is_enclosed {
                        file_violated = true;
                        let enclosing_display = if enclosing.is_empty() {
                            "root module".to_string()
                        } else {
                            enclosing
                        };

                        let msg = format!(
                            "Cannot import internal module '{}'. Internal modules are private to '{}' and cannot be accessed from '{}'.",
                            to_file, enclosing_display, from_file
                        );

                        self.emit_violation(
                            &mut violations,
                            &mut seen,
                            src_idx.index(),
                            tgt_idx.index(),
                            edge,
                            source_node,
                            from_file,
                            to_file,
                            from_pkg.as_deref().or(from_layer_name.as_deref()),
                            to_pkg.as_deref().or(to_layer_name.as_deref()),
                            target_symbol.as_deref(),
                            None,
                            Some("internal_package_boundary"),
                            msg,
                            REASON_INTERNAL_DIR,
                        );
                    }
                }
            }

            // -----------------------------------------------------------------
            // Check 4: Python Private Module Check (_*.py)
            // -----------------------------------------------------------------
            if !file_violated && is_python_private_module(&norm_to_file) && is_external {
                let to_pkg_display = to_pkg.as_deref().unwrap_or("module");
                let msg = format!(
                    "Cannot import private Python module '{}'. Modules prefixed with '_' are private to package '{}'.",
                    to_file, to_pkg_display
                );

                self.emit_violation(
                    &mut violations,
                    &mut seen,
                    src_idx.index(),
                    tgt_idx.index(),
                    edge,
                    source_node,
                    from_file,
                    to_file,
                    from_pkg.as_deref().or(from_layer_name.as_deref()),
                    to_pkg.as_deref().or(to_layer_name.as_deref()),
                    target_symbol.as_deref(),
                    None,
                    Some("python_private_module"),
                    msg,
                    REASON_PY_PRIVATE_MOD,
                );
            }

            // -----------------------------------------------------------------
            // Check 5: Symbol-Level Visibility & Export List Check
            // -----------------------------------------------------------------
            if target_node.kind != GraphNodeKind::File {
                // 5a. Private visibility
                if target_node.visibility == Some(Visibility::Private) && !is_same_file {
                    let msg = format!(
                        "Symbol '{}' in '{}' has private visibility and cannot be accessed from '{}'.",
                        target_node.name, to_file, from_file
                    );

                    self.emit_violation(
                        &mut violations,
                        &mut seen,
                        src_idx.index(),
                        tgt_idx.index(),
                        edge,
                        source_node,
                        from_file,
                        to_file,
                        from_pkg.as_deref().or(from_layer_name.as_deref()),
                        to_pkg.as_deref().or(to_layer_name.as_deref()),
                        Some(&target_node.name),
                        None,
                        Some("symbol_private_visibility"),
                        msg,
                        REASON_SYMBOL_VISIBILITY,
                    );
                }

                // 5b. Internal visibility
                if target_node.visibility == Some(Visibility::Internal) && is_external {
                    let msg = format!(
                        "Symbol '{}' in '{}' has internal visibility and cannot be accessed from outside its package or layer.",
                        target_node.name, to_file
                    );

                    self.emit_violation(
                        &mut violations,
                        &mut seen,
                        src_idx.index(),
                        tgt_idx.index(),
                        edge,
                        source_node,
                        from_file,
                        to_file,
                        from_pkg.as_deref().or(from_layer_name.as_deref()),
                        to_pkg.as_deref().or(to_layer_name.as_deref()),
                        Some(&target_node.name),
                        None,
                        Some("symbol_internal_visibility"),
                        msg,
                        REASON_SYMBOL_VISIBILITY,
                    );
                }

                // 5c. Go unexported identifier
                if is_go_unexported_identifier(&norm_to_file, &target_node.name) && is_external {
                    let msg = format!(
                        "Cannot access unexported Go identifier '{}' in '{}' from external package.",
                        target_node.name, to_file
                    );

                    self.emit_violation(
                        &mut violations,
                        &mut seen,
                        src_idx.index(),
                        tgt_idx.index(),
                        edge,
                        source_node,
                        from_file,
                        to_file,
                        from_pkg.as_deref().or(from_layer_name.as_deref()),
                        to_pkg.as_deref().or(to_layer_name.as_deref()),
                        Some(&target_node.name),
                        None,
                        Some("go_unexported_identifier"),
                        msg,
                        REASON_SYMBOL_VISIBILITY,
                    );
                }

                // 5d. Explicit export list (e.g. Python __all__)
                if let Some(exports) = self.exported_symbols.get(&norm_to_file) {
                    if !exports.contains(&target_node.name) && is_external {
                        let msg = format!(
                            "Symbol '{}' is not in the public export list of '{}'.",
                            target_node.name, to_file
                        );

                        self.emit_violation(
                            &mut violations,
                            &mut seen,
                            src_idx.index(),
                            tgt_idx.index(),
                            edge,
                            source_node,
                            from_file,
                            to_file,
                            from_pkg.as_deref().or(from_layer_name.as_deref()),
                            to_pkg.as_deref().or(to_layer_name.as_deref()),
                            Some(&target_node.name),
                            None,
                            Some("unexported_symbol"),
                            msg,
                            REASON_SYMBOL_VISIBILITY,
                        );
                    }
                }
            }
        }

        violations
    }

    /// Internal helper to construct and deduplicate violations.
    #[allow(clippy::too_many_arguments)]
    fn emit_violation(
        &self,
        violations: &mut Vec<PublicApiViolation>,
        seen: &mut HashSet<DedupKey>,
        src_idx: usize,
        tgt_idx: usize,
        edge: &crate::graph::GraphEdge,
        source_node: &crate::graph::GraphNode,
        from_file: &str,
        to_file: &str,
        from_pkg: Option<&str>,
        to_pkg: Option<&str>,
        target_symbol: Option<&str>,
        expected_facade: Option<&str>,
        rule_name: Option<&str>,
        message: String,
        reason_code: usize,
    ) {
        if !edge.call_sites.is_empty() {
            for span in &edge.call_sites {
                let dedup_key = (
                    src_idx,
                    tgt_idx,
                    Some(span.start.line),
                    Some(span.start.column),
                    reason_code,
                );
                if seen.insert(dedup_key) {
                    let mut v = PublicApiViolation::new(from_file, self.config.severity, &message)
                        .with_to_file(to_file)
                        .with_span(*span);

                    if let Some(pkg) = from_pkg {
                        v = v.with_from_package(pkg);
                    }
                    if let Some(pkg) = to_pkg {
                        v = v.with_to_package(pkg);
                    }
                    if let Some(sym) = target_symbol {
                        v = v.with_target_symbol(sym);
                    }
                    if let Some(facade) = expected_facade {
                        v = v.with_expected_facade(facade);
                    }
                    if let Some(rn) = rule_name {
                        v = v.with_rule_name(rn);
                    }
                    violations.push(v);
                }
            }
        } else {
            let (line, column) = match source_node.span {
                Some(s) => (Some(s.start.line), Some(s.start.column)),
                None => (None, None),
            };

            let dedup_key = (src_idx, tgt_idx, line, column, reason_code);
            if seen.insert(dedup_key) {
                let mut v = PublicApiViolation::new(from_file, self.config.severity, &message)
                    .with_to_file(to_file);

                if let Some(s) = source_node.span {
                    v = v.with_span(s);
                }
                if let Some(pkg) = from_pkg {
                    v = v.with_from_package(pkg);
                }
                if let Some(pkg) = to_pkg {
                    v = v.with_to_package(pkg);
                }
                if let Some(sym) = target_symbol {
                    v = v.with_target_symbol(sym);
                }
                if let Some(facade) = expected_facade {
                    v = v.with_expected_facade(facade);
                }
                if let Some(rn) = rule_name {
                    v = v.with_rule_name(rn);
                }
                violations.push(v);
            }
        }
    }
}
