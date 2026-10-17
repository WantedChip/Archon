//! Go module and package path resolution adapter.
//!
//! Discovers `go.mod`, extracts module declarations (e.g. `github.com/my-org/service`),
//! handles `replace` directives, and maps package import paths to local workspace
//! subdirectories and package files.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::resolver::{normalize_path, PathResolver, ResolvedPath, ResolverError};

/// Metadata extracted from a `go.mod` file.
#[derive(Debug, Clone)]
pub struct GoModuleInfo {
    /// Declared module name (e.g. `github.com/my-org/service`).
    pub name: String,
    /// Directory containing the `go.mod` file.
    pub dir: PathBuf,
    /// `replace` directives mapping original package paths to replacement paths.
    pub replacements: HashMap<String, String>,
}

/// Go module and package path resolver.
#[derive(Debug, Clone)]
pub struct GoResolver {
    workspace_root: PathBuf,
    modules: Vec<GoModuleInfo>,
}

impl GoResolver {
    /// Create a new resolver for the designated workspace root.
    /// Automatically discovers and parses `go.mod` files in the workspace.
    pub fn new(workspace_root: impl Into<PathBuf>) -> Self {
        let root = workspace_root.into();
        let mut resolver = Self {
            workspace_root: root.clone(),
            modules: Vec::new(),
        };

        resolver.discover_modules();
        resolver
    }

    /// Add an explicit module definition.
    pub fn add_module(&mut self, name: impl Into<String>, dir: impl Into<PathBuf>) {
        self.modules.push(GoModuleInfo {
            name: name.into(),
            dir: dir.into(),
            replacements: HashMap::new(),
        });
    }

    /// Add an explicit module with replacements.
    pub fn add_module_with_replacements(
        &mut self,
        name: impl Into<String>,
        dir: impl Into<PathBuf>,
        replacements: HashMap<String, String>,
    ) {
        self.modules.push(GoModuleInfo {
            name: name.into(),
            dir: dir.into(),
            replacements,
        });
    }

