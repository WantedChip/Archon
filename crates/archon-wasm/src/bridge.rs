//! Type conversion, module path resolution, and in-memory parsing bridges for WebAssembly.
//!
//! Provides fast, pure-Rust AST entity extraction, dependency import resolution,
//! and JavaScript serialization bridges with 100% `wasm32-unknown-unknown` compatibility.

use std::collections::HashMap;

use archon_core::rules::normalize_path;
use archon_core::types::{
    DependencyKind, EntityKind, EntityNode, ImpactReport, Position, Span, Visibility,
};
use archon_core::{DetectedCycle, Violation};
use wasm_bindgen::JsValue;

/// Converts any displayable error into a `wasm_bindgen::JsValue`.
#[cfg(target_arch = "wasm32")]
pub fn to_js_error(err: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&err.to_string())
}

/// Converts any displayable error into a `wasm_bindgen::JsValue` on native targets without JS engine.
#[cfg(not(target_arch = "wasm32"))]
pub fn to_js_error(_err: impl std::fmt::Display) -> JsValue {
    JsValue::NULL
}

/// Serializes any Serde-compatible Rust data structure into a JavaScript `JsValue`.
#[cfg(target_arch = "wasm32")]
pub fn to_js_value<T: serde::Serialize>(value: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(value).map_err(to_js_error)
}

/// Serializes any Serde-compatible Rust data structure on native targets without JS engine.
#[cfg(not(target_arch = "wasm32"))]
pub fn to_js_value<T: serde::Serialize>(_value: &T) -> Result<JsValue, JsValue> {
    Ok(JsValue::NULL)
}

/// Serializes a slice of architectural violations into a JavaScript array of violation objects.
pub fn violations_to_js(violations: &[Violation]) -> Result<JsValue, JsValue> {
    to_js_value(&violations)
}

/// Serializes a slice of detected circular dependency loops into a JavaScript array of cycle objects.
pub fn cycles_to_js(cycles: &[DetectedCycle]) -> Result<JsValue, JsValue> {
    to_js_value(&cycles)
}

/// Serializes a blast-radius reachability impact report into a JavaScript object.
pub fn impact_to_js(report: &ImpactReport) -> Result<JsValue, JsValue> {
    to_js_value(report)
}

/// Parsed file representations extracted in-memory without native C Tree-Sitter grammars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFile {
    /// Declared AST syntactic entities (classes, interfaces, functions, structs, enums, variables).
    pub entities: Vec<EntityNode>,
    /// Outbound resolved dependencies: `(resolved_target_path, kind, span)`.
    pub dependencies: Vec<(String, DependencyKind, Option<Span>)>,
}

/// Parses source code in-memory and resolves import targets against the virtual workspace.
pub fn parse_file_content(
    file_path: &str,
    content: &str,
    virtual_files: &HashMap<String, String>,
) -> ParsedFile {
    let normalized = normalize_path(file_path);
    let ext = normalized
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => {
            parse_typescript_like(&normalized, content, virtual_files)
        }
        "py" | "pyi" => parse_python(&normalized, content, virtual_files),
        "go" => parse_go(&normalized, content, virtual_files),
        "rs" => parse_rust(&normalized, content, virtual_files),
        _ => parse_typescript_like(&normalized, content, virtual_files),
    }
}

