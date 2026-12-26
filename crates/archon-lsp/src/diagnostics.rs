//! Diagnostic conversion, formatting, and publication for Archon Language Server Protocol.
//!
//! Converts architectural rule violations ([`Violation`]) from `archon-core`
//! into standard LSP [`Diagnostic`] structures with exact 0-based ranges,
//! appropriate severities, remediation hints, and cycle path related information.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use archon_core::config::RuleSeverity;
use archon_core::rules::violation::Violation;
use archon_core::types::Span;
use tower_lsp::lsp_types::*;

/// Converts a 0-based UTF-8 byte column within a single line to a 0-based UTF-16 code unit offset.
#[inline]
pub fn byte_col_to_utf16(line: &str, byte_col: usize) -> u32 {
    let mut col = byte_col.min(line.len());
    while col > 0 && !line.is_char_boundary(col) {
        col -= 1;
    }
    line[..col].encode_utf16().count() as u32
}

/// Converts a 0-based UTF-16 code unit offset within a single line to a 0-based UTF-8 byte offset.
#[inline]
pub fn utf16_to_byte_col(line: &str, utf16_col: u32) -> usize {
    let mut units = 0u32;
    for (byte_idx, ch) in line.char_indices() {
        if units >= utf16_col {
            return byte_idx;
        }
        units += ch.len_utf16() as u32;
    }
    line.len()
}

/// Converts a 1-based Archon line and column to a 0-based LSP [`Position`].
///
/// When source text is available, prefer [`position_to_lsp_position_in_text`] so that
/// columns are converted from UTF-8 bytes to UTF-16 code units.
#[inline]
pub fn position_to_lsp_position(line: usize, column: usize) -> Position {
    Position {
        line: (line.saturating_sub(1)) as u32,
        character: (column.saturating_sub(1)) as u32,
    }
}

/// Converts a 1-based Archon line and byte column to a 0-based LSP [`Position`] with UTF-16 character offset.
#[inline]
pub fn position_to_lsp_position_in_text(text: &str, line: usize, column: usize) -> Position {
    let line_0 = line.saturating_sub(1);
    let byte_col_0 = column.saturating_sub(1);
    let character = text
        .lines()
        .nth(line_0)
        .map(|l| byte_col_to_utf16(l, byte_col_0))
        .unwrap_or(byte_col_0 as u32);
    Position {
        line: line_0 as u32,
        character,
    }
}

/// Converts an Archon [`Span`] to an LSP [`Range`].
///
/// Ensures a non-empty range if start and end coordinates coincide on a single line.
pub fn span_to_lsp_range(span: &Span) -> Range {
    let start = position_to_lsp_position(span.start.line, span.start.column);
    let mut end = position_to_lsp_position(span.end.line, span.end.column);

    // If zero-width range on single line, ensure at least 1 character width for editor visibility
    if start.line == end.line && end.character <= start.character {
        end.character = start.character.saturating_add(1);
    }

    Range { start, end }
}

/// Converts an Archon [`Span`] to an LSP [`Range`] using UTF-16 code unit column offsets derived from `text`.
pub fn span_to_lsp_range_in_text(text: &str, span: &Span) -> Range {
    let start = position_to_lsp_position_in_text(text, span.start.line, span.start.column);
    let mut end = position_to_lsp_position_in_text(text, span.end.line, span.end.column);

    if start.line == end.line && end.character <= start.character {
        end.character = start.character.saturating_add(1);
    }

    Range { start, end }
}

/// Converts 1-based line and optional column numbers to an LSP [`Range`].
pub fn coordinates_to_lsp_range(line: usize, column: Option<usize>) -> Range {
    let start_line = (line.saturating_sub(1)) as u32;
    let start_col = column.map(|c| c.saturating_sub(1) as u32).unwrap_or(0);
    let end_col = column
        .map(|c| (c.saturating_sub(1) as u32).saturating_add(1))
        .unwrap_or(u32::MAX);

    Range {
        start: Position::new(start_line, start_col),
        end: Position::new(start_line, end_col),
    }
}

/// Computes the LSP [`Range`] for a given [`Violation`].
pub fn violation_to_lsp_range(violation: &Violation) -> Range {
    if let Some(span) = violation.span() {
        span_to_lsp_range(span)
    } else if let Some(line) = violation.line() {
        coordinates_to_lsp_range(line, violation.column())
    } else {
        Range {
            start: Position::new(0, 0),
            end: Position::new(0, 1),
        }
    }
}

