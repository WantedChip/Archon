//! Rust module and crate path resolution adapter.
//!
//! Resolves `crate::`, `super::`, `self::`, inline and external `mod` declarations,
//! and `Cargo.toml` workspace member paths across multi-crate repositories.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::resolver::{normalize_path, PathResolver, ResolvedPath, ResolverError};

/// Known Rust standard library and compiler root crates.
pub const RUST_STDLIB_CRATES: &[&str] = &["std", "core", "alloc", "proc_macro", "test"];

/// Metadata for a discovered Rust crate in a single or multi-crate workspace.
#[derive(Debug, Clone)]
pub struct RustCrateInfo {
    /// Package name as declared in Cargo.toml (e.g. `archon-core`).
    pub package_name: String,
    /// Identifier name used in Rust `use` statements (e.g. `archon_core`).
    pub normalized_name: String,
    /// Root directory containing the crate's `Cargo.toml`.
    pub root_dir: PathBuf,
    /// Primary source directory (`<root_dir>/src`).
    pub src_dir: PathBuf,
    /// Library root file if present (typically `<src_dir>/lib.rs`).
    pub lib_path: Option<PathBuf>,
    /// Binary root file if present (typically `<src_dir>/main.rs`).
    pub bin_path: Option<PathBuf>,
}

/// Rust module and crate path resolver.
#[derive(Debug, Clone)]
pub struct RustResolver {
    workspace_root: PathBuf,
    crates: HashMap<String, RustCrateInfo>,
}

impl RustResolver {
    /// Create a new resolver for the designated workspace root.
    /// Automatically discovers root `Cargo.toml` and any workspace member crates.
    pub fn new(workspace_root: impl Into<PathBuf>) -> Self {
        let root = workspace_root.into();
        let mut resolver = Self {
            workspace_root: root.clone(),
            crates: HashMap::new(),
        };

        resolver.discover_workspace_crates();
        resolver
    }

    /// Add an explicit crate configuration.
    pub fn add_crate(&mut self, crate_info: RustCrateInfo) {
        self.crates
            .insert(crate_info.normalized_name.clone(), crate_info);
    }

    fn discover_workspace_crates(&mut self) {
        let root_cargo = self.workspace_root.join("Cargo.toml");
        if !root_cargo.is_file() {
            return;
        }

        let content = match fs::read_to_string(&root_cargo) {
            Ok(c) => c,
            Err(_) => return,
        };

        let parsed: toml::Value = match toml::from_str(&content) {
            Ok(v) => v,
            Err(_) => return,
        };

        // Check if root is a virtual workspace
        if let Some(workspace) = parsed.get("workspace") {
            if let Some(members) = workspace.get("members").and_then(|m| m.as_array()) {
                for member_val in members {
                    if let Some(member_str) = member_val.as_str() {
                        self.discover_members_from_pattern(member_str);
                    }
                }
            }
        }

        // Also check if root itself is a package
        if parsed.get("package").is_some() {
            if let Some(info) = parse_crate_cargo_toml(&self.workspace_root) {
                self.crates.insert(info.normalized_name.clone(), info);
            }
        }
    }