/// Resolves a raw module specifier to a canonical file path in the virtual file system.
pub fn resolve_import_path(
    from_file: &str,
    raw_target: &str,
    virtual_files: &HashMap<String, String>,
) -> String {
    let trimmed = raw_target.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let dir = if let Some(idx) = from_file.rfind('/') {
        &from_file[..idx]
    } else {
        ""
    };

    if trimmed.starts_with("./") || trimmed.starts_with("../") {
        let mut dir_parts: Vec<&str> = if dir.is_empty() {
            Vec::new()
        } else {
            dir.split('/').filter(|s| !s.is_empty()).collect()
        };

        for part in trimmed.split('/') {
            match part {
                "." | "" => {}
                ".." => {
                    dir_parts.pop();
                }
                seg => {
                    dir_parts.push(seg);
                }
            }
        }

        let candidate_base = dir_parts.join("/");

        // 1. Check exact match in virtual files
        if virtual_files.contains_key(&candidate_base) {
            return candidate_base;
        }

        // 2. Check candidate extensions
        for ext in &[
            ".ts",
            ".tsx",
            ".js",
            ".jsx",
            "/index.ts",
            "/index.tsx",
            "/index.js",
            ".py",
            "/__init__.py",
            ".go",
            ".rs",
            "/mod.rs",
        ] {
            let with_ext = format!("{}{}", candidate_base, ext);
            if virtual_files.contains_key(&with_ext) {
                return with_ext;
            }
        }

        // 3. Fallback when target is not yet loaded in virtual files
        if candidate_base.contains('.') {
            candidate_base
        } else if from_file.ends_with(".ts") || from_file.ends_with(".tsx") {
            format!("{}.ts", candidate_base)
        } else if from_file.ends_with(".js") || from_file.ends_with(".jsx") {
            format!("{}.js", candidate_base)
        } else if from_file.ends_with(".py") || from_file.ends_with(".pyi") {
            format!("{}.py", candidate_base)
        } else if from_file.ends_with(".go") {
            format!("{}.go", candidate_base)
        } else if from_file.ends_with(".rs") {
            format!("{}.rs", candidate_base)
        } else {
            candidate_base
        }
    } else if let Some(stripped) = trimmed.strip_prefix("@/") {
        // Path alias convention: `@/domain/user` -> `src/domain/user`
        let candidate_src = format!("src/{}", stripped);
        if virtual_files.contains_key(&candidate_src) {
            return candidate_src;
        }
        for ext in &[".ts", ".tsx", ".js", ".jsx", "/index.ts"] {
            let with_ext = format!("{}{}", candidate_src, ext);
            if virtual_files.contains_key(&with_ext) {
                return with_ext;
            }
        }
        if candidate_src.contains('.') {
            candidate_src
        } else {
            format!("{}.ts", candidate_src)
        }
    } else if from_file.ends_with(".py") || from_file.ends_with(".pyi") {
        // Python dotted package imports: e.g. `domain.user`
        let as_path = trimmed.replace('.', "/");
        if virtual_files.contains_key(&as_path) {
            return as_path;
        }
        let py_ext = format!("{}.py", as_path);
        if virtual_files.contains_key(&py_ext) {
            return py_ext;
        }
        let init_ext = format!("{}/__init__.py", as_path);
        if virtual_files.contains_key(&init_ext) {
            return init_ext;
        }
        let src_ext = format!("src/{}.py", as_path);
        if virtual_files.contains_key(&src_ext) {
            return src_ext;
        }
        py_ext
    } else if from_file.ends_with(".rs") && trimmed.starts_with("crate::") {
        // Rust crate-relative module imports: e.g. `crate::domain::user`
        let stripped = trimmed.trim_start_matches("crate::");
        let as_path = stripped.replace("::", "/");
        let src_ext = format!("src/{}.rs", as_path);
        if virtual_files.contains_key(&src_ext) {
            return src_ext;
        }
        let direct_ext = format!("{}.rs", as_path);
        if virtual_files.contains_key(&direct_ext) {
            return direct_ext;
        }
        src_ext
    } else {
        // External package or direct path reference
        trimmed.to_string()
    }
}

/// Extracts text inside matching quotes (`'`, `"`, or `` ` ``) starting at or after `start_idx`.
fn extract_quoted_string(line: &str, start_idx: usize) -> Option<(String, usize, usize)> {
    if start_idx >= line.len() {
        return None;
    }
    let slice = &line[start_idx..];
    let mut in_quote = false;
    let mut quote_char = ' ';
    let mut start_col = 0;
    let mut result = String::new();

    for (rel_idx, c) in slice.char_indices() {
        let abs_idx = start_idx + rel_idx;
        if in_quote {
            if c == quote_char {
                return Some((result, start_col + 1, abs_idx + 1));
            }
            result.push(c);
        } else if c == '\'' || c == '"' || c == '`' {
            in_quote = true;
            quote_char = c;
            start_col = abs_idx;
        }
    }
    None
}

