//! Multi-language AST parsing and polyglot path resolution adapters for Archon.

pub mod error;
pub mod languages;
pub mod parallel;
pub mod resolver;

pub use error::{
    deduplicate_diagnostics, safe_byte_slice, safe_node_text, ErrorRecoveryMode, ParserError,
};
pub use languages::{
    DiagnosticSeverity, GoParser, LanguageParser, ParseResult, ParsedDependency, ParserDiagnostic,
    PythonParser, RustParser, TypeScriptParser,
};
pub use parallel::{
    parse_disk_files_parallel, parse_file_from_disk, parse_files_parallel,
    parse_source_by_extension, FileBuffer, ParallelParser, MMAP_THRESHOLD_BYTES,
};
pub use resolver::{
    GoResolver, PathResolver, PythonResolver, ResolvedPath, ResolvedTarget, ResolverError,
    ResolverFactory, RustResolver, TypeScriptResolver,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_error_display() {
        let err = ParserError::UnsupportedLanguage("ruby".to_string());
        assert_eq!(err.to_string(), "Unsupported language: ruby");
    }

    #[test]
    fn test_typescript_parser_instantiation() {
        let parser = TypeScriptParser::new();
        assert_eq!(parser.language_id(), "typescript");
    }

    #[test]
    fn test_python_parser_instantiation() {
        let parser = PythonParser::new();
        assert_eq!(parser.language_id(), "python");
    }

    #[test]
    fn test_go_parser_instantiation() {
        let parser = GoParser::new();
        assert_eq!(parser.language_id(), "go");
    }

    #[test]
    fn test_rust_parser_instantiation() {
        let parser = RustParser::new();
        assert_eq!(parser.language_id(), "rust");
    }
}