/// Computes the LSP [`Range`] for a given [`Violation`] using UTF-16 code unit column offsets derived from `text`.
pub fn violation_to_lsp_range_in_text(text: &str, violation: &Violation) -> Range {
    if let Some(span) = violation.span() {
        span_to_lsp_range_in_text(text, span)
    } else if let Some(line) = violation.line() {
        if let Some(col) = violation.column() {
            let start = position_to_lsp_position_in_text(text, line, col);
            Range {
                start,
                end: Position::new(start.line, start.character.saturating_add(1)),
            }
        } else {
            coordinates_to_lsp_range(line, None)
        }
    } else {
        Range {
            start: Position::new(0, 0),
            end: Position::new(0, 1),
        }
    }
}

/// Maps an Archon [`RuleSeverity`] to an LSP [`DiagnosticSeverity`].
///
/// Returns `None` if the rule is configured as `Off`.
pub fn rule_severity_to_diagnostic_severity(severity: RuleSeverity) -> Option<DiagnosticSeverity> {
    match severity {
        RuleSeverity::Error => Some(DiagnosticSeverity::ERROR),
        RuleSeverity::Warn => Some(DiagnosticSeverity::WARNING),
        RuleSeverity::Info => Some(DiagnosticSeverity::INFORMATION),
        RuleSeverity::Off => None,
    }
}

/// Extracts or derives the rule identifier for an architectural [`Violation`].
pub fn violation_rule_id(violation: &Violation) -> String {
    match violation {
        Violation::Boundary(b) => b
            .rule_name
            .clone()
            .unwrap_or_else(|| format!("{}-to-{}", b.from_layer, b.to_layer)),
        Violation::PublicApi(p) => p
            .rule_name
            .clone()
            .unwrap_or_else(|| "public-api".to_string()),
        Violation::Suppression(_) => "suppression".to_string(),
        Violation::Cycle(_) => "cycles".to_string(),
    }
}

/// Constructs the standardized diagnostic code string: `archon(rule-name)`.
pub fn diagnostic_code(rule_id: &str) -> NumberOrString {
    NumberOrString::String(format!("archon({})", rule_id))
}

/// Generates clear, actionable guidance on how to fix or refactor the violation.
pub fn remediation_hint(violation: &Violation) -> String {
    match violation {
        Violation::Boundary(b) => {
            format!(
                "Invert dependency using an interface/port in '{}', or move dependent logic to layer '{}'",
                b.from_layer, b.to_layer
            )
        }
        Violation::PublicApi(p) => {
            if let Some(ref facade) = p.expected_facade {
                format!(
                    "Import through the designated public facade '{facade}' instead of accessing internal modules directly"
                )
            } else {
                "Expose this symbol through a public facade or mark it public in package configuration"
                    .to_string()
            }
        }
        Violation::Suppression(s) => {
            format!(
                "Provide an explicit justification reason for '{}' (e.g. '// archon-ignore-line: <reason>') or remove the directive",
                s.directive
            )
        }
        Violation::Cycle(c) => {
            if let Some(ref bp) = c.break_point {
                format!(
                    "Break circular dependency by decoupling {} -> {} ({})",
                    bp.from, bp.to, bp.reason
                )
            } else {
                "Extract shared types/interfaces to a common module to break the circular dependency cycle"
                    .to_string()
            }
        }
    }
}

/// Formats the full diagnostic message containing the core explanation and remediation hint.
pub fn format_diagnostic_message(violation: &Violation) -> String {
    let hint = remediation_hint(violation);
    format!("{}\n\nRemediation: {}", violation.message(), hint)
}

/// Normalizes relative or absolute file paths for cross-platform comparison.
pub fn normalize_rel_path(path: &str) -> String {
    let mut normalized = path.replace('\\', "/");
    while let Some(stripped) = normalized.strip_prefix("./") {
        normalized = stripped.to_string();
    }
    normalized.trim_start_matches('/').to_string()
}

