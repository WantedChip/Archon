//! Python path and module resolution adapter.
//!
//! Locates `pyproject.toml`, package roots, `src/` directory layouts, and resolves
//! dotted module paths (`app.services.user`) and relative imports (`..models`, `.base`)
//! to `.py` files or package `__init__.py` files.

use std::fs;
use std::path::{Path, PathBuf};

use crate::resolver::{normalize_path, PathResolver, ResolvedPath, ResolverError};

/// Known Python standard library modules to immediately categorize as external.
pub const PYTHON_STDLIB_MODULES: &[&str] = &[
    "abc",
    "argparse",
    "ast",
    "asyncio",
    "base64",
    "builtins",
    "collections",
    "concurrent",
    "contextlib",
    "copy",
    "csv",
    "ctypes",
    "dataclasses",
    "datetime",
    "decimal",
    "difflib",
    "dis",
    "distutils",
    "email",
    "enum",
    "errno",
    "faulthandler",
    "filecmp",
    "fnmatch",
    "functools",
    "gc",
    "glob",
    "gzip",
    "hashlib",
    "heapq",
    "hmac",
    "html",
    "http",
    "importlib",
    "inspect",
    "io",
    "itertools",
    "json",
    "logging",
    "math",
    "multiprocessing",
    "numbers",
    "operator",
    "os",
    "pathlib",
    "pickle",
    "platform",
    "posix",
    "pprint",
    "queue",
    "random",
    "re",
    "select",
    "shlex",
    "shutil",
    "signal",
    "site",
    "socket",
    "sqlite3",
    "ssl",
    "stat",
    "string",
    "subprocess",
    "sys",
    "tempfile",
    "textwrap",
    "threading",
    "time",
    "timeit",
    "tokenize",
    "traceback",
    "types",
    "typing",
    "typing_extensions",
    "unittest",
    "urllib",
    "uuid",
    "warnings",
    "weakref",
    "xml",
    "zipfile",
    "zlib",
];

/// Python module path resolver.
#[derive(Debug, Clone)]
pub struct PythonResolver {
    workspace_root: PathBuf,
    search_paths: Vec<PathBuf>,
}

impl PythonResolver {
    /// Create a new resolver for the designated workspace root.
    /// Automatically detects `src/` layout and `pyproject.toml`.
    pub fn new(workspace_root: impl Into<PathBuf>) -> Self {
        let root = workspace_root.into();
        let mut resolver = Self {
            workspace_root: root.clone(),
            search_paths: Vec::new(),
        };

        resolver.discover_search_paths();
        resolver
    }

    /// Add a custom search path (e.g. for PYTHONPATH or extra package roots).
    pub fn add_search_path(&mut self, path: impl Into<PathBuf>) {
        let p = path.into();
        let normalized = if p.is_absolute() {
            normalize_path(&p)
        } else {
            normalize_path(&self.workspace_root.join(p))
        };
        if !self.search_paths.contains(&normalized) {
            self.search_paths.push(normalized);
        }
    }

    fn discover_search_paths(&mut self) {
        let src_dir = self.workspace_root.join("src");
        if src_dir.is_dir() {
            self.search_paths.push(normalize_path(&src_dir));
        }

        // Workspace root itself is a search path
        let norm_root = normalize_path(&self.workspace_root);
        if !self.search_paths.contains(&norm_root) {
            self.search_paths.push(norm_root);
        }

        // Check pyproject.toml for explicit package directories
        let pyproject_path = self.workspace_root.join("pyproject.toml");
        if pyproject_path.is_file() {
            if let Ok(content) = fs::read_to_string(&pyproject_path) {
                if let Ok(parsed) = toml::from_str::<toml::Value>(&content) {
                    // tool.setuptools.packages.find.where
                    if let Some(where_val) = parsed
                        .get("tool")
                        .and_then(|t| t.get("setuptools"))
                        .and_then(|s| s.get("packages"))
                        .and_then(|p| p.get("find"))
                        .and_then(|f| f.get("where"))
                    {
                        if let Some(arr) = where_val.as_array() {
                            for item in arr {
                                if let Some(dir_str) = item.as_str() {
                                    self.add_search_path(self.workspace_root.join(dir_str));
                                }
                            }
                        } else if let Some(dir_str) = where_val.as_str() {
                            self.add_search_path(self.workspace_root.join(dir_str));
                        }
                    }
                }
            }
        }
    }