/// Extracts the first alphanumeric/underscore identifier token from `s`.
fn extract_identifier(s: &str) -> Option<&str> {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let byte_len: usize = trimmed
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
        .map(|c| c.len_utf8())
        .sum();
    if byte_len > 0 {
        Some(&trimmed[..byte_len])
    } else {
        None
    }
}

/// Finds `pattern` in `line` outside quoted string literals and trailing line comments.
fn find_code_substring(line: &str, pattern: &str) -> Option<usize> {
    let mut in_quote: Option<char> = None;
    let mut escaped = false;
    let mut chars = line.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        if let Some(q) = in_quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                in_quote = None;
            }
            continue;
        }

        if ch == '/' && chars.peek().is_some_and(|&(_, next)| next == '/') {
            return None;
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            in_quote = Some(ch);
            continue;
        }
        if line[idx..].starts_with(pattern) {
            return Some(idx);
        }
    }
    None
}

/// Finds the 1-based column of `name` occurring after `keyword` in `line`.
fn find_name_col_after_keyword(line: &str, keyword: &str, name: &str) -> usize {
    if let Some(kw_idx) = line.find(keyword) {
        let search_start = kw_idx + keyword.len();
        if let Some(rel) = line[search_start..].find(name) {
            return search_start + rel + 1;
        }
    }
    line.find(name).unwrap_or(0) + 1
}

/// Strips a trailing `\r\n` or `\n` from a `split_inclusive('\n')` segment, returning `(line, raw_len)`.
fn split_line_and_len(raw_line: &str) -> (&str, usize) {
    let raw_len = raw_line.len();
    let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    (line, raw_len)
}

