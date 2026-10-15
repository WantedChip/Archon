//! Polyglot module and import path resolution adapters for Archon.
//!
//! Provides language-specific adapters that map AST import strings to normalized
//! workspace file paths for TypeScript/JavaScript, Python, Go, and Rust.

use std::path::{Component, Path, PathBuf};
use thiserror::Error;

pub mod go;
pub mod python;
pub mod rust;
pub mod typescript;

pub use go::GoResolver;
pub use python::PythonResolver;
pub use rust::RustResolver;
pub use typescript::TypeScriptResolver;

/// The target of a resolved import or dependency specifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ResolvedTarget {
    /// Resolved to a specific local file in the workspace.
    File(PathBuf),
    /// Resolved to a directory or package (e.g., Go package directory).
    Directory(PathBuf),
    /// External package or standard library dependency (e.g., `react`, `fmt`, `sys`).
    External(String),
}

/// A fully resolved import path with metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ResolvedPath {
    /// The target of the resolution.
    pub target: ResolvedTarget,
    /// The original raw specifier from the AST.
    pub raw_specifier: String,
    /// Whether the resolution refers to an external or third-party dependency.
    pub is_external: bool,
}

impl ResolvedPath {
    /// Create a new `ResolvedPath` pointing to a local file.
    pub fn file(path: impl Into<PathBuf>, raw_specifier: impl Into<String>) -> Self {
        Self {
            target: ResolvedTarget::File(path.into()),
            raw_specifier: raw_specifier.into(),
            is_external: false,
        }
    }

    /// Create a new `ResolvedPath` pointing to a local directory or package.
    pub fn directory(path: impl Into<PathBuf>, raw_specifier: impl Into<String>) -> Self {
        Self {
            target: ResolvedTarget::Directory(path.into()),
            raw_specifier: raw_specifier.into(),
            is_external: false,
        }
    }

    /// Create a new `ResolvedPath` pointing to an external module.
    pub fn external(package_name: impl Into<String>, raw_specifier: impl Into<String>) -> Self {
        Self {
            target: ResolvedTarget::External(package_name.into()),
            raw_specifier: raw_specifier.into(),
            is_external: true,
        }
    }

    /// Returns the local file path if the target is a file.
    pub fn as_file(&self) -> Option<&Path> {
        match &self.target {
            ResolvedTarget::File(path) => Some(path),
            _ => None,
        }
    }

    /// Returns the local directory path if the target is a directory.
    pub fn as_directory(&self) -> Option<&Path> {
        match &self.target {
            ResolvedTarget::Directory(path) => Some(path),
            _ => None,
        }
    }

    /// Returns true if this is an external dependency.
    pub fn is_external(&self) -> bool {
        self.is_external
    }
}

/// Errors occurring during path and module resolution.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResolverError {
    /// Module could not be resolved from the given source file.
    #[error("Module not found: '{specifier}' from source '{source_file}'")]
    NotFound {
        /// The unresolved specifier.
        specifier: String,
        /// The source file containing the import.
        source_file: PathBuf,
    },

    /// Configuration parsing failed (e.g. tsconfig.json, go.mod, Cargo.toml).
    #[error("Configuration error in '{path}': {message}")]
    ConfigError {
        /// File path where error occurred.
        path: PathBuf,
        /// Error message.
        message: String,
    },

    /// Invalid or malformed import specifier.
    #[error("Invalid path specifier: '{0}'")]
    InvalidSpecifier(String),

    /// File I/O error during resolution.
    #[error("I/O error during resolution: {0}")]
    IoError(String),
}

impl From<ResolverError> for crate::error::ParserError {
    fn from(err: ResolverError) -> Self {
        match err {
            ResolverError::NotFound { specifier, .. } => {
                crate::error::ParserError::ResolutionError {
                    module: specifier,
                    reason: "Module not found".to_string(),
                }
            }
            other => crate::error::ParserError::ResolutionError {
                module: String::new(),
                reason: other.to_string(),
            },
        }
    }
}

/// Common trait for language-specific module and import path resolvers.
pub trait PathResolver: std::fmt::Debug + Send + Sync {
    /// Resolve an AST import specifier relative to a source file into a normalized target path.
    fn resolve(&self, source_file: &Path, specifier: &str) -> Result<ResolvedPath, ResolverError>;

    /// Return the workspace root directory configured for this resolver.
    fn workspace_root(&self) -> &Path;

    /// Return the language identifier supported by this resolver (e.g. "typescript", "python", "go", "rust").
    fn language_id(&self) -> &'static str;
}

/// Factory for creating language-specific path resolvers.
#[derive(Debug, Default)]
pub struct ResolverFactory;

impl ResolverFactory {
    /// Create a resolver for a specific language ID ("typescript", "python", "go", "rust").
    pub fn create_resolver(
        language: &str,
        workspace_root: impl Into<PathBuf>,
    ) -> Result<Box<dyn PathResolver>, ResolverError> {
        let root = workspace_root.into();
        match language.to_ascii_lowercase().as_str() {
            "typescript" | "ts" | "javascript" | "js" | "tsx" | "jsx" => {
                Ok(Box::new(TypeScriptResolver::new(root)))
            }
            "python" | "py" => Ok(Box::new(PythonResolver::new(root))),
            "go" | "golang" => Ok(Box::new(GoResolver::new(root))),
            "rust" | "rs" => Ok(Box::new(RustResolver::new(root))),
            other => Err(ResolverError::InvalidSpecifier(format!(
                "Unsupported language for resolver: {}",
                other
            ))),
        }
    }

    /// Automatically select and create a resolver based on the source file extension.
    pub fn for_file(
        source_file: &Path,
        workspace_root: impl Into<PathBuf>,
    ) -> Result<Box<dyn PathResolver>, ResolverError> {
        let ext = source_file
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        match ext {
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => {
                Self::create_resolver("typescript", workspace_root)
            }
            "py" | "pyi" => Self::create_resolver("python", workspace_root),
            "go" => Self::create_resolver("go", workspace_root),
            "rs" => Self::create_resolver("rust", workspace_root),
            _ => Err(ResolverError::InvalidSpecifier(format!(
                "Cannot infer resolver for file: {}",
                source_file.display()
            ))),
        }
    }
}

/// Normalizes a path by resolving `.` and `..` components lexically without touching the filesystem.
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(Component::Normal(_)) = components.last() {
                    components.pop();
                } else {
                    components.push(component);
                }
            }
            _ => components.push(component),
        }
    }
    components.into_iter().collect()
}
