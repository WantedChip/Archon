//! Hover telemetry and layer dependency inspection provider for Archon Language Server Protocol.
//!
//! Provides rich GitHub Flavored Markdown tooltips (`textDocument/hover`):
//! - **Import Telemetry**: Source layer, target layer, layer permission status, clean Markdown
//!   permissions table (Allowed / Forbidden targets), and target module incoming/outgoing dependency counts.
//! - **Symbol Blast Radius**: Real-time downstream reachability telemetry (direct callers, transitive
//!   callers, impacted test suites, total affected files, and codebase percentage) via `CodeGraph::analyze_impact`.
//! - **Resilient Positioning**: Pinpoints exact token spans, handles unknown positions cleanly with `None`,
//!   and executes in sub-5ms from in-memory graph cache.

use std::collections::HashSet;
use std::path::Path;

use archon_core::config::ArchonConfig;
use archon_core::graph::CodeGraph;
use archon_core::rules::boundary::{normalize_path, BoundaryEvaluator, LayerMatcher};
use archon_core::rules::RuleEngine;
use archon_core::types::entity::{EntityKind, EntityNode};
use archon_core::types::impact::ImpactReport;
use archon_parser::languages::ParseResult;
use archon_parser::resolver::{ResolvedTarget, ResolverFactory};
use tower_lsp::lsp_types::*;

use crate::code_actions::extract_import_specifier;
use crate::diagnostics::{byte_col_to_utf16, span_to_lsp_range_in_text, utf16_to_byte_col};
use crate::state::{parse_source, ServerState};

/// Provider for Language Server Protocol `textDocument/hover` requests.
#[derive(Debug, Default, Clone)]
pub struct HoverProvider;

impl HoverProvider {
    /// Creates a new `HoverProvider`.
    pub fn new() -> Self {
        Self
    }

    /// Evaluates and generates a hover tooltip for the given LSP parameters and server state.
    pub fn provide_hover(params: &HoverParams, state: &ServerState) -> Option<Hover> {
        let uri = &params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;

        let buffer = state.get_document(uri)?;
        Self::provide_for_buffer(
            position,
            &buffer.text,
            &buffer.rel_path,
            &buffer.path,
            &buffer.language_id,
            &state.graph,
            state.config.as_ref(),
            state.engine.as_ref(),
            state.workspace_root.as_deref(),
        )
    }

    /// Evaluates hover tooltips for an in-memory document buffer and its context.
    #[allow(clippy::too_many_arguments)]
    pub fn provide_for_buffer(
        position: Position,
        text: &str,
        rel_path: &str,
        file_path: &Path,
        language_id: &str,
        graph: &CodeGraph,
        config: Option<&ArchonConfig>,
        rule_engine: Option<&RuleEngine>,
        workspace_root: Option<&Path>,
    ) -> Option<Hover> {
        let line_idx = position.line as usize;
        let line_str = text.lines().nth(line_idx)?;
        if line_str.trim().is_empty() {
            return None;
        }

        // Parse document with appropriate Tree-Sitter parser
        let parse_result = parse_source(rel_path, text, Some(language_id)).ok()?;

        // 1. Check if cursor is on an import statement or import specifier
        if let Some(hover) = Self::try_import_hover(
            position,
            text,
            line_str,
            line_idx,
            &parse_result,
            rel_path,
            file_path,
            graph,
            config,
            rule_engine,
            workspace_root,
        ) {
            return Some(hover);
        }

        // 2. Check if cursor is on an exported function/class/struct/interface/symbol declaration
        if let Some(hover) = Self::try_symbol_hover(
            position,
            text,
            line_str,
            line_idx,
            &parse_result,
            rel_path,
            graph,
            rule_engine,
        ) {
            return Some(hover);
        }

        // 3. Unknown cursor position
        None
    }

