//! AST-guided Code Action quick-fix and refactoring provider for Archon Language Server Protocol.
//!
//! Provides deterministic one-click quick-fixes directly from the editor's lightbulb menu:
//! - **Facade Reroute Action**: Rewrites deep internal module imports to designated public package facades.
//! - **Inline Ignore Action**: Inserts `// archon-ignore-next-line [rule-name]: [justification]` above offending lines.
//! - **Cycle Break Recommendation**: Offers architectural refactoring actions to extract shared types to a common layer.

use std::collections::HashMap;
use std::path::Path;

use archon_core::config::ArchonConfig;
use archon_core::rules::boundary::normalize_path;
use archon_core::rules::public_api::{extract_package_root, get_internal_enclosing_dir};
use archon_core::rules::violation::Violation;
use tower_lsp::lsp_types::*;

use crate::diagnostics::{
    byte_col_to_utf16, span_to_lsp_range_in_text, violation_rule_id, violation_to_diagnostic,
    violation_to_lsp_range_in_text,
};
use crate::state::ServerState;

/// Information extracted about an import specifier on an import statement line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSpecifierInfo {
    /// 0-based character column where the specifier string starts (after opening quote).
    pub start_col: u32,
    /// 0-based character column where the specifier string ends (before closing quote).
    pub end_col: u32,
    /// Extracted path content of the import specifier.
    pub path: String,
    /// Delimiting quote character, if quoted (`'`, `"`, '`').
    pub quote: Option<char>,
}

/// Provider for Language Server Protocol `textDocument/codeAction` requests.
#[derive(Debug, Default, Clone)]
pub struct CodeActionProvider;

impl CodeActionProvider {
    /// Creates a new `CodeActionProvider`.
    pub fn new() -> Self {
        Self
    }

    /// Evaluates and generates all applicable code actions for the given LSP parameters and server state.
    pub fn provide_actions(
        params: &CodeActionParams,
        state: &ServerState,
    ) -> Vec<CodeActionOrCommand> {
        let uri = &params.text_document.uri;
        let Some(buffer) = state.get_document(uri) else {
            return Vec::new();
        };

        let violations = state.evaluate_violations_ref();
        Self::provide_for_document(
            params,
            uri,
            &buffer.text,
            &buffer.rel_path,
            &buffer.language_id,
            &violations,
            state.config.as_ref(),
            state.workspace_root.as_deref(),
        )
    }

    /// Generates code actions for a specific document buffer given its content and violations.
    #[allow(clippy::too_many_arguments)]
    pub fn provide_for_document(
        params: &CodeActionParams,
        uri: &Url,
        document_text: &str,
        rel_path: &str,
        _language_id: &str,
        violations: &[Violation],
        config: Option<&ArchonConfig>,
        workspace_root: Option<&Path>,
    ) -> Vec<CodeActionOrCommand> {
        let mut actions = Vec::new();
        let norm_doc_path = normalize_path(rel_path);

        // Requested code action kinds filter
        let requested_kinds = params.context.only.as_deref();

        for violation in violations {
            // Determine if this violation applies to the current document
            let is_participating_file = match violation {
                Violation::Cycle(c) => c.files.iter().any(|f| normalize_path(f) == norm_doc_path),
                _ => normalize_path(violation.file_path()) == norm_doc_path,
            };

            if !is_participating_file {
                continue;
            }

            // Determine diagnostic range on this document
            let diag_range = match violation {
                Violation::Cycle(c) => {
                    // Find step originating in this file
                    let step = c.steps.iter().find(|s| {
                        s.from_file.as_deref().map(normalize_path).as_deref()
                            == Some(&norm_doc_path)
                    });
                    if let Some(step) = step {
                        if let Some(ref s) = step.span {
                            span_to_lsp_range_in_text(document_text, s)
                        } else if let Some(line) = step.line {
                            crate::diagnostics::coordinates_to_lsp_range(line, step.column)
                        } else {
                            violation_to_lsp_range_in_text(document_text, violation)
                        }
                    } else {
                        violation_to_lsp_range_in_text(document_text, violation)
                    }
                }
                _ => violation_to_lsp_range_in_text(document_text, violation),
            };

            // Requirement 5: Filter code actions to match the active cursor selection and diagnostic range
            if !is_cursor_near_range(&params.range, &diag_range) {
                continue;
            }

            let diagnostic = violation_to_diagnostic(violation, workspace_root);

            // 1. Facade Reroute Action
            if let Some(mut action) = generate_facade_reroute_action(
                uri,
                document_text,
                violation,
                config,
                workspace_root,
            ) {
                if let Some(ref diag) = diagnostic {
                    action.diagnostics = Some(vec![diag.clone()]);
                }
                if should_include_kind(&action.kind, requested_kinds) {
                    actions.push(CodeActionOrCommand::CodeAction(action));
                }
            }

            // 2. Inline Ignore Action
            if let Some(mut action) = generate_inline_ignore_action(uri, document_text, violation) {
                if let Some(ref diag) = diagnostic {
                    action.diagnostics = Some(vec![diag.clone()]);
                }
                if should_include_kind(&action.kind, requested_kinds) {
                    actions.push(CodeActionOrCommand::CodeAction(action));
                }
            }

            // 3. Cycle Break Recommendations
            if matches!(violation, Violation::Cycle(_)) {
                let cycle_actions =
                    generate_cycle_break_action_for_path(uri, rel_path, document_text, violation);
                for mut action in cycle_actions {
                    if let Some(ref diag) = diagnostic {
                        action.diagnostics = Some(vec![diag.clone()]);
                    }
                    if should_include_kind(&action.kind, requested_kinds) {
                        actions.push(CodeActionOrCommand::CodeAction(action));
                    }
                }
            }
        }

        actions
    }
}

