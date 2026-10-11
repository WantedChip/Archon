//! Multi-language AST parsing and polyglot path resolution adapters for Archon.

pub mod error;

pub use error::ParserError;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_error_display() {
        let err = ParserError::UnsupportedLanguage("ruby".to_string());
        assert_eq!(err.to_string(), "Unsupported language: ruby");
    }
}