    /// Attempts to generate an architectural layer import hover tooltip.
    #[allow(clippy::too_many_arguments)]
    fn try_import_hover(
        position: Position,
        text: &str,
        line_str: &str,
        line_idx: usize,
        parse_result: &ParseResult,
        rel_path: &str,
        file_path: &Path,
        graph: &CodeGraph,
        config: Option<&ArchonConfig>,
        rule_engine: Option<&RuleEngine>,
        workspace_root: Option<&Path>,
    ) -> Option<Hover> {
        let lsp_line_1based = line_idx + 1;

        // Check if line matches an extracted dependency
        let matched_dep = parse_result
            .dependencies
            .iter()
            .find(|d| d.span.start.line <= lsp_line_1based && lsp_line_1based <= d.span.end.line);

        // Determine file extension
        let file_ext = Path::new(rel_path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("");

        // Check for import specifier on this line
        let specifier_info = extract_import_specifier(line_str, file_ext);

        // If neither dependency nor import specifier syntax is present on this line, not an import
        if matched_dep.is_none() && specifier_info.is_none() {
            return None;
        }

        let target_specifier = if let Some(ref info) = specifier_info {
            info.path.clone()
        } else {
            matched_dep?.target.clone()
        };

        // Determine hover range
        let hover_range = if let Some(ref info) = specifier_info {
            if position.character >= info.start_col && position.character <= info.end_col {
                Some(Range::new(
                    Position::new(position.line, info.start_col),
                    Position::new(position.line, info.end_col),
                ))
            } else if let Some(dep) = matched_dep {
                Some(span_to_lsp_range_in_text(text, &dep.span))
            } else {
                Some(Range::new(
                    Position::new(position.line, info.start_col),
                    Position::new(position.line, info.end_col),
                ))
            }
        } else {
            matched_dep.map(|dep| span_to_lsp_range_in_text(text, &dep.span))
        };

        // Resolve target file path
        let target_file = resolve_target_module(
            rel_path,
            file_path,
            &target_specifier,
            workspace_root,
            graph,
        );

        // Resolve source layer
        let source_layer = rule_engine
            .and_then(|e| e.matcher().resolve_layer(rel_path))
            .or_else(|| graph.get_node(rel_path).and_then(|n| n.layer.as_deref()));

        // Resolve target layer
        let target_layer = rule_engine
            .and_then(|e| e.matcher().resolve_layer(&target_file))
            .or_else(|| {
                graph
                    .get_node(&target_file)
                    .and_then(|n| n.layer.as_deref())
            })
            .or_else(|| {
                // Check if target candidate matches any known layer pattern with extension
                for ext in &[
                    ".ts",
                    ".tsx",
                    ".js",
                    ".py",
                    ".rs",
                    ".go",
                    "/index.ts",
                    "/mod.rs",
                    "/__init__.py",
                ] {
                    let candidate = format!("{}{}", target_file, ext);
                    if let Some(l) = rule_engine.and_then(|e| e.matcher().resolve_layer(&candidate))
                    {
                        return Some(l);
                    }
                }
                None
            });

        // Determine permission status between source layer and target layer
        let (is_allowed, violation_rule) = check_layer_permission(
            source_layer,
            target_layer,
            config,
            rule_engine.map(|e| e.evaluator()),
            rule_engine.map(|e| e.matcher()),
        );

        // Compute target module's incoming and outgoing dependency counts
        let (incoming_count, outgoing_count) = compute_module_telemetry(graph, &target_file);

        let markdown = format_import_hover(
            source_layer,
            &target_specifier,
            &target_file,
            target_layer,
            is_allowed,
            violation_rule.as_deref(),
            incoming_count,
            outgoing_count,
            config,
            rule_engine.map(|e| e.evaluator()),
        );

        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: markdown,
            }),
            range: hover_range,
        })
    }

    /// Attempts to generate a symbol blast-radius hover tooltip.
    #[allow(clippy::too_many_arguments)]
    fn try_symbol_hover(
        position: Position,
        text: &str,
        line_str: &str,
        line_idx: usize,
        parse_result: &ParseResult,
        rel_path: &str,
        graph: &CodeGraph,
        rule_engine: Option<&RuleEngine>,
    ) -> Option<Hover> {
        let lsp_line_1based = line_idx + 1;

        // Try extracting word under cursor
        let word_info = extract_word_at_position(line_str, position.character as usize);

        // Find candidate entity matching the cursor
        let (matched_entity, is_word_match) = parse_result.entities.iter().find_map(|e| {
            if let Some((word, _, _)) = word_info {
                // Direct match if cursor is on entity's identifier
                if e.name == word {
                    return Some((e, true));
                }
                // Or cursor is on the declaration header keyword
                if e.span.start.line == lsp_line_1based
                    && matches!(
                        word,
                        "class"
                            | "function"
                            | "struct"
                            | "interface"
                            | "fn"
                            | "def"
                            | "type"
                            | "enum"
                            | "trait"
                            | "pub"
                            | "export"
                    )
                {
                    return Some((e, false));
                }
            }
            None
        })?;

        // Requirement 4: Symbol must be an exported function/class/struct/symbol
        let is_exported =
            matched_entity.visibility.is_public() || matched_entity.visibility.is_internal();

        if !is_exported {
            return None;
        }

        // Determine hover range
        let hover_range = if is_word_match {
            word_info.map(|(_, start_col, end_col)| {
                Range::new(
                    Position::new(position.line, start_col),
                    Position::new(position.line, end_col),
                )
            })
        } else if let Some(col) = line_str.find(&matched_entity.name) {
            let start_col = byte_col_to_utf16(line_str, col);
            let end_col = byte_col_to_utf16(line_str, col + matched_entity.name.len());
            Some(Range::new(
                Position::new(position.line, start_col),
                Position::new(position.line, end_col),
            ))
        } else {
            Some(span_to_lsp_range_in_text(text, &matched_entity.span))
        };

        // Resolve symbol layer
        let layer = rule_engine
            .and_then(|e| e.matcher().resolve_layer(rel_path))
            .or_else(|| {
                graph
                    .get_node(&matched_entity.id)
                    .and_then(|n| n.layer.as_deref())
            });

        // Compute downstream blast radius using CodeGraph::analyze_impact
        let impact_report = graph
            .analyze_impact(&matched_entity.id)
            .ok()
            .filter(|r| r.statistics.total_affected_nodes > 0)
            .or_else(|| {
                graph
                    .analyze_impact(&format!("{}::{}", rel_path, matched_entity.name))
                    .ok()
                    .filter(|r| r.statistics.total_affected_nodes > 0)
            })
            .or_else(|| {
                graph
                    .analyze_impact(&matched_entity.name)
                    .ok()
                    .filter(|r| r.statistics.total_affected_nodes > 0)
            })
            .or_else(|| {
                // If entity-level edges are not indexed, compute blast radius of containing module
                graph.analyze_impact(rel_path).ok()
            });

        let markdown = format_symbol_hover(matched_entity, layer, rel_path, impact_report.as_ref());

        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: markdown,
            }),
            range: hover_range,
        })
    }
}