/// Checks whether a code action kind matches the client's requested filter kinds.
fn should_include_kind(
    action_kind: &Option<CodeActionKind>,
    requested_kinds: Option<&[CodeActionKind]>,
) -> bool {
    let Some(requested) = requested_kinds else {
        return true;
    };
    if requested.is_empty() {
        return true;
    }
    let Some(ref kind) = action_kind else {
        return false;
    };

    requested
        .iter()
        .any(|req| kind.as_str().starts_with(req.as_str()))
}

/// Checks whether the cursor selection range is on or adjacent (within 1 line) of the diagnostic range.
pub fn is_cursor_near_range(cursor: &Range, target: &Range) -> bool {
    // 1. Direct overlap: cursor range intersects target range
    let cursor_before = cursor.end < target.start;
    let cursor_after = cursor.start > target.end;
    if !cursor_before && !cursor_after {
        return true;
    }

    // 2. Line adjacency: cursor start or end line is within 1 line of target range
    let cursor_start = cursor.start.line;
    let cursor_end = cursor.end.line;
    let target_start = target.start.line;
    let target_end = target.end.line;

    cursor_start >= target_start.saturating_sub(1) && cursor_start <= target_end.saturating_add(1)
        || cursor_end >= target_start.saturating_sub(1)
            && cursor_end <= target_end.saturating_add(1)
}