    fn discover_members_from_pattern(&mut self, pattern: &str) {
        let norm_pattern = pattern.replace('\\', "/");
        let norm_pattern = norm_pattern.trim_start_matches("./");
        let is_glob = norm_pattern.contains('*')
            || norm_pattern.contains('?')
            || norm_pattern.contains('[')
            || norm_pattern.contains('{');

        if !is_glob {
            let member_dir = self.workspace_root.join(pattern);
            if member_dir.join("Cargo.toml").is_file() {
                if let Some(info) = parse_crate_cargo_toml(&member_dir) {
                    self.crates.insert(info.normalized_name.clone(), info);
                }
            }
            return;
        }

        let matcher = match globset::Glob::new(norm_pattern) {
            Ok(g) => g.compile_matcher(),
            Err(_) => return,
        };

        let max_depth = if norm_pattern.contains("**") {
            8
        } else {
            norm_pattern.split('/').count().max(1)
        };

        let mut stack = vec![(self.workspace_root.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if depth >= max_depth {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let sub_dir = entry.path();
                if !sub_dir.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with('.') || name_str == "target" || name_str == "node_modules" {
                    continue;
                }
                let rel = sub_dir
                    .strip_prefix(&self.workspace_root)
                    .unwrap_or(&sub_dir)
                    .to_string_lossy()
                    .replace('\\', "/");
                if matcher.is_match(&rel) && sub_dir.join("Cargo.toml").is_file() {
                    if let Some(info) = parse_crate_cargo_toml(&sub_dir) {
                        self.crates.insert(info.normalized_name.clone(), info);
                    }
                }
                if depth + 1 < max_depth {
                    stack.push((sub_dir, depth + 1));
                }
            }
        }
    }

    /// Identify which crate contains the given source file.
    pub fn find_enclosing_crate(&self, source_file: &Path) -> Option<&RustCrateInfo> {
        let source_key = comparable_path_key(source_file);
        let mut best_match: Option<(&RustCrateInfo, usize)> = None;

        for crate_info in self.crates.values() {
            let crate_key = comparable_path_key(&crate_info.root_dir);
            let is_inside = source_key == crate_key
                || source_key
                    .strip_prefix(&crate_key)
                    .is_some_and(|rest| rest.starts_with('/'));
            if is_inside {
                let len = crate_key.len();
                let is_better = match best_match {
                    Some((_, best_len)) => len > best_len,
                    None => true,
                };
                if is_better {
                    best_match = Some((crate_info, len));
                }
            }
        }

        best_match.map(|(info, _)| info)
    }

    /// Probe down a chain of module segments starting from a base directory.
    /// Returns the most specific existing `.rs` file matching the prefix segments.
    fn probe_module_hierarchy(&self, base_dir: &Path, segments: &[&str]) -> Option<PathBuf> {
        if segments.is_empty() {
            return None;
        }

        // Probe backwards from longest prefix match down to first segment
        for prefix_len in (1..=segments.len()).rev() {
            let sub_segments = &segments[..prefix_len];
            let mut candidate = base_dir.to_path_buf();
            for seg in sub_segments {
                candidate.push(seg);
            }

            // 1. Direct <path>.rs
            let rs_file = candidate.with_extension("rs");
            if rs_file.is_file() {
                return Some(normalize_path(&rs_file));
            }

            // 2. Directory <path>/mod.rs
            let mod_file = candidate.join("mod.rs");
            if mod_file.is_file() {
                return Some(normalize_path(&mod_file));
            }
        }

        None
    }

    /// Resolve `crate::...` path relative to the active crate root.
    fn resolve_crate_path(&self, source_file: &Path, specifier: &str) -> Option<PathBuf> {
        let trimmed = specifier
            .trim_start_matches("::")
            .trim_start_matches("crate::");
        let segments: Vec<&str> = trimmed.split("::").filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            return None;
        }

        let crate_info = self.find_enclosing_crate(source_file);
        let src_dir = crate_info
            .map(|c| c.src_dir.clone())
            .unwrap_or_else(|| self.workspace_root.join("src"));

        self.probe_module_hierarchy(&src_dir, &segments)
    }

    /// Resolve `super::...` or `self::...` path relative to current module.
    fn resolve_relative_path(&self, source_file: &Path, specifier: &str) -> Option<PathBuf> {
        let is_self = specifier.starts_with("self::");
        let super_count = if is_self {
            0
        } else {
            let mut count = 0;
            let mut rem = specifier;
            while let Some(rest) = rem.strip_prefix("super::") {
                count += 1;
                rem = rest;
            }
            count
        };

        let remainder = if is_self {
            specifier.trim_start_matches("self::")
        } else {
            let mut rem = specifier;
            while let Some(rest) = rem.strip_prefix("super::") {
                rem = rest;
            }
            rem
        };

        // Determine base module directory
        let file_name = source_file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let is_mod_or_root =
            file_name == "mod.rs" || file_name == "lib.rs" || file_name == "main.rs";

        let mut current_dir = source_file
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();

        if is_mod_or_root {
            // For mod.rs / lib.rs / main.rs, parent is already self's directory.
            // Each super:: ascends 1 level up.
            for _ in 0..super_count {
                current_dir = current_dir.parent()?.to_path_buf();
            }
        } else {
            // For a named file like `password.rs`, parent is already super (1st super level).
            // So super_count == 1 uses current_dir as-is.
            // super_count > 1 ascends super_count - 1 levels.
            if super_count > 1 {
                for _ in 1..super_count {
                    current_dir = current_dir.parent()?.to_path_buf();
                }
            } else if is_self {
                // For self:: in a named file, check submodules directory `<stem>/`
                let stem = source_file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let sub_dir = current_dir.join(stem);
                if sub_dir.is_dir() {
                    current_dir = sub_dir;
                }
            }
        }

        let segments: Vec<&str> = remainder.split("::").filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            // Point to mod.rs or lib.rs in current_dir
            let mod_file = current_dir.join("mod.rs");
            if mod_file.is_file() {
                return Some(normalize_path(&mod_file));
            }
            let lib_file = current_dir.join("lib.rs");
            if lib_file.is_file() {
                return Some(normalize_path(&lib_file));
            }
            let rs_file = current_dir.with_extension("rs");
            if rs_file.is_file() {
                return Some(normalize_path(&rs_file));
            }
            return None;
        }

