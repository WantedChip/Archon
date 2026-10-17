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