/// Resolves an import target specifier into a workspace-relative file path or module identifier.
pub fn resolve_target_module(
    source_file: &str,
    source_path: &Path,
    target_specifier: &str,
    workspace_root: Option<&Path>,
    graph: &CodeGraph,
) -> String {
    // 1. Try ResolverFactory if workspace root is available
    if let (Some(root), Ok(resolver)) = (
        workspace_root,
        ResolverFactory::for_file(source_path, workspace_root.unwrap_or(source_path)),
    ) {
        if let Ok(resolved) = resolver.resolve(source_path, target_specifier) {
            match resolved.target {
                ResolvedTarget::File(p) | ResolvedTarget::Directory(p) => {
                    if let Ok(rel) = p.strip_prefix(root) {
                        return rel.to_string_lossy().replace('\\', "/");
                    } else {
                        return p.to_string_lossy().replace('\\', "/");
                    }
                }
                ResolvedTarget::External(pkg) => return pkg,
            }
        }
    }

    // 2. Relative path normalization fallback
    if target_specifier.starts_with("./") || target_specifier.starts_with("../") {
        let parent = Path::new(source_file).parent().unwrap_or(Path::new(""));
        let joined = parent.join(target_specifier);
        let normalized = normalize_path(&joined.to_string_lossy());

        // Check if graph contains this exact path or with extension
        if graph.contains_node(&normalized) {
            return normalized;
        }

        for ext in &[
            ".ts",
            ".tsx",
            ".js",
            ".jsx",
            ".py",
            ".rs",
            ".go",
            "/index.ts",
            "/mod.rs",
            "/__init__.py",
        ] {
            let candidate = format!("{}{}", normalized, ext);
            if graph.contains_node(&candidate) {
                return candidate;
            }
        }

        return normalized;
    }

    // 3. Exact graph node match or external package
    target_specifier.to_string()
}