/// Fast in-memory parser for TypeScript, JavaScript, TSX, JSX, MJS, and CJS source code.
fn parse_typescript_like(
    file_path: &str,
    content: &str,
    virtual_files: &HashMap<String, String>,
) -> ParsedFile {
    let mut entities = Vec::new();
    let mut dependencies = Vec::new();

    let mut byte_offset = 0;
    let mut pending_multiline_import: Option<(String, usize, usize)> = None;

    for (line_idx, raw_line) in content.split_inclusive('\n').enumerate() {
        let (line, raw_len) = split_line_and_len(raw_line);
        let line_num = line_idx + 1;
        let line_len = line.len();
        let trimmed = line.trim();

        // 1. Multi-line import accumulation
        if let Some((mut accumulated, start_line, start_col)) = pending_multiline_import.take() {
            accumulated.push(' ');
            accumulated.push_str(trimmed);
            if accumulated.contains(" from ")
                || accumulated.contains(';')
                || accumulated.contains('\'')
                || accumulated.contains('"')
            {
                if let Some((target, _, _)) = extract_quoted_string(&accumulated, 0) {
                    let is_type_only = accumulated.starts_with("import type")
                        || accumulated.starts_with("export type")
                        || accumulated.contains("type {");
                    let kind = if is_type_only {
                        DependencyKind::TypeOnlyImport
                    } else {
                        DependencyKind::RuntimeImport
                    };
                    let span = Span::new(
                        Position::new(start_line, start_col, byte_offset),
                        Position::new(line_num, line_len.max(1), byte_offset + line_len),
                    );
                    let resolved = resolve_import_path(file_path, &target, virtual_files);
                    dependencies.push((resolved, kind, Some(span)));
                }
            } else {
                pending_multiline_import = Some((accumulated, start_line, start_col));
            }
            byte_offset += raw_len;
            continue;
        }

        // Skip comments and empty lines
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
        {
            byte_offset += raw_len;
            continue;
        }

        // 2. Import & Export Dependency Extraction
        if trimmed.starts_with("import ") || trimmed.starts_with("export ") {
            if trimmed.contains(" from ") {
                let from_idx = line.find(" from ").unwrap();
                if let Some((target, start_col, end_col)) =
                    extract_quoted_string(line, from_idx + 5)
                {
                    let is_type_only = trimmed.starts_with("import type ")
                        || trimmed.starts_with("export type ")
                        || trimmed.contains("{ type ")
                        || trimmed.contains("{type ");
                    let kind = if is_type_only {
                        DependencyKind::TypeOnlyImport
                    } else {
                        DependencyKind::RuntimeImport
                    };
                    let span = Span::new(
                        Position::new(
                            line_num,
                            start_col,
                            byte_offset + start_col.saturating_sub(1),
                        ),
                        Position::new(line_num, end_col, byte_offset + end_col.saturating_sub(1)),
                    );
                    let resolved = resolve_import_path(file_path, &target, virtual_files);
                    dependencies.push((resolved, kind, Some(span)));
                }
            } else if trimmed.starts_with("import ") {
                if let Some((target, start_col, end_col)) = extract_quoted_string(line, 6) {
                    let span = Span::new(
                        Position::new(
                            line_num,
                            start_col,
                            byte_offset + start_col.saturating_sub(1),
                        ),
                        Position::new(line_num, end_col, byte_offset + end_col.saturating_sub(1)),
                    );
                    let resolved = resolve_import_path(file_path, &target, virtual_files);
                    dependencies.push((resolved, DependencyKind::RuntimeImport, Some(span)));
                } else if !trimmed.contains(';') {
                    // Start of multi-line import
                    let col = line.find("import").unwrap_or(0) + 1;
                    pending_multiline_import = Some((trimmed.to_string(), line_num, col));
                }
            }
        }

        // 3. Dynamic imports `import('...')`
        if let Some(dyn_idx) = find_code_substring(line, "import(") {
            if let Some((target, start_col, end_col)) = extract_quoted_string(line, dyn_idx + 7) {
                let span = Span::new(
                    Position::new(
                        line_num,
                        start_col,
                        byte_offset + start_col.saturating_sub(1),
                    ),
                    Position::new(line_num, end_col, byte_offset + end_col.saturating_sub(1)),
                );
                let resolved = resolve_import_path(file_path, &target, virtual_files);
                dependencies.push((resolved, DependencyKind::DynamicImport, Some(span)));
            }
        }

        // 4. CommonJS `require('...')`
        if let Some(req_idx) = find_code_substring(line, "require(") {
            if let Some((target, start_col, end_col)) = extract_quoted_string(line, req_idx + 8) {
                let span = Span::new(
                    Position::new(
                        line_num,
                        start_col,
                        byte_offset + start_col.saturating_sub(1),
                    ),
                    Position::new(line_num, end_col, byte_offset + end_col.saturating_sub(1)),
                );
                let resolved = resolve_import_path(file_path, &target, virtual_files);
                dependencies.push((resolved, DependencyKind::RuntimeImport, Some(span)));
            }
        }

        // 5. Syntactic Entity Extraction (Classes, Interfaces, Functions, Enums, Types, Variables)
        let is_exported = trimmed.starts_with("export ");
        let decl_slice = if is_exported {
            trimmed
                .trim_start_matches("export ")
                .trim_start_matches("default ")
                .trim_start()
        } else {
            trimmed
        };

        let entity_match: Option<(&str, &str, EntityKind)> =
            if let Some(rest) = decl_slice.strip_prefix("class ") {
                extract_identifier(rest).map(|id| ("class ", id, EntityKind::Class))
            } else if let Some(rest) = decl_slice.strip_prefix("interface ") {
                extract_identifier(rest).map(|id| ("interface ", id, EntityKind::Interface))
            } else if let Some(rest) = decl_slice.strip_prefix("type ") {
                extract_identifier(rest).map(|id| ("type ", id, EntityKind::Interface))
            } else if let Some(rest) = decl_slice.strip_prefix("enum ") {
                extract_identifier(rest).map(|id| ("enum ", id, EntityKind::Enum))
            } else if let Some(rest) = decl_slice.strip_prefix("function ") {
                extract_identifier(rest).map(|id| ("function ", id, EntityKind::Function))
            } else if let Some(rest) = decl_slice.strip_prefix("async function ") {
                extract_identifier(rest).map(|id| ("async function ", id, EntityKind::Function))
            } else if let Some(rest) = decl_slice.strip_prefix("const ") {
                extract_identifier(rest).map(|id| ("const ", id, EntityKind::Variable))
            } else if let Some(rest) = decl_slice.strip_prefix("let ") {
                extract_identifier(rest).map(|id| ("let ", id, EntityKind::Variable))
            } else if let Some(rest) = decl_slice.strip_prefix("var ") {
                extract_identifier(rest).map(|id| ("var ", id, EntityKind::Variable))
            } else {
                None
            };

        if let Some((kw, name, kind)) = entity_match {
            if !name.is_empty() {
                let col = find_name_col_after_keyword(line, kw, name);
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(
                        line_num,
                        col + name.len(),
                        byte_offset + col.saturating_sub(1) + name.len(),
                    ),
                );
                let visibility = if is_exported {
                    Visibility::Public
                } else {
                    Visibility::Private
                };
                let entity_id = format!("{}::{}", file_path, name);
                entities.push(EntityNode::new(entity_id, name, kind, span, visibility));
            }
        }

        byte_offset += raw_len;
    }

    ParsedFile {
        entities,
        dependencies,
    }
}