/// Generates a **Facade Reroute Action** rewriting deep internal imports to the public entry point facade.
pub fn generate_facade_reroute_action(
    uri: &Url,
    document_text: &str,
    violation: &Violation,
    config: Option<&ArchonConfig>,
    _workspace_root: Option<&Path>,
) -> Option<CodeAction> {
    let from_file = violation.file_path();
    let to_file = match violation {
        Violation::PublicApi(p) => p.to_file.as_deref()?,
        _ => return None,
    };

    let target_facade = calculate_public_facade(from_file, to_file, violation, config)?;

    // Determine target line (0-based)
    let line_num = violation.line().unwrap_or(1).saturating_sub(1) as u32;
    let line_str = document_text.lines().nth(line_num as usize)?;

    let specifier_info = extract_import_specifier(
        line_str,
        Path::new(from_file)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or(""),
    )?;

    let new_import_path = compute_facade_import_path(from_file, &specifier_info, &target_facade);

    // If identical to existing specifier, no edit needed
    if new_import_path == specifier_info.path {
        return None;
    }

    let edit_range = Range::new(
        Position::new(line_num, specifier_info.start_col),
        Position::new(line_num, specifier_info.end_col),
    );

    let text_edit = TextEdit {
        range: edit_range,
        new_text: new_import_path,
    };

    let mut changes = HashMap::new();
    changes.insert(uri.clone(), vec![text_edit]);

    Some(CodeAction {
        title: "Reroute to public facade".to_string(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: None,
        edit: Some(WorkspaceEdit {
            changes: Some(changes),
            document_changes: None,
            change_annotations: None,
        }),
        command: None,
        is_preferred: Some(true),
        disabled: None,
        data: None,
    })
}

/// Generates an **Inline Ignore Action** inserting `// archon-ignore-next-line [rule-name]: [justification]`
/// directly above the offending import line, respecting file indentation and comment styles.
pub fn generate_inline_ignore_action(
    uri: &Url,
    document_text: &str,
    violation: &Violation,
) -> Option<CodeAction> {
    let target_line = violation.line().unwrap_or(1).saturating_sub(1) as u32;
    let line_str = document_text
        .lines()
        .nth(target_line as usize)
        .unwrap_or("");

    let indent = detect_line_indentation(line_str);
    let comment_prefix = detect_comment_prefix(uri.path());
    let rule_name = violation_rule_id(violation);

    let comment_text = format!(
        "{}{} archon-ignore-next-line {}: temporary architectural exception\n",
        indent, comment_prefix, rule_name
    );

    let text_edit = TextEdit {
        range: Range::new(Position::new(target_line, 0), Position::new(target_line, 0)),
        new_text: comment_text,
    };

    let mut changes = HashMap::new();
    changes.insert(uri.clone(), vec![text_edit]);

    Some(CodeAction {
        title: "Suppress with archon-ignore-next-line".to_string(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: None,
        edit: Some(WorkspaceEdit {
            changes: Some(changes),
            document_changes: None,
            change_annotations: None,
        }),
        command: None,
        is_preferred: Some(false),
        disabled: None,
        data: None,
    })
}

/// Generates **Cycle Break Recommendations** providing architectural refactoring guidance.
pub fn generate_cycle_break_action(
    uri: &Url,
    document_text: &str,
    violation: &Violation,
) -> Vec<CodeAction> {
    generate_cycle_break_action_inner(uri, None, document_text, violation)
}

/// Generates **Cycle Break Recommendations** using the document's normalized relative workspace path.
pub fn generate_cycle_break_action_for_path(
    uri: &Url,
    rel_path: &str,
    document_text: &str,
    violation: &Violation,
) -> Vec<CodeAction> {
    generate_cycle_break_action_inner(uri, Some(rel_path), document_text, violation)
}

fn generate_cycle_break_action_inner(
    uri: &Url,
    rel_path: Option<&str>,
    document_text: &str,
    violation: &Violation,
) -> Vec<CodeAction> {
    let Violation::Cycle(ref c) = violation else {
        return Vec::new();
    };

    let mut actions = Vec::new();

    // Find line number in this file by comparing normalized relative paths
    let step = if let Some(rel) = rel_path {
        let norm_rel = normalize_path(rel);
        c.steps
            .iter()
            .find(|s| s.from_file.as_deref().map(normalize_path).as_deref() == Some(&norm_rel))
    } else {
        let norm_uri_path = normalize_path(uri.path());
        c.steps.iter().find(|s| {
            let Some(from) = s.from_file.as_deref() else {
                return false;
            };
            let norm_from = normalize_path(from);
            norm_uri_path == norm_from || norm_uri_path.ends_with(&format!("/{norm_from}"))
        })
    };

    let target_line = step
        .and_then(|s| s.line)
        .or_else(|| c.line())
        .unwrap_or(1)
        .saturating_sub(1) as u32;

    let line_str = document_text
        .lines()
        .nth(target_line as usize)
        .unwrap_or("");
    let indent = detect_line_indentation(line_str);
    let comment_prefix = detect_comment_prefix(uri.path());

    // 1. Generic cycle break suggestion: extract shared types to a common layer
    let extract_todo = format!(
        "{}{} archon-todo: break circular dependency by extracting shared types to a common layer\n",
        indent, comment_prefix
    );
    let mut changes_extract = HashMap::new();
    changes_extract.insert(
        uri.clone(),
        vec![TextEdit {
            range: Range::new(Position::new(target_line, 0), Position::new(target_line, 0)),
            new_text: extract_todo,
        }],
    );

    actions.push(CodeAction {
        title: "Break circular dependency: extract shared types to a common layer".to_string(),
        kind: Some(CodeActionKind::REFACTOR),
        diagnostics: None,
        edit: Some(WorkspaceEdit {
            changes: Some(changes_extract),
            document_changes: None,
            change_annotations: None,
        }),
        command: None,
        is_preferred: Some(true),
        disabled: None,
        data: None,
    });

    // 2. Specific break point suggestion if available
    if let Some(ref bp) = c.break_point {
        let break_todo = format!(
            "{}{} archon-todo: break cycle here ({}) by decoupling '{}' -> '{}'\n",
            indent, comment_prefix, bp.reason, bp.from, bp.to
        );
        let mut changes_bp = HashMap::new();
        changes_bp.insert(
            uri.clone(),
            vec![TextEdit {
                range: Range::new(Position::new(target_line, 0), Position::new(target_line, 0)),
                new_text: break_todo,
            }],
        );

        actions.push(CodeAction {
            title: format!(
                "Break cycle: decouple dependency '{}' -> '{}' ({})",
                bp.from, bp.to, bp.reason
            ),
            kind: Some(CodeActionKind::REFACTOR),
            diagnostics: None,
            edit: Some(WorkspaceEdit {
                changes: Some(changes_bp),
                document_changes: None,
                change_annotations: None,
            }),
            command: None,
            is_preferred: Some(false),
            disabled: None,
            data: None,
        });
    }

    actions
}

/// Calculates the target package's public entry point facade file or pattern.
pub fn calculate_public_facade(
    _from_file: &str,
    to_file: &str,
    violation: &Violation,
    config: Option<&ArchonConfig>,
) -> Option<String> {
    // 1. Explicit expected_facade on PublicApiViolation
    if let Violation::PublicApi(p) = violation {
        if let Some(ref facade) = p.expected_facade {
            return Some(facade.clone());
        }
    }

    let norm_to = normalize_path(to_file);

    // 2. Check if target layer has a designated facade in config
    if let Some(cfg) = config {
        for layer in &cfg.layers {
            if let Some(ref facade) = layer.facade {
                let matches_target_layer = layer.patterns.iter().any(|p| {
                    globset::Glob::new(&normalize_path(p))
                        .ok()
                        .map(|g| g.compile_matcher().is_match(&norm_to))
                        .unwrap_or(false)
                });
                if matches_target_layer {
                    return Some(facade.clone());
                }
            }
        }

        // 3. Check public_api entry_points in config
        for entry_point in &cfg.public_api.entry_points {
            let norm_entry = normalize_path(entry_point);
            if let (Some(to_pkg), Some(entry_pkg)) = (
                extract_package_root(&norm_to),
                extract_package_root(&norm_entry),
            ) {
                if to_pkg == entry_pkg {
                    return Some(norm_entry);
                }
            }
        }
    }

    // 4. Conventional internal directory check: internal/ -> enclosing entry point
    if let Some(enclosing) = get_internal_enclosing_dir(&norm_to) {
        let ext = Path::new(&norm_to)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("ts");
        let entry_filename = match ext {
            "rs" => "lib.rs",
            "py" | "pyi" => "__init__.py",
            "go" => "",
            _ => "index.ts",
        };
        let facade_path = if enclosing.is_empty() {
            entry_filename.to_string()
        } else if entry_filename.is_empty() {
            enclosing
        } else {
            format!("{}/{}", enclosing, entry_filename)
        };
        return Some(facade_path);
    }

    // 5. Monorepo package root fallback: packages/<name>/src/index.ts
    if let Some(pkg_root) = extract_package_root(&norm_to) {
        let ext = Path::new(&norm_to)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("ts");
        let facade = match ext {
            "rs" => format!("{}/src/lib.rs", pkg_root),
            "py" => format!("{}/__init__.py", pkg_root),
            _ => format!("{}/src/index.ts", pkg_root),
        };
        return Some(facade);
    }

    None
}

/// Extracts import specifier position and content from an import statement line.
pub fn extract_import_specifier(line_str: &str, _file_ext: &str) -> Option<ImportSpecifierInfo> {
    // 1. Quoted string literals: '...', "...", `...` (JavaScript, TypeScript, Go)
    let mut quote_pos = None;
    let mut in_quote = None;

    // Prefer looking for quotes after 'from ' or 'require('
    let search_start = if let Some(idx) = line_str.find("from ") {
        idx + 5
    } else if let Some(idx) = line_str.find("require(") {
        idx + 8
    } else {
        0
    };

    for (idx, ch) in line_str[search_start..].char_indices() {
        let abs_idx = search_start + idx;
        if ch == '\'' || ch == '"' || ch == '`' {
            if let Some((start, q)) = in_quote {
                if q == ch {
                    quote_pos = Some((start, abs_idx, q));
                    break;
                }
            } else {
                in_quote = Some((abs_idx, ch));
            }
        }
    }

    if let Some((start_quote, end_quote, q)) = quote_pos {
        let start_col = byte_col_to_utf16(line_str, start_quote + 1);
        let end_col = byte_col_to_utf16(line_str, end_quote);
        let path = line_str[start_quote + 1..end_quote].to_string();
        return Some(ImportSpecifierInfo {
            start_col,
            end_col,
            path,
            quote: Some(q),
        });
    }

    // 2. Python unquoted imports: 'from <module> import ...' or 'import <module>'
    let trimmed = line_str.trim_start();
    let leading_bytes = line_str.len() - trimmed.len();

    if let Some(rest) = trimmed.strip_prefix("from ") {
        if let Some((module, _)) = rest.split_once(" import") {
            let mod_trimmed = module.trim();
            if let Some(pos) = line_str.find(mod_trimmed) {
                return Some(ImportSpecifierInfo {
                    start_col: byte_col_to_utf16(line_str, pos),
                    end_col: byte_col_to_utf16(line_str, pos + mod_trimmed.len()),
                    path: mod_trimmed.to_string(),
                    quote: None,
                });
            }
        }
    } else if let Some(rest) = trimmed.strip_prefix("import ") {
        let module = rest
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_end_matches(';');
        if !module.is_empty() {
            let start_byte = leading_bytes + 7;
            return Some(ImportSpecifierInfo {
                start_col: byte_col_to_utf16(line_str, start_byte),
                end_col: byte_col_to_utf16(line_str, start_byte + module.len()),
                path: module.to_string(),
                quote: None,
            });
        }
    }

    // 3. Rust use statements: 'use <path>;' or 'pub use <path>;'
    let rust_use = trimmed
        .strip_prefix("pub use ")
        .or_else(|| trimmed.strip_prefix("use "));
    if let Some(rest) = rust_use {
        let path = rest.split(';').next().unwrap_or("").trim();
        if !path.is_empty() {
            if let Some(pos) = line_str.find(path) {
                return Some(ImportSpecifierInfo {
                    start_col: byte_col_to_utf16(line_str, pos),
                    end_col: byte_col_to_utf16(line_str, pos + path.len()),
                    path: path.to_string(),
                    quote: None,
                });
            }
        }
    }

    None
}

/// Computes the rewritten import path targeting the public facade.
pub fn compute_facade_import_path(
    from_file: &str,
    specifier: &ImportSpecifierInfo,
    target_facade: &str,
) -> String {
    let old_path = &specifier.path;
    let from_ext = Path::new(from_file)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Language-aware handling for non-JS/TS files so we never emit `index.ts` / `index.js`
    match from_ext.as_str() {
        "py" | "pyi" => {
            if let Some((base, _)) = old_path.split_once("._") {
                return base.to_string();
            }
            if let Some((base, _)) = old_path.split_once(".internal") {
                return base.to_string();
            }
            return old_path.to_string();
        }
        "rs" => {
            if let Some((crate_root, _)) = old_path.split_once("::") {
                return crate_root.to_string();
            }
            return old_path.to_string();
        }
        "go" => {
            if let Some(pos) = old_path.find("/internal/") {
                return old_path[..pos].to_string();
            }
            let norm = normalize_path(target_facade);
            if !norm.is_empty()
                && !norm.ends_with(".ts")
                && !norm.ends_with(".tsx")
                && !norm.ends_with(".js")
                && !norm.ends_with(".jsx")
            {
                return norm;
            }
            return old_path.to_string();
        }
        _ => {}
    }

    // JS/TS Pattern 1: Path contains internal directory (e.g. "./internal/helper" or "../core/src/internal/crypto")
    if let Some(pos) = old_path
        .find("/internal/")
        .or_else(|| old_path.find("internal/"))
    {
        let prefix = &old_path[..pos];
        let has_trailing_slash = prefix.ends_with('/');
        let base_prefix = if has_trailing_slash {
            prefix.to_string()
        } else if prefix.is_empty() {
            "./".to_string()
        } else {
            format!("{}/", prefix)
        };

        let ext = Path::new(old_path).extension().and_then(|s| s.to_str());

        let facade_leaf = match ext {
            Some("ts") => "index.ts",
            Some("tsx") => "index.tsx",
            Some("js") => "index.js",
            Some("jsx") => "index.jsx",
            _ => "index",
        };

        return format!("{}{}", base_prefix, facade_leaf);
    }

    // General relative path computation between from_file and target_facade for JS/TS
    let rel = compute_relative_path(from_file, target_facade);

    // Preserve original extension style (if user wrote .ts, keep .ts; if extensionless, stay extensionless)
    let old_has_ext = old_path.ends_with(".ts")
        || old_path.ends_with(".js")
        || old_path.ends_with(".tsx")
        || old_path.ends_with(".jsx");
    if old_has_ext {
        let facade_ext = Path::new(target_facade)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("ts");
        if !rel.ends_with(&format!(".{}", facade_ext)) {
            format!("{}.{}", rel, facade_ext)
        } else {
            rel
        }
    } else {
        rel
    }
}

/// Computes the relative import path from `from_file`'s parent directory to `target_file`.
pub fn compute_relative_path(from_file: &str, target_file: &str) -> String {
    let from_norm = normalize_path(from_file);
    let target_norm = normalize_path(target_file);

    let from_parts: Vec<&str> = from_norm.split('/').collect();
    let target_parts: Vec<&str> = target_norm.split('/').collect();

    let from_dir = if from_parts.len() > 1 {
        &from_parts[..from_parts.len() - 1]
    } else {
        &[] as &[&str]
    };

    let target_stem = if let Some(last) = target_parts.last() {
        if let Some((stem, _ext)) = last.rsplit_once('.') {
            stem
        } else {
            *last
        }
    } else {
        ""
    };

    let target_dir = if target_parts.len() > 1 {
        &target_parts[..target_parts.len() - 1]
    } else {
        &[] as &[&str]
    };

    let mut common = 0;
    while common < from_dir.len()
        && common < target_dir.len()
        && from_dir[common] == target_dir[common]
    {
        common += 1;
    }

    let up_count = from_dir.len() - common;
    let mut result_parts = Vec::new();

    if up_count == 0 {
        result_parts.push(".");
    } else {
        result_parts.resize(result_parts.len() + up_count, "..");
    }

    for part in &target_dir[common..] {
        result_parts.push(part);
    }

    result_parts.push(target_stem);
    result_parts.join("/")
}

/// Detects the leading indentation string of a line.
pub fn detect_line_indentation(line: &str) -> String {
    let indent_len: usize = line
        .chars()
        .take_while(|c| c.is_whitespace() && *c != '\n' && *c != '\r')
        .map(|c| c.len_utf8())
        .sum();
    line[..indent_len].to_string()
}

/// Returns the language-appropriate single-line comment prefix for a file.
pub fn detect_comment_prefix(file_path: &str) -> &'static str {
    let normalized = normalize_path(file_path);
    if normalized.ends_with(".py") || normalized.ends_with(".pyi") {
        "#"
    } else {
        "//"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_line_indentation() {
        assert_eq!(detect_line_indentation("    import foo"), "    ");
        assert_eq!(detect_line_indentation("\t\timport foo"), "\t\t");
        assert_eq!(detect_line_indentation("import foo"), "");
    }

    #[test]
    fn test_detect_comment_prefix() {
        assert_eq!(detect_comment_prefix("src/domain/service.ts"), "//");
        assert_eq!(detect_comment_prefix("src/domain/service.py"), "#");
        assert_eq!(detect_comment_prefix("src/domain/service.go"), "//");
        assert_eq!(detect_comment_prefix("src/domain/service.rs"), "//");
    }

    #[test]
    fn test_extract_import_specifier_typescript() {
        let line = "import { Foo } from '../infra/db/client';";
        let info = extract_import_specifier(line, "ts").expect("specifier extracted");
        assert_eq!(info.path, "../infra/db/client");
        assert_eq!(info.quote, Some('\''));
        assert_eq!(
            &line[info.start_col as usize..info.end_col as usize],
            "../infra/db/client"
        );

        let line_double = "import { Bar } from \"./internal/helper\";";
        let info_double = extract_import_specifier(line_double, "ts").expect("specifier extracted");
        assert_eq!(info_double.path, "./internal/helper");
        assert_eq!(info_double.quote, Some('"'));
        assert_eq!(
            &line_double[info_double.start_col as usize..info_double.end_col as usize],
            "./internal/helper"
        );
    }

    #[test]
    fn test_extract_import_specifier_python() {
        let line = "from services.auth._internal import hash_password";
        let info = extract_import_specifier(line, "py").expect("specifier extracted");
        assert_eq!(info.path, "services.auth._internal");
        assert_eq!(info.quote, None);
        assert_eq!(
            &line[info.start_col as usize..info.end_col as usize],
            "services.auth._internal"
        );
    }

    #[test]
    fn test_compute_relative_path() {
        assert_eq!(
            compute_relative_path("src/domain/order.ts", "src/infra/index.ts"),
            "../infra/index"
        );
        assert_eq!(
            compute_relative_path("packages/app/src/main.ts", "packages/core/src/index.ts"),
            "../../core/src/index"
        );
        assert_eq!(
            compute_relative_path("src/core/client.ts", "src/core/index.ts"),
            "./index"
        );
    }

    #[test]
    fn test_compute_facade_import_path_internal_dir() {
        let specifier = ImportSpecifierInfo {
            start_col: 20,
            end_col: 37,
            path: "./internal/helper".to_string(),
            quote: Some('\''),
        };
        let rewritten =
            compute_facade_import_path("src/core/client.ts", &specifier, "src/core/index.ts");
        assert_eq!(rewritten, "./index");

        let specifier_deep = ImportSpecifierInfo {
            start_col: 20,
            end_col: 55,
            path: "../packages/core/src/internal/crypto".to_string(),
            quote: Some('\''),
        };
        let rewritten_deep = compute_facade_import_path(
            "packages/app/src/main.ts",
            &specifier_deep,
            "packages/core/src/index.ts",
        );
        assert_eq!(rewritten_deep, "../packages/core/src/index");
    }

    #[test]
    fn test_cursor_proximity_check() {
        let diag_range = Range::new(Position::new(5, 0), Position::new(5, 40));

        // Cursor on same line
        assert!(is_cursor_near_range(
            &Range::new(Position::new(5, 10), Position::new(5, 10)),
            &diag_range
        ));
        // Cursor 1 line above
        assert!(is_cursor_near_range(
            &Range::new(Position::new(4, 0), Position::new(4, 0)),
            &diag_range
        ));
        // Cursor 1 line below
        assert!(is_cursor_near_range(
            &Range::new(Position::new(6, 0), Position::new(6, 0)),
            &diag_range
        ));
        // Cursor far away (line 15)
        assert!(!is_cursor_near_range(
            &Range::new(Position::new(15, 0), Position::new(15, 0)),
            &diag_range
        ));
        // Cursor far away (line 0)
        assert!(!is_cursor_near_range(
            &Range::new(Position::new(0, 0), Position::new(0, 0)),
            &diag_range
        ));
    }

    #[test]
    fn test_detect_line_indentation_unicode_whitespace() {
        assert_eq!(
            detect_line_indentation("\u{00A0}\u{3000}import x"),
            "\u{00A0}\u{3000}"
        );
    }

    #[test]
    fn test_compute_facade_import_path_non_js_languages() {
        let go_spec = ImportSpecifierInfo {
            start_col: 0,
            end_col: 32,
            path: "github.com/acme/svc/internal/db".to_string(),
            quote: Some('"'),
        };
        assert_eq!(
            compute_facade_import_path("cmd/main.go", &go_spec, "github.com/acme/svc"),
            "github.com/acme/svc"
        );

        let rs_spec = ImportSpecifierInfo {
            start_col: 0,
            end_col: 18,
            path: "storage::raw_block".to_string(),
            quote: None,
        };
        assert_eq!(
            compute_facade_import_path("src/lib.rs", &rs_spec, "src/storage/mod.rs"),
            "storage"
        );

        let py_spec = ImportSpecifierInfo {
            start_col: 0,
            end_col: 23,
            path: "services.auth._internal".to_string(),
            quote: None,
        };
        assert_eq!(
            compute_facade_import_path("src/app.py", &py_spec, "src/services/auth/__init__.py"),
            "services.auth"
        );
    }

    #[test]
    fn test_facade_reroute_skips_boundary_violation() {
        let uri = Url::parse("file:///workspace/src/domain/a.ts").unwrap();
        let violation = Violation::Boundary(
            archon_core::rules::violation::BoundaryViolation::new(
                "domain",
                "infra",
                "src/domain/a.ts",
                archon_core::config::RuleSeverity::Error,
                "forbidden",
            )
            .with_to_file("src/infra/internal/db.ts")
            .with_coordinates(1, 1),
        );
        let text = "import { Db } from '../infra/internal/db';\n";
        assert!(generate_facade_reroute_action(&uri, text, &violation, None, None).is_none());
    }
}