/// Checks whether an architectural layer dependency from `source_layer` to `target_layer` is allowed.
pub fn check_layer_permission(
    source_layer: Option<&str>,
    target_layer: Option<&str>,
    config: Option<&ArchonConfig>,
    evaluator: Option<&BoundaryEvaluator>,
    matcher: Option<&LayerMatcher>,
) -> (bool, Option<String>) {
    let (Some(src_name), Some(tgt_name)) = (source_layer, target_layer) else {
        // If target or source is external/unassigned, default to allowed without violations
        return (true, None);
    };

    let (Some(cfg), Some(eval)) = (config, evaluator) else {
        return (true, None);
    };

    // Find layer indices
    let src_idx = cfg.layers.iter().position(|l| l.name == src_name);
    let tgt_idx = cfg.layers.iter().position(|l| l.name == tgt_name);

    if let (Some(s_idx), Some(t_idx)) = (src_idx, tgt_idx) {
        let constraints = eval.get_constraints(s_idx, t_idx);
        if constraints.is_empty() {
            (true, None)
        } else {
            let rule = constraints[0]
                .rule_name
                .clone()
                .unwrap_or_else(|| format!("{}_to_{}_forbidden", src_name, tgt_name));
            (false, Some(rule))
        }
    } else if let Some(m) = matcher {
        let _ = m;
        (true, None)
    } else {
        (true, None)
    }
}

/// Computes incoming dependents and outgoing dependencies for a target module in the `CodeGraph`.
pub fn compute_module_telemetry(graph: &CodeGraph, target_file: &str) -> (usize, usize) {
    let norm_target = normalize_path(target_file);

    // Identify all nodes belonging to the target compilation unit
    let target_node_ids: Vec<String> = graph
        .nodes()
        .filter(|n| {
            let matches_id = normalize_path(&n.id) == norm_target;
            let matches_file =
                n.file_path.as_deref().map(normalize_path).as_deref() == Some(&norm_target);
            let matches_prefix = n.id.starts_with(&format!("{}::", norm_target))
                || n.id.starts_with(&format!("{}#", norm_target));
            matches_id || matches_file || matches_prefix
        })
        .map(|n| n.id.clone())
        .collect();

    let mut incoming_set = HashSet::new();
    let mut outgoing_set = HashSet::new();

    for node_id in &target_node_ids {
        for (src, _) in graph.incoming_dependents(node_id) {
            let is_internal = target_node_ids.contains(&src.id)
                || src.file_path.as_deref().map(normalize_path).as_deref() == Some(&norm_target);
            if !is_internal {
                incoming_set.insert(src.id.clone());
            }
        }
        for (tgt, _) in graph.outgoing_dependencies(node_id) {
            let is_internal = target_node_ids.contains(&tgt.id)
                || tgt.file_path.as_deref().map(normalize_path).as_deref() == Some(&norm_target);
            if !is_internal {
                outgoing_set.insert(tgt.id.clone());
            }
        }
    }

    // Direct fallback if node exists as placeholder
    if incoming_set.is_empty() && outgoing_set.is_empty() {
        for (src, _) in graph.incoming_dependents(target_file) {
            incoming_set.insert(src.id.clone());
        }
        for (tgt, _) in graph.outgoing_dependencies(target_file) {
            outgoing_set.insert(tgt.id.clone());
        }
    }

    (incoming_set.len(), outgoing_set.len())
}