/// Resolves a file path to an LSP [`Url`], prioritizing matching open documents.
pub fn resolve_file_url(
    file_path: &str,
    open_docs: &[(Url, String)],
    workspace_root: Option<&Path>,
) -> Option<Url> {
    let norm_target = normalize_rel_path(file_path);

    // 1. Check open documents first for exact client URI
    for (uri, rel_path) in open_docs {
        if normalize_rel_path(rel_path) == norm_target {
            return Some(uri.clone());
        }
    }

    // 2. If workspace root is present, join and convert to file URL
    if let Some(root) = workspace_root {
        let abs = root.join(&norm_target);
        if let Ok(uri) = Url::from_file_path(&abs) {
            return Some(uri);
        }
    }

    // 3. If file_path is already absolute
    let p = Path::new(file_path);
    if p.is_absolute() {
        if let Ok(uri) = Url::from_file_path(p) {
            return Some(uri);
        }
    }

    // 4. Fallback URL with percent-encoding for spaces, '#', '?', etc.
    Url::parse(&format!(
        "file:///{}",
        encode_url_path_segments(&norm_target)
    ))
    .ok()
}

fn encode_url_path_segments(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            let mut encoded = String::with_capacity(seg.len());
            for b in seg.bytes() {
                match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        encoded.push(b as char);
                    }
                    _ => {
                        encoded.push('%');
                        encoded.push(hex_upper(b >> 4));
                        encoded.push(hex_upper(b & 0x0F));
                    }
                }
            }
            encoded
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

/// Converts a collection of [`Violation`] items into LSP diagnostics grouped by document [`Url`].
pub fn convert_violations_to_diagnostics(
    violations: &[Violation],
    open_docs: &[(Url, String)],
    workspace_root: Option<&Path>,
) -> HashMap<Url, Vec<Diagnostic>> {
    convert_violations_to_diagnostics_with_texts(violations, open_docs, workspace_root, None)
}

/// Converts a collection of [`Violation`] items into LSP diagnostics, using optional
/// document text buffers to compute UTF-16 column offsets.
pub fn convert_violations_to_diagnostics_with_texts(
    violations: &[Violation],
    open_docs: &[(Url, String)],
    workspace_root: Option<&Path>,
    doc_texts: Option<&HashMap<Url, String>>,
) -> HashMap<Url, Vec<Diagnostic>> {
    let mut map: HashMap<Url, Vec<Diagnostic>> = HashMap::new();

    let range_for_violation = |uri: &Url, violation: &Violation| -> Range {
        if let Some(text) = doc_texts.and_then(|t| t.get(uri)) {
            violation_to_lsp_range_in_text(text, violation)
        } else {
            violation_to_lsp_range(violation)
        }
    };

    let range_for_step =
        |uri: &Url, span: Option<Span>, line: Option<usize>, column: Option<usize>| -> Range {
            let text = doc_texts.and_then(|t| t.get(uri));
            if let Some(span) = span {
                match text {
                    Some(t) => span_to_lsp_range_in_text(t, &span),
                    None => span_to_lsp_range(&span),
                }
            } else if let Some(line) = line {
                match (text, column) {
                    (Some(t), Some(col)) => {
                        let start = position_to_lsp_position_in_text(t, line, col);
                        Range::new(
                            start,
                            Position::new(start.line, start.character.saturating_add(1)),
                        )
                    }
                    _ => coordinates_to_lsp_range(line, column),
                }
            } else {
                Range::new(Position::new(0, 0), Position::new(0, 1))
            }
        };

    for violation in violations {
        let severity = match rule_severity_to_diagnostic_severity(violation.severity()) {
            Some(s) => s,
            None => continue, // Skip disabled rules (RuleSeverity::Off)
        };

        let rule_id = violation_rule_id(violation);
        let code = Some(diagnostic_code(&rule_id));
        let message = format_diagnostic_message(violation);

        match violation {
            Violation::Boundary(_) | Violation::PublicApi(_) | Violation::Suppression(_) => {
                let file_path = violation.file_path();
                if let Some(uri) = resolve_file_url(file_path, open_docs, workspace_root) {
                    let range = range_for_violation(&uri, violation);
                    let diag = Diagnostic {
                        range,
                        severity: Some(severity),
                        code: code.clone(),
                        code_description: None,
                        source: Some("archon".to_string()),
                        message: message.clone(),
                        related_information: None,
                        tags: None,
                        data: None,
                    };
                    map.entry(uri).or_default().push(diag);
                }
            }
            Violation::Cycle(cycle) => {
                // If cycle steps are available, emit diagnostics for every participating step
                if !cycle.steps.is_empty() {
                    for (step_idx, step) in cycle.steps.iter().enumerate() {
                        let from_file = match step.from_file.as_deref() {
                            Some(f) => f,
                            None => continue,
                        };

                        let uri = match resolve_file_url(from_file, open_docs, workspace_root) {
                            Some(u) => u,
                            None => continue,
                        };

                        let range = range_for_step(&uri, step.span, step.line, step.column);

                        // Build related information for other steps along the cycle
                        let mut related = Vec::new();
                        for (other_idx, other_step) in cycle.steps.iter().enumerate() {
                            if other_idx != step_idx {
                                if let Some(ref other_file) = other_step.from_file {
                                    if let Some(other_uri) =
                                        resolve_file_url(other_file, open_docs, workspace_root)
                                    {
                                        let other_range = range_for_step(
                                            &other_uri,
                                            other_step.span,
                                            other_step.line,
                                            other_step.column,
                                        );
                                        related.push(DiagnosticRelatedInformation {
                                            location: Location {
                                                uri: other_uri,
                                                range: other_range,
                                            },
                                            message: format!(
                                                "Cycle path step: {} -> {}",
                                                other_step.from, other_step.to
                                            ),
                                        });
                                    }
                                }
                            }
                        }

                        let diag = Diagnostic {
                            range,
                            severity: Some(severity),
                            code: code.clone(),
                            code_description: None,
                            source: Some("archon".to_string()),
                            message: message.clone(),
                            related_information: if related.is_empty() {
                                None
                            } else {
                                Some(related)
                            },
                            tags: None,
                            data: None,
                        };
                        map.entry(uri).or_default().push(diag);
                    }
                } else {
                    // Fallback to participating files if steps are empty
                    for file in &cycle.files {
                        if let Some(uri) = resolve_file_url(file, open_docs, workspace_root) {
                            let diag = Diagnostic {
                                range: Range::new(Position::new(0, 0), Position::new(0, 1)),
                                severity: Some(severity),
                                code: code.clone(),
                                code_description: None,
                                source: Some("archon".to_string()),
                                message: message.clone(),
                                related_information: None,
                                tags: None,
                                data: None,
                            };
                            map.entry(uri).or_default().push(diag);
                        }
                    }
                }
            }
        }
    }

    // Deduplicate diagnostics per document URI
    for diags in map.values_mut() {
        let mut seen = HashSet::new();
        diags.retain(|d| {
            let key = (
                d.range.start.line,
                d.range.start.character,
                d.range.end.line,
                d.range.end.character,
                d.code.clone(),
                d.message.clone(),
            );
            seen.insert(key)
        });
    }

    map
}