/// Fast in-memory parser for Python source code (`.py`, `.pyi`).
fn parse_python(
    file_path: &str,
    content: &str,
    virtual_files: &HashMap<String, String>,
) -> ParsedFile {
    let mut entities = Vec::new();
    let mut dependencies = Vec::new();

    let mut byte_offset = 0;
    let mut in_type_checking = false;
    let mut type_checking_indent = 0;

    for (line_idx, raw_line) in content.split_inclusive('\n').enumerate() {
        let (line, raw_len) = split_line_and_len(raw_line);
        let line_num = line_idx + 1;
        let line_len = line.len();
        let trimmed = line.trim();

        let indent = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        if in_type_checking && indent <= type_checking_indent && !trimmed.is_empty() {
            in_type_checking = false;
        }

        if trimmed.starts_with("if TYPE_CHECKING:")
            || trimmed.starts_with("if typing.TYPE_CHECKING:")
        {
            in_type_checking = true;
            type_checking_indent = indent;
            byte_offset += raw_len;
            continue;
        }

        // Skip comments and empty lines
        if trimmed.is_empty() || trimmed.starts_with('#') {
            byte_offset += raw_len;
            continue;
        }

        // 1. Dependency imports: `from <module> import <items>`
        if trimmed.starts_with("from ") {
            if let Some(import_kw_idx) = trimmed.find(" import ") {
                let raw_mod = trimmed[5..import_kw_idx].trim();
                let col = line.find("from ").unwrap_or(0) + 1;
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(line_num, line_len.max(1), byte_offset + line_len),
                );
                let kind = if in_type_checking {
                    DependencyKind::TypeOnlyImport
                } else {
                    DependencyKind::RuntimeImport
                };
                let resolved = resolve_import_path(file_path, raw_mod, virtual_files);
                dependencies.push((resolved, kind, Some(span)));
            }
        } else if trimmed.starts_with("import ") {
            // `import module [as alias]`
            let mod_part = trimmed.trim_start_matches("import ").trim();
            for item in mod_part.split(',') {
                let single_mod = item.split_whitespace().next().unwrap_or("").trim();
                if !single_mod.is_empty() {
                    let col = find_name_col_after_keyword(line, "import ", single_mod);
                    let span = Span::new(
                        Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                        Position::new(
                            line_num,
                            col + single_mod.len(),
                            byte_offset + col.saturating_sub(1) + single_mod.len(),
                        ),
                    );
                    let kind = if in_type_checking {
                        DependencyKind::TypeOnlyImport
                    } else {
                        DependencyKind::RuntimeImport
                    };
                    let resolved = resolve_import_path(file_path, single_mod, virtual_files);
                    dependencies.push((resolved, kind, Some(span)));
                }
            }
        }

        // 2. Entities: classes and functions
        let entity_match: Option<(&str, &str, EntityKind)> =
            if let Some(rest) = trimmed.strip_prefix("class ") {
                extract_identifier(rest).map(|id| ("class ", id, EntityKind::Class))
            } else if let Some(rest) = trimmed.strip_prefix("def ") {
                let kind = if indent > 0 {
                    EntityKind::Method
                } else {
                    EntityKind::Function
                };
                extract_identifier(rest).map(|id| ("def ", id, kind))
            } else if let Some(rest) = trimmed.strip_prefix("async def ") {
                let kind = if indent > 0 {
                    EntityKind::Method
                } else {
                    EntityKind::Function
                };
                extract_identifier(rest).map(|id| ("async def ", id, kind))
            } else {
                None
            };

        if let Some((kw, name, kind)) = entity_match {
            if !name.is_empty() {
                let col = find_name_col_after_keyword(line, kw, name);
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(
                        line_num,
                        col + name.len(),
                        byte_offset + col.saturating_sub(1) + name.len(),
                    ),
                );
                let visibility = if name.starts_with('_') && !name.starts_with("__") {
                    Visibility::Private
                } else {
                    Visibility::Public
                };
                let entity_id = format!("{}::{}", file_path, name);
                entities.push(EntityNode::new(entity_id, name, kind, span, visibility));
            }
        }

        byte_offset += raw_len;
    }

    ParsedFile {
        entities,
        dependencies,
    }
}