/// Formats the Markdown content for an architectural layer import hover tooltip.
#[allow(clippy::too_many_arguments)]
pub fn format_import_hover(
    source_layer: Option<&str>,
    target_specifier: &str,
    target_file: &str,
    target_layer: Option<&str>,
    is_allowed: bool,
    violation_rule: Option<&str>,
    incoming_count: usize,
    outgoing_count: usize,
    config: Option<&ArchonConfig>,
    evaluator: Option<&BoundaryEvaluator>,
) -> String {
    let src_display = source_layer.unwrap_or("(unassigned)");
    let tgt_display = target_layer.unwrap_or("(external/unassigned)");

    let status_badge = if is_allowed {
        "✅ **Allowed**".to_string()
    } else if let Some(rule) = violation_rule {
        format!("❌ **Forbidden** (violates rule `{}`)", rule)
    } else {
        "❌ **Forbidden**".to_string()
    };

    let mut md = String::with_capacity(1024);

    // Header & Layer Classification
    md.push_str(&format!(
        "### ⬡ Layer Dependency: `{}`\n\n",
        target_specifier
    ));
    md.push_str(&format!("- **Source Layer:** `{}`\n", src_display));
    md.push_str(&format!("- **Target Layer:** `{}`\n", tgt_display));
    md.push_str(&format!("- **Permission Status:** {}\n\n", status_badge));

    // Target Module Telemetry
    let target_label = if target_file != target_specifier && !target_file.is_empty() {
        format!(" (`{}`)", target_file)
    } else {
        String::new()
    };
    md.push_str(&format!("#### Target Module Telemetry{}\n", target_label));
    md.push_str(&format!(
        "- **Incoming Dependents:** `{}`\n",
        incoming_count
    ));
    md.push_str(&format!(
        "- **Outgoing Dependencies:** `{}`\n\n",
        outgoing_count
    ));

    // Markdown Table of Layer Permissions
    if let (Some(cfg), Some(eval), Some(src_name)) = (config, evaluator, source_layer) {
        if let Some(src_idx) = cfg.layers.iter().position(|l| l.name == src_name) {
            md.push_str(&format!("#### Layer Permissions (`{}`)\n", src_name));
            md.push_str("| Target Layer | Permission | Rule / Condition |\n");
            md.push_str("|:---|:---:|:---|\n");

            for (to_idx, layer_def) in cfg.layers.iter().enumerate() {
                let constraints = eval.get_constraints(src_idx, to_idx);
                let (perm, rule_reason) = if constraints.is_empty() {
                    let reason = if to_idx == src_idx {
                        "Intra-layer dependency"
                    } else if cfg.layers[src_idx]
                        .allowed_dependencies
                        .iter()
                        .any(|d| d == &layer_def.name || d == "*")
                    {
                        "Allowed by layer policy"
                    } else {
                        "Allowed"
                    };
                    ("✅ Allowed", reason.to_string())
                } else {
                    let r = constraints[0]
                        .rule_name
                        .as_deref()
                        .unwrap_or("Boundary rule");
                    ("❌ Forbidden", format!("`{}`", r))
                };

                let marker = if Some(layer_def.name.as_str()) == target_layer {
                    " ◄"
                } else {
                    ""
                };

                md.push_str(&format!(
                    "| `{}`{} | {} | {} |\n",
                    layer_def.name, marker, perm, rule_reason
                ));
            }
        }
    }

    md
}

/// Formats the Markdown content for a symbol blast-radius hover tooltip.
pub fn format_symbol_hover(
    entity: &EntityNode,
    layer: Option<&str>,
    file_path: &str,
    impact_report: Option<&ImpactReport>,
) -> String {
    let mut md = String::with_capacity(1024);

    let kind_str = match entity.kind {
        EntityKind::Function => "Function",
        EntityKind::Class => "Class",
        EntityKind::Struct => "Struct",
        EntityKind::Interface => "Interface",
        EntityKind::Enum => "Enum",
        EntityKind::Method => "Method",
        EntityKind::Variable => "Variable",
        EntityKind::Module => "Module",
    };

    let layer_display = layer.unwrap_or("(unassigned)");
    let vis_display = match entity.visibility {
        archon_core::types::entity::Visibility::Public => "public (exported)",
        archon_core::types::entity::Visibility::Internal => "internal (package)",
        archon_core::types::entity::Visibility::Private => "private (local)",
    };

    // Header
    md.push_str(&format!(
        "### ⬡ Symbol Blast Radius: `{}` (`{}`)\n\n",
        entity.name, kind_str
    ));

    // Metadata
    md.push_str(&format!("- **Layer:** `{}`\n", layer_display));
    md.push_str(&format!("- **Visibility:** `{}`\n", vis_display));
    md.push_str(&format!("- **Declared in:** `{}`\n\n", file_path));

    // Doc comments if present
    if !entity.doc_comments.is_empty() {
        for comment in &entity.doc_comments {
            for line in comment.lines() {
                let clean = line.trim();
                let clean = clean.strip_prefix('*').unwrap_or(clean).trim();
                if !clean.is_empty() {
                    md.push_str(&format!("> {}\n", clean));
                }
            }
        }
        md.push_str("\n---\n\n");
    }

    // Downstream Blast Radius Telemetry
    md.push_str("#### Downstream Blast Radius Telemetry\n");
    if let Some(report) = impact_report {
        let stats = &report.statistics;
        md.push_str(&format!(
            "- **Direct Callers:** `{}`\n",
            stats.direct_consumers_count
        ));
        md.push_str(&format!(
            "- **Transitive Callers:** `{}`\n",
            stats.transitive_consumers_count
        ));
        md.push_str(&format!(
            "- **Impacted Test Suites:** `{}`\n",
            stats.affected_tests_count
        ));
        md.push_str(&format!(
            "- **Total Affected Files:** `{}` ({:.1}% of codebase)\n",
            stats.total_affected_files, stats.percentage_of_repo_impacted
        ));

        // Sample direct consumers if available
        if !report.direct_consumers.is_empty() {
            md.push_str("\n#### Direct Consumers\n");
            for consumer in report.direct_consumers.iter().take(5) {
                let display = consumer.file_path.as_deref().unwrap_or(&consumer.id);
                md.push_str(&format!("- `{}`\n", display));
            }
            if report.direct_consumers.len() > 5 {
                md.push_str(&format!(
                    "- *...and {} more*\n",
                    report.direct_consumers.len() - 5
                ));
            }
        }

        // Sample impacted test suites if available
        if !report.affected_tests.is_empty() {
            md.push_str("\n#### Impacted Test Suites\n");
            for test in report.affected_tests.iter().take(3) {
                let display = test.file_path.as_deref().unwrap_or(&test.id);
                md.push_str(&format!("- `{}`\n", display));
            }
            if report.affected_tests.len() > 3 {
                md.push_str(&format!(
                    "- *...and {} more*\n",
                    report.affected_tests.len() - 3
                ));
            }
        }
    } else {
        md.push_str("- **Direct Callers:** `0`\n");
        md.push_str("- **Transitive Callers:** `0`\n");
        md.push_str("- **Impacted Test Suites:** `0`\n");
        md.push_str("- **Total Affected Files:** `0` (0.0% of codebase)\n");
    }

    md
}