    /// Probe a candidate module path to locate a concrete `.py`, `.pyi`, or package directory.
    fn probe_candidate(&self, candidate: &Path) -> Option<PathBuf> {
        let norm = normalize_path(candidate);

        // 1. Direct file check with .py or .pyi
        if norm.is_file() {
            return Some(norm);
        }

        let py_file = norm.with_extension("py");
        if py_file.is_file() {
            return Some(normalize_path(&py_file));
        }

        let pyi_file = norm.with_extension("pyi");
        if pyi_file.is_file() {
            return Some(normalize_path(&pyi_file));
        }

        // 2. Package directory check (__init__.py, __init__.pyi)
        if norm.is_dir() {
            let init_py = norm.join("__init__.py");
            if init_py.is_file() {
                return Some(normalize_path(&init_py));
            }
            let init_pyi = norm.join("__init__.pyi");
            if init_pyi.is_file() {
                return Some(normalize_path(&init_pyi));
            }
        }

        None
    }

    /// Resolve a relative Python import (`.base`, `..models`, etc.).
    fn resolve_relative(&self, source_file: &Path, specifier: &str) -> Option<PathBuf> {
        let dot_count = specifier.chars().take_while(|c| *c == '.').count();
        if dot_count == 0 {
            return None;
        }

        let remainder = &specifier[dot_count..];

        // Determine current package directory
        let source_is_init = source_file
            .file_name()
            .and_then(|s| s.to_str())
            .map(|name| name.starts_with("__init__."))
            .unwrap_or(false);

        let start_dir = if source_is_init {
            source_file.parent().unwrap_or_else(|| Path::new("."))
        } else {
            source_file.parent().unwrap_or_else(|| Path::new("."))
        };

        // Ascend `dot_count - 1` directories
        let mut target_dir = start_dir.to_path_buf();
        for _ in 1..dot_count {
            if let Some(parent) = target_dir.parent() {
                target_dir = parent.to_path_buf();
            } else {
                return None;
            }
        }

        if remainder.is_empty() {
            // E.g. `from . import foo`
            return self.probe_candidate(&target_dir);
        }

        // Convert dotted path segments: `models.user` -> `models/user`
        let segments: Vec<&str> = remainder.split('.').collect();
        let mut candidate = target_dir;
        for seg in &segments {
            candidate.push(seg);
        }

        if let Some(found) = self.probe_candidate(&candidate) {
            return Some(found);
        }

        // Fallback: If imported symbol was included in specifier (e.g. `..models.user.get_user`),
        // check parent path
        if segments.len() > 1 {
            let mut sub_candidate = candidate;
            sub_candidate.pop();
            if let Some(found) = self.probe_candidate(&sub_candidate) {
                return Some(found);
            }
        }

        None
    }

    /// Resolve a dotted module path against registered workspace search paths.
    fn resolve_dotted(&self, specifier: &str) -> Option<PathBuf> {
        let segments: Vec<&str> = specifier.split('.').collect();
        if segments.is_empty() {
            return None;
        }

        for root in &self.search_paths {
            let mut candidate = root.clone();
            for seg in &segments {
                candidate.push(seg);
            }

            if let Some(found) = self.probe_candidate(&candidate) {
                return Some(found);
            }

            // Fallback: last segment might be a symbol/function/class inside the module
            if segments.len() > 1 {
                let mut sub_candidate = candidate;
                sub_candidate.pop();
                if let Some(found) = self.probe_candidate(&sub_candidate) {
                    return Some(found);
                }
            }
        }

        None
    }
}

impl PathResolver for PythonResolver {
    fn resolve(&self, source_file: &Path, specifier: &str) -> Result<ResolvedPath, ResolverError> {
        let trimmed = specifier.trim();
        if trimmed.is_empty() {
            return Err(ResolverError::InvalidSpecifier(
                "Empty import specifier".to_string(),
            ));
        }

        // 1. Relative imports starting with '.'
        if trimmed.starts_with('.') {
            if let Some(found) = self.resolve_relative(source_file, trimmed) {
                return Ok(ResolvedPath::file(found, trimmed));
            }

            return Err(ResolverError::NotFound {
                specifier: trimmed.to_string(),
                source_file: source_file.to_path_buf(),
            });
        }

        // 2. Dotted absolute workspace imports (e.g. `app.services.user`)
        if let Some(found) = self.resolve_dotted(trimmed) {
            return Ok(ResolvedPath::file(found, trimmed));
        }

        // 3. Standard library modules check
        let root_mod = trimmed.split('.').next().unwrap_or(trimmed);
        if PYTHON_STDLIB_MODULES.contains(&root_mod) {
            return Ok(ResolvedPath::external(root_mod, trimmed));
        }

        // 4. Third-party packages (e.g. `requests`, `fastapi`, `pydantic`)
        Ok(ResolvedPath::external(trimmed, trimmed))
    }

    fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    fn language_id(&self) -> &'static str {
        "python"
    }
}