/// Returns all diagnostics applicable to a specific document.
pub fn diagnostics_for_document(
    uri: &Url,
    rel_path: &str,
    violations: &[Violation],
    workspace_root: Option<&Path>,
) -> Vec<Diagnostic> {
    let open_docs = vec![(uri.clone(), rel_path.to_string())];
    let mut map = convert_violations_to_diagnostics(violations, &open_docs, workspace_root);
    map.remove(uri).unwrap_or_default()
}

/// Converts an individual violation to an LSP [`Diagnostic`].
pub fn violation_to_diagnostic(
    violation: &Violation,
    workspace_root: Option<&Path>,
) -> Option<Diagnostic> {
    let severity = rule_severity_to_diagnostic_severity(violation.severity())?;
    let rule_id = violation_rule_id(violation);
    let code = Some(diagnostic_code(&rule_id));
    let message = format_diagnostic_message(violation);
    let range = violation_to_lsp_range(violation);

    let related_information = match violation {
        Violation::Cycle(cycle) if !cycle.steps.is_empty() => {
            let mut related = Vec::new();
            for step in &cycle.steps {
                if let Some(ref from_file) = step.from_file {
                    if let Some(uri) = resolve_file_url(from_file, &[], workspace_root) {
                        let step_range = if let Some(span) = step.span {
                            span_to_lsp_range(&span)
                        } else if let Some(line) = step.line {
                            coordinates_to_lsp_range(line, step.column)
                        } else {
                            Range::new(Position::new(0, 0), Position::new(0, 1))
                        };
                        related.push(DiagnosticRelatedInformation {
                            location: Location {
                                uri,
                                range: step_range,
                            },
                            message: format!("Cycle path step: {} -> {}", step.from, step.to),
                        });
                    }
                }
            }
            if related.is_empty() {
                None
            } else {
                Some(related)
            }
        }
        _ => None,
    };

    Some(Diagnostic {
        range,
        severity: Some(severity),
        code,
        code_description: None,
        source: Some("archon".to_string()),
        message,
        related_information,
        tags: None,
        data: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use archon_core::config::RuleSeverity;
    use archon_core::graph::cycle::{CycleBreakPoint, CycleStep};
    use archon_core::graph::edge::DependencyKind;
    use archon_core::rules::violation::{BoundaryViolation, CycleViolation, PublicApiViolation};
    use archon_core::types::span::Position as ArchonPosition;

    #[test]
    fn test_position_and_span_conversion() {
        let archon_pos_1 = ArchonPosition::new(1, 1, 0);
        let lsp_pos_1 = position_to_lsp_position(archon_pos_1.line, archon_pos_1.column);
        assert_eq!(lsp_pos_1.line, 0);
        assert_eq!(lsp_pos_1.character, 0);

        let archon_pos_10 = ArchonPosition::new(10, 25, 200);
        let lsp_pos_10 = position_to_lsp_position(archon_pos_10.line, archon_pos_10.column);
        assert_eq!(lsp_pos_10.line, 9);
        assert_eq!(lsp_pos_10.character, 24);

        let span = Span::new(
            ArchonPosition::new(5, 1, 100),
            ArchonPosition::new(5, 30, 130),
        );
        let range = span_to_lsp_range(&span);
        assert_eq!(range.start.line, 4);
        assert_eq!(range.start.character, 0);
        assert_eq!(range.end.line, 4);
        assert_eq!(range.end.character, 29);

        // Zero-width point span expands to at least 1 char
        let point_span = Span::point(ArchonPosition::new(2, 5, 20));
        let point_range = span_to_lsp_range(&point_span);
        assert_eq!(point_range.start.line, 1);
        assert_eq!(point_range.start.character, 4);
        assert_eq!(point_range.end.line, 1);
        assert_eq!(point_range.end.character, 5);
    }

    #[test]
    fn test_rule_severity_mapping() {
        assert_eq!(
            rule_severity_to_diagnostic_severity(RuleSeverity::Error),
            Some(DiagnosticSeverity::ERROR)
        );
        assert_eq!(
            rule_severity_to_diagnostic_severity(RuleSeverity::Warn),
            Some(DiagnosticSeverity::WARNING)
        );
        assert_eq!(
            rule_severity_to_diagnostic_severity(RuleSeverity::Info),
            Some(DiagnosticSeverity::INFORMATION)
        );
        assert_eq!(
            rule_severity_to_diagnostic_severity(RuleSeverity::Off),
            None
        );
    }

    #[test]
    fn test_boundary_violation_conversion() {
        let span = Span::new(
            ArchonPosition::new(3, 1, 30),
            ArchonPosition::new(3, 35, 65),
        );
        let violation = Violation::Boundary(
            BoundaryViolation::new(
                "domain",
                "infrastructure",
                "src/domain/user.ts",
                RuleSeverity::Error,
                "Layer 'domain' is not allowed to depend on layer 'infrastructure'",
            )
            .with_rule_name("no-infra-in-domain")
            .with_to_file("src/infra/db.ts")
            .with_target_symbol("Database")
            .with_span(span),
        );

        let diag = violation_to_diagnostic(&violation, None).expect("diagnostic created");
        assert_eq!(diag.severity, Some(DiagnosticSeverity::ERROR));
        assert_eq!(diag.source, Some("archon".to_string()));
        assert_eq!(
            diag.code,
            Some(NumberOrString::String(
                "archon(no-infra-in-domain)".to_string()
            ))
        );
        assert_eq!(diag.range.start.line, 2);
        assert_eq!(diag.range.start.character, 0);
        assert_eq!(diag.range.end.line, 2);
        assert_eq!(diag.range.end.character, 34);
        assert!(diag
            .message
            .contains("Layer 'domain' is not allowed to depend on layer 'infrastructure'"));
        assert!(diag.message.contains("Remediation: Invert dependency"));
    }

    #[test]
    fn test_public_api_violation_conversion() {
        let span = Span::new(ArchonPosition::new(1, 1, 0), ArchonPosition::new(1, 28, 28));
        let violation = Violation::PublicApi(
            PublicApiViolation::new(
                "src/app.ts",
                RuleSeverity::Warn,
                "Symbol 'internalUtil' is private to package 'core'",
            )
            .with_expected_facade("core/index.ts")
            .with_span(span),
        );

        let diag = violation_to_diagnostic(&violation, None).expect("diagnostic created");
        assert_eq!(diag.severity, Some(DiagnosticSeverity::WARNING));
        assert_eq!(
            diag.code,
            Some(NumberOrString::String("archon(public-api)".to_string()))
        );
        assert!(diag
            .message
            .contains("Remediation: Import through the designated public facade 'core/index.ts'"));
    }

    #[test]
    fn test_cycle_violation_conversion_multi_step() {
        let step1 = CycleStep {
            from: "src/a.ts".to_string(),
            to: "src/b.ts".to_string(),
            from_file: Some("src/a.ts".to_string()),
            to_file: Some("src/b.ts".to_string()),
            kind: DependencyKind::RuntimeImport,
            weight: 1,
            span: Some(Span::new(
                ArchonPosition::new(1, 1, 0),
                ArchonPosition::new(1, 20, 20),
            )),
            line: Some(1),
            column: Some(1),
        };
        let step2 = CycleStep {
            from: "src/b.ts".to_string(),
            to: "src/a.ts".to_string(),
            from_file: Some("src/b.ts".to_string()),
            to_file: Some("src/a.ts".to_string()),
            kind: DependencyKind::RuntimeImport,
            weight: 1,
            span: Some(Span::new(
                ArchonPosition::new(2, 1, 15),
                ArchonPosition::new(2, 20, 35),
            )),
            line: Some(2),
            column: Some(1),
        };

        let mut cycle = CycleViolation::new(
            vec![
                "src/a.ts".to_string(),
                "src/b.ts".to_string(),
                "src/a.ts".to_string(),
            ],
            vec![step1, step2],
            RuleSeverity::Error,
            "Circular dependency detected (2 nodes): src/a.ts -> src/b.ts -> src/a.ts",
        );
        cycle.break_point = Some(CycleBreakPoint {
            from: "src/a.ts".to_string(),
            to: "src/b.ts".to_string(),
            reason: "lowest invocation weight".to_string(),
            kind: DependencyKind::RuntimeImport,
            weight: 1,
            span: None,
            line: Some(1),
            column: Some(1),
        });

        let violation = Violation::Cycle(cycle);

        let uri_a = Url::parse("file:///workspace/src/a.ts").unwrap();
        let uri_b = Url::parse("file:///workspace/src/b.ts").unwrap();
        let open_docs = vec![
            (uri_a.clone(), "src/a.ts".to_string()),
            (uri_b.clone(), "src/b.ts".to_string()),
        ];

        let map = convert_violations_to_diagnostics(&[violation], &open_docs, None);

        // Both files should have diagnostics!
        assert!(map.contains_key(&uri_a));
        assert!(map.contains_key(&uri_b));

        let diags_a = &map[&uri_a];
        assert_eq!(diags_a.len(), 1);
        assert_eq!(diags_a[0].range.start.line, 0);
        assert_eq!(diags_a[0].range.start.character, 0);
        assert_eq!(
            diags_a[0].code,
            Some(NumberOrString::String("archon(cycles)".to_string()))
        );
        assert!(diags_a[0].message.contains("Circular dependency detected"));
        assert!(diags_a[0]
            .message
            .contains("Remediation: Break circular dependency"));

        // Related information points to b.ts
        let related_a = diags_a[0].related_information.as_ref().unwrap();
        assert_eq!(related_a.len(), 1);
        assert_eq!(related_a[0].location.uri, uri_b);

        let diags_b = &map[&uri_b];
        assert_eq!(diags_b.len(), 1);
        assert_eq!(diags_b[0].range.start.line, 1);
        assert_eq!(diags_b[0].range.start.character, 0);
    }

    #[test]
    fn test_utf16_column_conversion_and_url_encoding() {
        let line = "const 😀 = 'héllo';";
        let emoji_end_byte = "const 😀".len();
        assert_eq!(byte_col_to_utf16(line, emoji_end_byte), 8); // 6 ASCII + 2 UTF-16 units
        assert_eq!(utf16_to_byte_col(line, 8), emoji_end_byte);

        let url = resolve_file_url("src/my file#1?a=b.ts", &[], None).unwrap();
        assert_eq!(url.as_str(), "file:///src/my%20file%231%3Fa%3Db.ts");
    }
}