    fn discover_modules(&mut self) {
        // 1. Check root go.mod
        let root_mod = self.workspace_root.join("go.mod");
        if root_mod.is_file() {
            if let Ok(info) = parse_go_mod(&root_mod) {
                self.modules.push(info);
            }
        }

        // 2. Check go.work
        let go_work = self.workspace_root.join("go.work");
        if go_work.is_file() {
            if let Ok(content) = fs::read_to_string(&go_work) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    let dir_candidate = trimmed
                        .trim_start_matches("use")
                        .trim()
                        .trim_matches('(')
                        .trim_matches(')')
                        .trim();
                    if !dir_candidate.is_empty() && !dir_candidate.starts_with("//") {
                        let mod_path = self.workspace_root.join(dir_candidate).join("go.mod");
                        if mod_path.is_file() {
                            if let Ok(info) = parse_go_mod(&mod_path) {
                                if !self.modules.iter().any(|m| m.dir == info.dir) {
                                    self.modules.push(info);
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Scan subdirectories up to depth 3 for multi-module monorepos
        let mut dirs_to_visit = vec![(self.workspace_root.clone(), 0usize)];
        while let Some((dir, depth)) = dirs_to_visit.pop() {
            if depth >= 3 {
                continue;
            }
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let sub_dir = entry.path();
                    if sub_dir.is_dir() {
                        let name = entry.file_name();
                        let name_str = name.to_string_lossy();
                        if name_str.starts_with('.')
                            || matches!(
                                name_str.as_ref(),
                                "node_modules" | "vendor" | "target" | "dist" | ".archon"
                            )
                        {
                            continue;
                        }
                        let sub_mod = sub_dir.join("go.mod");
                        if sub_mod.is_file() && sub_mod != root_mod {
                            if let Ok(info) = parse_go_mod(&sub_mod) {
                                if !self.modules.iter().any(|m| m.dir == info.dir) {
                                    self.modules.push(info);
                                }
                            }
                        }
                        dirs_to_visit.push((sub_dir, depth + 1));
                    }
                }
            }
        }
    }
}

impl PathResolver for GoResolver {
    fn resolve(&self, source_file: &Path, specifier: &str) -> Result<ResolvedPath, ResolverError> {
        let trimmed = specifier.trim();
        if trimmed.is_empty() {
            return Err(ResolverError::InvalidSpecifier(
                "Empty import specifier".to_string(),
            ));
        }

        // 1. Relative imports (e.g. `./pkg/auth`, `../util`)
        if trimmed.starts_with("./") || trimmed.starts_with("../") {
            let source_dir = source_file.parent().unwrap_or_else(|| Path::new("."));
            let target_dir = normalize_path(&source_dir.join(trimmed));

            if target_dir.is_dir() {
                return Ok(ResolvedPath::directory(target_dir, trimmed));
            }

            return Err(ResolverError::NotFound {
                specifier: trimmed.to_string(),
                source_file: source_file.to_path_buf(),
            });
        }

        // 2. Check registered modules and replacements
        for module in &self.modules {
            let resolved_spec = trimmed;
            let mut custom_dir = None;

            // Check replace directives
            for (old_path, new_path) in &module.replacements {
                if trimmed == old_path || trimmed.starts_with(&format!("{}/", old_path)) {
                    let suffix = &trimmed[old_path.len()..];
                    let replacement_candidate = if new_path.starts_with('.') {
                        normalize_path(
                            &module
                                .dir
                                .join(new_path)
                                .join(suffix.trim_start_matches('/')),
                        )
                    } else {
                        PathBuf::from(new_path).join(suffix.trim_start_matches('/'))
                    };

                    if replacement_candidate.is_dir() {
                        return Ok(ResolvedPath::directory(replacement_candidate, trimmed));
                    }

                    custom_dir = Some(replacement_candidate);
                    break;
                }
            }

            if let Some(target) = custom_dir {
                if target.is_dir() {
                    return Ok(ResolvedPath::directory(target, trimmed));
                }
            }

            // Check if specifier starts with module name
            if resolved_spec == module.name {
                let target_dir = normalize_path(&module.dir);
                return Ok(ResolvedPath::directory(target_dir, trimmed));
            }

            let mod_prefix = format!("{}/", module.name);
            if resolved_spec.starts_with(&mod_prefix) {
                let rel_path = &resolved_spec[mod_prefix.len()..];
                let target_dir = normalize_path(&module.dir.join(rel_path));

                if target_dir.is_dir() {
                    return Ok(ResolvedPath::directory(target_dir, trimmed));
                }

                // Even if directory doesn't physically exist yet in test/mock, return normalized target
                return Ok(ResolvedPath::directory(target_dir, trimmed));
            }
        }

        // 3. Go Standard Library imports
        // In Go, standard library packages never contain a '.' in their first path component
        // (e.g. `fmt`, `net/http`, `encoding/json`, `database/sql`, `testing`, `time`)
        let first_segment = trimmed.split('/').next().unwrap_or(trimmed);
        if !first_segment.contains('.') {
            return Ok(ResolvedPath::external(trimmed, trimmed));
        }

        // 4. External third-party packages (e.g. `github.com/gin-gonic/gin`)
        Ok(ResolvedPath::external(trimmed, trimmed))
    }

    fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    fn language_id(&self) -> &'static str {
        "go"
    }
}

/// Parse a `go.mod` file extracting the module name and any `replace` directives.
pub fn parse_go_mod(go_mod_path: &Path) -> Result<GoModuleInfo, ResolverError> {
    let content = fs::read_to_string(go_mod_path).map_err(|e| ResolverError::ConfigError {
        path: go_mod_path.to_path_buf(),
        message: e.to_string(),
    })?;

    let dir = go_mod_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut module_name = String::new();
    let mut replacements = HashMap::new();
    let mut in_replace_block = false;

    for line in content.lines() {
        let trimmed = line.trim();

        // Skip comments and empty lines
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }

        if in_replace_block {
            if trimmed == ")" {
                in_replace_block = false;
                continue;
            }
            if let Some((old_part, new_part)) = trimmed.split_once("=>") {
                let old_str = old_part.trim().to_string();
                let new_str = new_part.trim().to_string();
                replacements.insert(old_str, new_str);
            }
            continue;
        }

        if let Some(stripped) = trimmed.strip_prefix("module ") {
            let mod_part = stripped.trim();
            module_name = mod_part.to_string();
        } else if trimmed == "replace (" {
            in_replace_block = true;
        } else if let Some(stripped) = trimmed.strip_prefix("replace ") {
            let rest = stripped.trim();
            if let Some((old_part, new_part)) = rest.split_once("=>") {
                let old_str = old_part.trim().to_string();
                let new_str = new_part.trim().to_string();
                replacements.insert(old_str, new_str);
            }
        }
    }

    if module_name.is_empty() {
        return Err(ResolverError::ConfigError {
            path: go_mod_path.to_path_buf(),
            message: "Missing 'module' directive in go.mod".to_string(),
        });
    }

    Ok(GoModuleInfo {
        name: module_name,
        dir,
        replacements,
    })
}