/// Fast in-memory parser for Go source code (`.go`).
fn parse_go(file_path: &str, content: &str, virtual_files: &HashMap<String, String>) -> ParsedFile {
    let mut entities = Vec::new();
    let mut dependencies = Vec::new();

    let mut byte_offset = 0;
    let mut in_import_block = false;

    for (line_idx, raw_line) in content.split_inclusive('\n').enumerate() {
        let (line, raw_len) = split_line_and_len(raw_line);
        let line_num = line_idx + 1;
        let trimmed = line.trim();

        if in_import_block {
            if trimmed == ")" {
                in_import_block = false;
                byte_offset += raw_len;
                continue;
            }
            if let Some((target, start_col, end_col)) = extract_quoted_string(line, 0) {
                let span = Span::new(
                    Position::new(
                        line_num,
                        start_col,
                        byte_offset + start_col.saturating_sub(1),
                    ),
                    Position::new(line_num, end_col, byte_offset + end_col.saturating_sub(1)),
                );
                let resolved = resolve_import_path(file_path, &target, virtual_files);
                dependencies.push((resolved, DependencyKind::RuntimeImport, Some(span)));
            }
            byte_offset += raw_len;
            continue;
        }

        if trimmed == "import (" {
            in_import_block = true;
            byte_offset += raw_len;
            continue;
        }

        if trimmed.starts_with("import ") {
            if let Some((target, start_col, end_col)) = extract_quoted_string(line, 7) {
                let span = Span::new(
                    Position::new(
                        line_num,
                        start_col,
                        byte_offset + start_col.saturating_sub(1),
                    ),
                    Position::new(line_num, end_col, byte_offset + end_col.saturating_sub(1)),
                );
                let resolved = resolve_import_path(file_path, &target, virtual_files);
                dependencies.push((resolved, DependencyKind::RuntimeImport, Some(span)));
            }
        }

        // Entities: functions, methods, structs, interfaces
        let entity_match: Option<(&str, &str, EntityKind)> =
            if let Some(rest) = trimmed.strip_prefix("func ") {
                let after_func = rest.trim_start();
                if let Some(after_paren) = after_func.strip_prefix('(') {
                    // Method with receiver: `func (r *Recv) MethodName(...)`
                    if let Some(close_paren) = after_paren.find(')') {
                        extract_identifier(&after_paren[close_paren + 1..])
                            .map(|id| (") ", id, EntityKind::Method))
                    } else {
                        None
                    }
                } else {
                    extract_identifier(after_func).map(|id| ("func ", id, EntityKind::Function))
                }
            } else if let Some(rest) = trimmed.strip_prefix("type ") {
                let after_type = rest.trim_start();
                if let Some(id) = extract_identifier(after_type) {
                    let rest = after_type[id.len()..].trim_start();
                    let kind = if rest.starts_with("interface") {
                        EntityKind::Interface
                    } else {
                        EntityKind::Struct
                    };
                    Some(("type ", id, kind))
                } else {
                    None
                }
            } else {
                None
            };

        if let Some((kw, name, kind)) = entity_match {
            if !name.is_empty() {
                let col = find_name_col_after_keyword(line, kw, name);
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(
                        line_num,
                        col + name.len(),
                        byte_offset + col.saturating_sub(1) + name.len(),
                    ),
                );
                let visibility = if name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    Visibility::Public
                } else {
                    Visibility::Private
                };
                let entity_id = format!("{}::{}", file_path, name);
                entities.push(EntityNode::new(entity_id, name, kind, span, visibility));
            }
        }

        byte_offset += raw_len;
    }

    ParsedFile {
        entities,
        dependencies,
    }
}

