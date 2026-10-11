//! Polyglot language parsing abstractions, common types, and language implementations.
//!
//! Provides the core [`LanguageParser`] trait and intermediate representations ([`ParseResult`],
//! [`ParsedDependency`], [`ParserDiagnostic`]) connecting Tree-Sitter CSTs to `archon-core` IR models.

pub mod go;
pub mod python;
pub mod rust;
pub mod typescript;

pub use go::GoParser;
pub use python::PythonParser;
pub use rust::RustParser;
pub use typescript::TypeScriptParser;

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::ParserError;
use archon_core::types::entity::EntityNode;
use archon_core::types::relation::{DependencyEdge, DependencyKind};
use archon_core::types::span::Span;

/// Severity level for parser diagnostics and syntax anomalies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    /// Fatal or non-fatal syntax error in parsed source.
    Error,
    /// Warning indicating suspicious construct or partial parse.
    Warning,
    /// Informational telemetry or parser note.
    Information,
    /// Style or minor hint.
    Hint,
}

/// Diagnostic warning or syntax error recorded during AST parsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParserDiagnostic {
    /// Human-readable diagnostic description.
    pub message: String,
    /// Location span in source code if pinpointed.
    pub span: Option<Span>,
    /// Severity classification.
    pub severity: DiagnosticSeverity,
}

impl ParserDiagnostic {
    /// Creates a new error diagnostic at a given span.
    pub fn error(message: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            message: message.into(),
            span,
            severity: DiagnosticSeverity::Error,
        }
    }

    /// Creates a new warning diagnostic at a given span.
    pub fn warning(message: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            message: message.into(),
            span,
            severity: DiagnosticSeverity::Warning,
        }
    }
}

/// Extracted directional dependency relationship (import, require, re-export, inheritance).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedDependency {
    /// Originating module or entity identifier (e.g. file path).
    pub source: String,
    /// Target module specifier or symbol (e.g. "./utils", "react", "BaseService").
    pub target: String,
    /// Semantic classification of the dependency.
    pub kind: DependencyKind,
    /// Source location span of the import or relation statement.
    pub span: Span,
    /// Specific symbol identifiers imported or re-exported (e.g. `["foo", "bar"]`, `["*"]`).
    pub symbols: Vec<String>,
    /// True if this dependency is an explicit re-export statement (`export * from ...`, `export { x } from ...`).
    pub is_reexport: bool,
    /// Pre-constructed graph edge representation.
    pub edge: DependencyEdge,
}

impl ParsedDependency {
    /// Creates a new `ParsedDependency` with an occurrence count of 1.
    pub fn new(
        source: impl Into<String>,
        target: impl Into<String>,
        kind: DependencyKind,
        span: Span,
    ) -> Self {
        let edge = DependencyEdge::with_details(kind, 1, Some(span));
        Self {
            source: source.into(),
            target: target.into(),
            kind,
            span,
            symbols: Vec::new(),
            is_reexport: false,
            edge,
        }
    }

    /// Populates imported symbol specifiers.
    pub fn with_symbols(mut self, symbols: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.symbols = symbols.into_iter().map(Into::into).collect();
        self
    }

    /// Marks this dependency as a re-export statement.
    pub fn with_reexport(mut self, is_reexport: bool) -> Self {
        self.is_reexport = is_reexport;
        self
    }

    /// Returns true if this dependency represents a compile-time type-only import.
    #[inline]
    pub const fn is_type_only(&self) -> bool {
        self.kind.is_type_only()
    }

    /// Returns true if this dependency is evaluated or linked at runtime.
    #[inline]
    pub const fn is_runtime(&self) -> bool {
        self.kind.is_runtime()
    }

    /// Returns true if this dependency is a dynamic import (`import(...)`).
    #[inline]
    pub const fn is_dynamic(&self) -> bool {
        matches!(self.kind, DependencyKind::DynamicImport)
    }
}

/// Output of a file parsing operation containing extracted IR entities, dependencies, and CST.
#[derive(Debug, Clone)]
pub struct ParseResult {
    /// File path or canonical module identifier.
    pub file_id: String,
    /// Extracted AST entity declarations (classes, functions, interfaces, etc.).
    pub entities: Vec<EntityNode>,
    /// Extracted directional dependencies (imports, requires, re-exports, heritage).
    pub dependencies: Vec<ParsedDependency>,
    /// Generated Tree-Sitter Concrete Syntax Tree (CST), retained for incremental re-parsing.
    pub tree: Option<tree_sitter::Tree>,
    /// Any non-fatal diagnostics or syntax warnings encountered during parsing.
    pub diagnostics: Vec<ParserDiagnostic>,
}

impl ParseResult {
    /// Creates an empty `ParseResult` for a given file.
    pub fn new(file_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            entities: Vec::new(),
            dependencies: Vec::new(),
            tree: None,
            diagnostics: Vec::new(),
        }
    }

    /// Returns true if any error-level diagnostics were recorded.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    }

    /// Associates the generated Tree-Sitter CST with this result.
    pub fn with_tree(mut self, tree: tree_sitter::Tree) -> Self {
        self.tree = Some(tree);
        self
    }

    /// Sets the extracted entity declarations.
    pub fn with_entities(mut self, entities: Vec<EntityNode>) -> Self {
        self.entities = entities;
        self
    }

    /// Sets the extracted dependencies.
    pub fn with_dependencies(mut self, dependencies: Vec<ParsedDependency>) -> Self {
        self.dependencies = dependencies;
        self
    }

    /// Sets any collected diagnostics.
    pub fn with_diagnostics(mut self, diagnostics: Vec<ParserDiagnostic>) -> Self {
        self.diagnostics = diagnostics;
        self
    }
}

/// Abstract contract for language-specific Tree-Sitter parsers.
pub trait LanguageParser: Send + Sync {
    /// Returns the unique language or dialect identifier (e.g. "typescript", "javascript").
    fn language_id(&self) -> &'static str;

    /// Checks if a file path or extension can be processed by this parser.
    fn can_parse(&self, path: &Path) -> bool;

    /// Parses source code with an optional previous CST for incremental re-parsing.
    fn parse_source(
        &self,
        file_id: &str,
        source: &str,
        old_tree: Option<&tree_sitter::Tree>,
    ) -> Result<ParseResult, ParserError>;

    /// Convenience method to parse source code from scratch without a previous CST.
    fn parse(&self, file_id: &str, source: &str) -> Result<ParseResult, ParserError> {
        self.parse_source(file_id, source, None)
    }
}