/// Extracts the identifier word at the specified 0-based UTF-16 code unit column.
pub fn extract_word_at_position(line: &str, char_idx: usize) -> Option<(&str, u32, u32)> {
    if line.is_empty() {
        return None;
    }

    let total_utf16 = line.encode_utf16().count();
    if char_idx > total_utf16 {
        return None;
    }

    let byte_offset = utf16_to_byte_col(line, char_idx as u32);
    let bytes = line.as_bytes();
    let is_ident_char = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';

    let search_pos = if byte_offset < bytes.len() && is_ident_char(bytes[byte_offset]) {
        byte_offset
    } else if byte_offset > 0 && is_ident_char(bytes[byte_offset - 1]) {
        byte_offset - 1
    } else {
        return None;
    };

    let mut start = search_pos;
    while start > 0 && is_ident_char(bytes[start - 1]) {
        start -= 1;
    }

    let mut end = search_pos;
    while end < bytes.len() && is_ident_char(bytes[end]) {
        end += 1;
    }

    if start >= end {
        return None;
    }

    let word = &line[start..end];
    // Reject numbers or numeric literals
    if word.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let start_col = byte_col_to_utf16(line, start);
    let end_col = byte_col_to_utf16(line, end);

    Some((word, start_col, end_col))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_word_at_position() {
        let line = "export class UserService {";
        let res = extract_word_at_position(line, 15);
        assert_eq!(res, Some(("UserService", 13, 24)));

        let res_class = extract_word_at_position(line, 8);
        assert_eq!(res_class, Some(("class", 7, 12)));

        let res_ws = extract_word_at_position(line, 12);
        assert_eq!(res_ws, Some(("class", 7, 12)));

        let res_num = extract_word_at_position("let x = 12345;", 9);
        assert_eq!(res_num, None);

        let res_empty = extract_word_at_position("", 0);
        assert_eq!(res_empty, None);

        // Non-BMP emoji before identifier takes 2 UTF-16 code units
        let emoji_line = "/* 😀 */ export class MySvc";
        let utf16_col = emoji_line[..emoji_line.find("MySvc").unwrap()]
            .encode_utf16()
            .count();
        let res_emoji = extract_word_at_position(emoji_line, utf16_col + 1).unwrap();
        assert_eq!(res_emoji.0, "MySvc");
        assert_eq!(res_emoji.1, utf16_col as u32);
        assert_eq!(res_emoji.2, (utf16_col + "MySvc".len()) as u32);
    }
}