/// Fast in-memory parser for Rust source code (`.rs`).
fn parse_rust(
    file_path: &str,
    content: &str,
    virtual_files: &HashMap<String, String>,
) -> ParsedFile {
    let mut entities = Vec::new();
    let mut dependencies = Vec::new();

    let mut byte_offset = 0;

    for (line_idx, raw_line) in content.split_inclusive('\n').enumerate() {
        let (line, raw_len) = split_line_and_len(raw_line);
        let line_num = line_idx + 1;
        let trimmed = line.trim();

        // Skip comments and empty lines
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
        {
            byte_offset += raw_len;
            continue;
        }

        // 1. Module and use imports
        if trimmed.starts_with("use ")
            || trimmed.starts_with("pub use ")
            || trimmed.starts_with("pub(crate) use ")
        {
            let use_part = if let Some(idx) = trimmed.find("use ") {
                &trimmed[idx + 4..]
            } else {
                trimmed
            };
            let cleaned = use_part.trim_end_matches(';').trim();
            let target_mod = if let Some(brace_idx) = cleaned.find('{') {
                cleaned[..brace_idx].trim_end_matches("::").trim()
            } else {
                cleaned
            };

            if !target_mod.is_empty() {
                let col = find_name_col_after_keyword(line, "use ", target_mod);
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(
                        line_num,
                        col + target_mod.len(),
                        byte_offset + col.saturating_sub(1) + target_mod.len(),
                    ),
                );
                let resolved = resolve_import_path(file_path, target_mod, virtual_files);
                dependencies.push((resolved, DependencyKind::RuntimeImport, Some(span)));
            }
        } else if trimmed.starts_with("mod ") || trimmed.starts_with("pub mod ") {
            let mod_part = if let Some(idx) = trimmed.find("mod ") {
                &trimmed[idx + 4..]
            } else {
                trimmed
            };
            let mod_name = mod_part.trim_end_matches(';').trim();
            if let Some(name) = extract_identifier(mod_name) {
                let col = find_name_col_after_keyword(line, "mod ", name);
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(
                        line_num,
                        col + name.len(),
                        byte_offset + col.saturating_sub(1) + name.len(),
                    ),
                );
                let rel_target = format!("./{}", name);
                let resolved = resolve_import_path(file_path, &rel_target, virtual_files);
                dependencies.push((resolved, DependencyKind::RuntimeImport, Some(span)));
            }
        }

        // 2. Entities: struct, enum, trait, fn, type
        let is_pub = trimmed.starts_with("pub ");
        let is_internal = trimmed.starts_with("pub(crate) ") || trimmed.starts_with("pub(super) ");
        let decl_slice = if let Some(rest) = trimmed.strip_prefix("pub ") {
            rest.trim_start()
        } else if is_internal {
            if let Some(close_paren) = trimmed.find(')') {
                trimmed[close_paren + 1..].trim_start()
            } else {
                trimmed
            }
        } else {
            trimmed
        };

        let entity_match: Option<(&str, &str, EntityKind)> =
            if let Some(rest) = decl_slice.strip_prefix("struct ") {
                extract_identifier(rest).map(|id| ("struct ", id, EntityKind::Struct))
            } else if let Some(rest) = decl_slice.strip_prefix("enum ") {
                extract_identifier(rest).map(|id| ("enum ", id, EntityKind::Enum))
            } else if let Some(rest) = decl_slice.strip_prefix("trait ") {
                extract_identifier(rest).map(|id| ("trait ", id, EntityKind::Interface))
            } else if let Some(rest) = decl_slice.strip_prefix("type ") {
                extract_identifier(rest).map(|id| ("type ", id, EntityKind::Struct))
            } else if let Some(rest) = decl_slice.strip_prefix("fn ") {
                extract_identifier(rest).map(|id| ("fn ", id, EntityKind::Function))
            } else if let Some(rest) = decl_slice.strip_prefix("async fn ") {
                extract_identifier(rest).map(|id| ("async fn ", id, EntityKind::Function))
            } else {
                None
            };

        if let Some((kw, name, kind)) = entity_match {
            if !name.is_empty() {
                let col = find_name_col_after_keyword(line, kw, name);
                let span = Span::new(
                    Position::new(line_num, col, byte_offset + col.saturating_sub(1)),
                    Position::new(
                        line_num,
                        col + name.len(),
                        byte_offset + col.saturating_sub(1) + name.len(),
                    ),
                );
                let visibility = if is_pub {
                    Visibility::Public
                } else if is_internal {
                    Visibility::Internal
                } else {
                    Visibility::Private
                };
                let entity_id = format!("{}::{}", file_path, name);
                entities.push(EntityNode::new(entity_id, name, kind, span, visibility));
            }
        }

        byte_offset += raw_len;
    }

    ParsedFile {
        entities,
        dependencies,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_identifier_unicode() {
        assert_eq!(extract_identifier("café = 1;"), Some("café"));
        assert_eq!(extract_identifier("  überValue: string"), Some("überValue"));
        assert_eq!(extract_identifier("αβγ()"), Some("αβγ"));
        assert_eq!(extract_identifier("   "), None);
    }

    #[test]
    fn test_parse_typescript_utf8_and_crlf_and_strings() {
        let mut files = HashMap::new();
        let content =
            "const café = 1;\r\nconst note = \"import('./fake')\";\r\nimport { A } from './a';\r\n";
        files.insert("src/main.ts".to_string(), content.to_string());
        files.insert("src/a.ts".to_string(), "export class A {}".to_string());

        let parsed = parse_file_content("src/main.ts", content, &files);
        assert!(parsed.entities.iter().any(|e| e.name == "café"));
        assert_eq!(parsed.dependencies.len(), 1);
        assert_eq!(parsed.dependencies[0].0, "src/a.ts");
        let span = parsed.dependencies[0].2.unwrap();
        assert_eq!(span.start.line, 3);
        let expected_offset = "const café = 1;\r\nconst note = \"import('./fake')\";\r\n".len();
        assert!(span.start.byte_offset >= expected_offset);
    }
}