        self.probe_module_hierarchy(&current_dir, &segments)
    }

    /// Resolve an external `mod foo;` declaration.
    fn resolve_mod_declaration(&self, source_file: &Path, mod_name: &str) -> Option<PathBuf> {
        let clean_name = strip_mod_prefix(mod_name)
            .unwrap_or(mod_name)
            .trim_matches(';')
            .trim();

        let file_name = source_file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");

        let base_dir = if file_name == "mod.rs" || file_name == "lib.rs" || file_name == "main.rs" {
            source_file
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        } else {
            // In Rust 2018+, submodules of `foo.rs` are located in `foo/`
            let stem = source_file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            source_file
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(stem)
        };

        // Check <base_dir>/<clean_name>.rs
        let rs_file = base_dir.join(format!("{}.rs", clean_name));
        if rs_file.is_file() {
            return Some(normalize_path(&rs_file));
        }

        // Check <base_dir>/<clean_name>/mod.rs
        let mod_rs = base_dir.join(clean_name).join("mod.rs");
        if mod_rs.is_file() {
            return Some(normalize_path(&mod_rs));
        }

        None
    }
}

impl PathResolver for RustResolver {
    fn resolve(&self, source_file: &Path, specifier: &str) -> Result<ResolvedPath, ResolverError> {
        let trimmed = specifier.trim();
        if trimmed.is_empty() {
            return Err(ResolverError::InvalidSpecifier(
                "Empty import specifier".to_string(),
            ));
        }

        // 1. Mod declaration (e.g. `mod foo;`, `pub mod foo;`, `pub(crate) mod foo;`, `pub(super) mod foo;`, `pub(in ...) mod foo;`)
        if strip_mod_prefix(trimmed).is_some() {
            if let Some(found) = self.resolve_mod_declaration(source_file, trimmed) {
                return Ok(ResolvedPath::file(found, trimmed));
            }

            return Err(ResolverError::NotFound {
                specifier: trimmed.to_string(),
                source_file: source_file.to_path_buf(),
            });
        }

        // 2. `crate::...` absolute crate imports
        if trimmed.starts_with("crate::") || trimmed.starts_with("::crate::") {
            if let Some(found) = self.resolve_crate_path(source_file, trimmed) {
                return Ok(ResolvedPath::file(found, trimmed));
            }

            return Err(ResolverError::NotFound {
                specifier: trimmed.to_string(),
                source_file: source_file.to_path_buf(),
            });
        }

        // 3. `super::...` and `self::...` relative imports
        if trimmed.starts_with("super::") || trimmed.starts_with("self::") {
            if let Some(found) = self.resolve_relative_path(source_file, trimmed) {
                return Ok(ResolvedPath::file(found, trimmed));
            }

            return Err(ResolverError::NotFound {
                specifier: trimmed.to_string(),
                source_file: source_file.to_path_buf(),
            });
        }

        // 4. Inter-crate workspace member dependencies (e.g. `archon_core::graph::CodeGraph`)
        let clean_spec = trimmed.trim_start_matches("::");
        let first_segment = clean_spec.split("::").next().unwrap_or(clean_spec);
        let normalized_crate = first_segment.replace('-', "_");

        if let Some(member_crate) = self.crates.get(&normalized_crate) {
            let segments: Vec<&str> = clean_spec
                .split("::")
                .skip(1)
                .filter(|s| !s.is_empty())
                .collect();

            if segments.is_empty() {
                // Point to crate entry point (lib.rs or main.rs)
                if let Some(lib) = &member_crate.lib_path {
                    return Ok(ResolvedPath::file(lib.clone(), trimmed));
                }
                if let Some(bin) = &member_crate.bin_path {
                    return Ok(ResolvedPath::file(bin.clone(), trimmed));
                }
                return Ok(ResolvedPath::directory(
                    member_crate.src_dir.clone(),
                    trimmed,
                ));
            }

            if let Some(found) = self.probe_module_hierarchy(&member_crate.src_dir, &segments) {
                return Ok(ResolvedPath::file(found, trimmed));
            }

            // Fallback to crate entry point
            if let Some(lib) = &member_crate.lib_path {
                return Ok(ResolvedPath::file(lib.clone(), trimmed));
            }
        }

        // 5. Rust standard library crates (std::*, core::*, alloc::*)
        if RUST_STDLIB_CRATES.contains(&first_segment) {
            return Ok(ResolvedPath::external(first_segment, trimmed));
        }

        // 6. External third-party crates (e.g. `serde::Serialize`, `thiserror::Error`)
        Ok(ResolvedPath::external(first_segment, trimmed))
    }

    fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    fn language_id(&self) -> &'static str {
        "rust"
    }
}

/// Parse a crate's `Cargo.toml` extracting package metadata and source files.
pub fn parse_crate_cargo_toml(crate_dir: &Path) -> Option<RustCrateInfo> {
    let cargo_path = crate_dir.join("Cargo.toml");
    let content = fs::read_to_string(&cargo_path).ok()?;
    let parsed: toml::Value = toml::from_str(&content).ok()?;

    let package = parsed.get("package")?;
    let package_name = package.get("name")?.as_str()?.to_string();
    let normalized_name = package_name.replace('-', "_");

    let src_dir = crate_dir.join("src");

    // Detect lib path
    let mut lib_path = None;
    if let Some(lib_table) = parsed.get("lib") {
        if let Some(path_str) = lib_table.get("path").and_then(|p| p.as_str()) {
            let p = crate_dir.join(path_str);
            if p.is_file() {
                lib_path = Some(normalize_path(&p));
            }
        }
    }
    if lib_path.is_none() {
        let default_lib = src_dir.join("lib.rs");
        if default_lib.is_file() {
            lib_path = Some(normalize_path(&default_lib));
        }
    }

    // Detect bin path
    let mut bin_path = None;
    let default_bin = src_dir.join("main.rs");
    if default_bin.is_file() {
        bin_path = Some(normalize_path(&default_bin));
    }

    Some(RustCrateInfo {
        package_name,
        normalized_name,
        root_dir: normalize_path(crate_dir),
        src_dir: normalize_path(&src_dir),
        lib_path,
        bin_path,
    })
}

fn strip_mod_prefix(trimmed: &str) -> Option<&str> {
    if let Some(rest) = trimmed.strip_prefix("mod ") {
        return Some(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("pub ") {
        return rest.trim_start().strip_prefix("mod ");
    }
    if let Some(rest) = trimmed.strip_prefix("pub(") {
        let (_, after_paren) = rest.split_once(')')?;
        return after_paren.trim_start().strip_prefix("mod ");
    }
    None
}

fn comparable_path_key(path: &Path) -> String {
    let norm = fs::canonicalize(path).unwrap_or_else(|_| normalize_path(path));
    let s = norm.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s);
    let s = s.trim_end_matches('/');
    if cfg!(windows) {
        s.to_ascii_lowercase()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rust_mod_visibility_prefixes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        let lib = root.join("src/lib.rs");
        let internal = root.join("src/internal.rs");
        fs::write(&lib, "").unwrap();
        fs::write(&internal, "").unwrap();

        let resolver = RustResolver::new(root);
        for spec in [
            "mod internal;",
            "pub mod internal;",
            "pub(crate) mod internal;",
            "pub(super) mod internal;",
            "pub(in crate::foo) mod internal;",
        ] {
            let resolved = resolver.resolve(&lib, spec).expect(spec);
            assert_eq!(
                resolved.as_file(),
                Some(normalize_path(&internal).as_path())
            );
        }
    }

    #[test]
    fn test_rust_workspace_glob_member_discovery() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"packages/*/rust\"]\n",
        )
        .unwrap();
        let crate_dir = root.join("packages/alpha/rust");
        fs::create_dir_all(crate_dir.join("src")).unwrap();
        fs::write(
            crate_dir.join("Cargo.toml"),
            "[package]\nname = \"alpha-rs\"\n",
        )
        .unwrap();
        let lib = crate_dir.join("src/lib.rs");
        fs::write(&lib, "").unwrap();

        let resolver = RustResolver::new(root);
        let enclosing = resolver.find_enclosing_crate(&lib).expect("crate found");
        assert_eq!(enclosing.normalized_name, "alpha_rs");
    }
}
