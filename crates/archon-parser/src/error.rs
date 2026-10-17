//! Parser-specific error types.

use thiserror::Error;

/// Errors that can occur during code parsing and AST translation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParserError {
    /// Language is unsupported or unrecognized.
    #[error("Unsupported language: {0}")]
    UnsupportedLanguage(String),

    /// Syntax parsing failed for the designated source file.
    #[error("Syntax error in {file}: {message}")]
    SyntaxError {
        /// File path where syntax error occurred.
        file: String,
        /// Detail of syntax error.
        message: String,
    },

    /// Import or module path resolution failure.
    #[error("Resolution error for module '{module}': {reason}")]
    ResolutionError {
        /// Module specifier that could not be resolved.
        module: String,
        /// Reason for failure.
        reason: String,
    },

    /// Tree-sitter engine or grammar initialization failure.
    #[error("Tree-sitter error: {0}")]
    TreeSitterError(String),

    /// I/O error reading source file.
    #[error("I/O error: {0}")]
    IoError(String),

    /// UTF-8 decoding error in source file.
    #[error("UTF-8 error: {0}")]
    Utf8Error(String),
}

impl From<ParserError> for archon_core::ArchonError {
    fn from(err: ParserError) -> Self {
        archon_core::ArchonError::ParseError(err.to_string())
    }
}

/// Error recovery strategy policy for parsing source code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ErrorRecoveryMode {
    /// Resilient mode: extracts all intact entities and dependencies despite syntax errors, recording non-fatal diagnostics.
    #[default]
    Permissive,
    /// Strict mode: immediately aborts on the first syntax error.
    Strict,
}

/// Safely extracts a substring byte slice aligned to valid UTF-8 character boundaries.
///
/// Prevents panics from slicing across multi-byte character sequences or beyond the buffer.
pub fn safe_byte_slice(source: &str, start_byte: usize, end_byte: usize) -> &str {
    if source.is_empty() {
        return "";
    }
    let mut s = start_byte.min(source.len());
    let mut e = end_byte.min(source.len());
    if s > e {
        std::mem::swap(&mut s, &mut e);
    }
    while s > 0 && !source.is_char_boundary(s) {
        s -= 1;
    }
    while e < source.len() && !source.is_char_boundary(e) {
        e += 1;
    }
    &source[s..e]
}

/// Safely slices source text for a Tree-Sitter node without panicking on invalid character boundaries or out-of-bounds offsets.
pub fn safe_node_text<'a>(source: &'a str, node: &tree_sitter::Node<'_>) -> &'a str {
    safe_byte_slice(source, node.start_byte(), node.end_byte())
}

/// Deduplicates parser diagnostics by message and source span to prevent redundant syntax error reporting.
pub fn deduplicate_diagnostics(diagnostics: &mut Vec<crate::languages::ParserDiagnostic>) {
    let mut seen = std::collections::HashSet::new();
    diagnostics.retain(|d| {
        let key = (
            d.severity,
            d.span
                .map(|s| (s.start.line, s.start.column, s.end.line, s.end.column)),
            d.message.clone(),
        );
        seen.insert(key)
    });
}
