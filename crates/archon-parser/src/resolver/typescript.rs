//! TypeScript and JavaScript path and module resolution adapter.
//!
//! Resolves relative imports, `tsconfig.json` / `jsconfig.json` path aliases (`compilerOptions.paths`),
//! `compilerOptions.baseUrl`, index barrel files, multi-dialect extensions, and node_modules / external packages.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::resolver::{normalize_path, PathResolver, ResolvedPath, ResolvedTarget, ResolverError};

/// Supported file extensions in priority order for TypeScript/JavaScript module resolution.
pub const TS_EXTENSIONS: &[&str] = &["ts", "tsx", "d.ts", "js", "jsx", "mjs", "cjs", "mts", "cts"];

/// Supported index barrel filenames in priority order.
pub const TS_INDEX_FILES: &[&str] = &[
    "index.ts",
    "index.tsx",
    "index.d.ts",
    "index.js",
    "index.jsx",
    "index.mjs",
    "index.cjs",
    "index.mts",
    "index.cts",
];

/// Internal deserialization structure for tsconfig compilerOptions.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct CompilerOptions {
    #[serde(rename = "baseUrl")]
    pub base_url: Option<String>,
    pub paths: Option<HashMap<String, Vec<String>>>,
}

/// Internal deserialization structure for tsconfig.json / jsconfig.json.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct TsConfig {
    #[serde(rename = "compilerOptions")]
    pub compiler_options: Option<CompilerOptions>,
}

/// TypeScript and JavaScript module path resolver.
#[derive(Debug, Clone)]
pub struct TypeScriptResolver {
    workspace_root: PathBuf,
    tsconfig_dir: PathBuf,
    base_url: Option<PathBuf>,
    paths: HashMap<String, Vec<String>>,
}

impl TypeScriptResolver {
    /// Create a new resolver for the designated workspace root.
    /// Automatically searches for `tsconfig.json` or `jsconfig.json` in `workspace_root`.
    pub fn new(workspace_root: impl Into<PathBuf>) -> Self {
        let root = workspace_root.into();
        let mut resolver = Self {
            tsconfig_dir: root.clone(),
            workspace_root: root,
            base_url: None,
            paths: HashMap::new(),
        };

        // Attempt to auto-load tsconfig.json or jsconfig.json
        let tsconfig_path = resolver.workspace_root.join("tsconfig.json");
        let jsconfig_path = resolver.workspace_root.join("jsconfig.json");

        if tsconfig_path.is_file() {
            let _ = resolver.load_config_file(&tsconfig_path);
        } else if jsconfig_path.is_file() {
            let _ = resolver.load_config_file(&jsconfig_path);
        }

        resolver
    }

    /// Create a resolver with an explicit configuration file path.
    pub fn with_config(
        workspace_root: impl Into<PathBuf>,
        config_path: &Path,
    ) -> Result<Self, ResolverError> {
        let root = workspace_root.into();
        let mut resolver = Self {
            tsconfig_dir: config_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| root.clone()),
            workspace_root: root,
            base_url: None,
            paths: HashMap::new(),
        };
        resolver.load_config_file(config_path)?;
        Ok(resolver)
    }

    /// Create a resolver directly with raw tsconfig JSON string.
    pub fn with_tsconfig_str(
        workspace_root: impl Into<PathBuf>,
        json_content: &str,
    ) -> Result<Self, ResolverError> {
        let root = workspace_root.into();
        let mut resolver = Self {
            tsconfig_dir: root.clone(),
            workspace_root: root,
            base_url: None,
            paths: HashMap::new(),
        };
        resolver.parse_and_apply_config(json_content, &resolver.workspace_root.clone())?;
        Ok(resolver)
    }

    /// Explicitly configure path aliases and base_url.
    pub fn with_paths(
        workspace_root: impl Into<PathBuf>,
        base_url: Option<impl Into<PathBuf>>,
        paths: HashMap<String, Vec<String>>,
    ) -> Self {
        let root = workspace_root.into();
        let resolved_base = base_url.map(|b| {
            let p = b.into();
            if p.is_absolute() {
                p
            } else {
                root.join(p)
            }
        });
        Self {
            tsconfig_dir: root.clone(),
            workspace_root: root,
            base_url: resolved_base,
            paths,
        }
    }

    fn load_config_file(&mut self, config_path: &Path) -> Result<(), ResolverError> {
        let content = fs::read_to_string(config_path).map_err(|e| ResolverError::ConfigError {
            path: config_path.to_path_buf(),
            message: e.to_string(),
        })?;
        let config_dir = config_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.workspace_root.clone());
        self.tsconfig_dir = config_dir.clone();
        self.parse_and_apply_config(&content, &config_dir)
    }

    fn parse_and_apply_config(
        &mut self,
        json_content: &str,
        config_dir: &Path,
    ) -> Result<(), ResolverError> {
        let clean_json = strip_json_comments_and_trailing_commas(json_content);
        let tsconfig: TsConfig =
            serde_json::from_str(&clean_json).map_err(|e| ResolverError::ConfigError {
                path: config_dir.join("tsconfig.json"),
                message: e.to_string(),
            })?;

        if let Some(opts) = tsconfig.compiler_options {
            if let Some(base) = opts.base_url {
                let base_path = PathBuf::from(&base);
                let resolved = if base_path.is_absolute() {
                    base_path
                } else {
                    config_dir.join(base_path)
                };
                self.base_url = Some(normalize_path(&resolved));
            }

            if let Some(paths) = opts.paths {
                self.paths = paths;
            }
        }

        Ok(())
    }

    /// Returns true if `candidate` stays within `self.workspace_root` after normalization
    /// (and canonicalization when both paths exist on disk).
    fn is_within_workspace(&self, candidate: &Path) -> bool {
        let norm_root = normalize_path(&self.workspace_root);
        let norm_candidate = normalize_path(candidate);
        if !norm_candidate.starts_with(&norm_root) {
            return false;
        }
        if let (Ok(canon_root), Ok(canon_cand)) = (
            fs::canonicalize(&self.workspace_root),
            fs::canonicalize(&norm_candidate),
        ) {
            return canon_cand.starts_with(&canon_root);
        }
        true
    }

    /// Attempt to probe a candidate file or directory into a concrete existing file.
    fn probe_candidate(&self, candidate: &Path) -> Option<PathBuf> {
        let norm = normalize_path(candidate);

        // 1. Exact file match
        if norm.is_file() {
            return Some(norm);
        }

        // 2. ESM import remapping: if candidate ends in .js/.jsx/.mjs/.cjs, try .ts/.tsx/.d.ts first
        if let Some(ext) = norm.extension().and_then(|s| s.to_str()) {
            if ext == "js" || ext == "jsx" || ext == "mjs" || ext == "cjs" {
                let stem = norm.with_extension("");
                for ts_ext in &["ts", "tsx", "d.ts"] {
                    let mut os = stem.as_os_str().to_os_string();
                    os.push(".");
                    os.push(ts_ext);
                    let ts_candidate = PathBuf::from(os);
                    if ts_candidate.is_file() {
                        return Some(normalize_path(&ts_candidate));
                    }
                }
            }
        }

        // 3. Probe with extensions (.ts, .tsx, .d.ts, .js, .jsx, etc.)
        for ext in TS_EXTENSIONS {
            let mut os = norm.as_os_str().to_os_string();
            os.push(".");
            os.push(ext);
            let with_ext = PathBuf::from(os);
            if with_ext.is_file() {
                return Some(normalize_path(&with_ext));
            }
        }

        // 4. Directory index probing (index.ts, index.tsx, index.js, etc.)
        if norm.is_dir() {
            // Check package.json in directory if present
            let pkg_json = norm.join("package.json");
            if pkg_json.is_file() {
                if let Ok(content) = fs::read_to_string(&pkg_json) {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&content) {
                        for field in &["types", "typings", "module", "main"] {
                            if let Some(entry) = parsed.get(field).and_then(|v| v.as_str()) {
                                let entry_path = norm.join(entry);
                                if let Some(found) = self.probe_candidate(&entry_path) {
                                    return Some(found);
                                }
                            }
                        }
                    }
                }
            }

            for index_file in TS_INDEX_FILES {
                let index_path = norm.join(index_file);
                if index_path.is_file() {
                    return Some(normalize_path(&index_path));
                }
            }
        }

        None
    }

    /// Match a specifier against configured tsconfig `paths` aliases.
    fn resolve_path_alias(&self, specifier: &str) -> Option<PathBuf> {
        let base_dir = self.base_url.as_ref().unwrap_or(&self.tsconfig_dir);

        // 1. Exact match in paths
        if let Some(targets) = self.paths.get(specifier) {
            for target in targets {
                let candidate = base_dir.join(target);
                if let Some(found) = self.probe_candidate(&candidate) {
                    return Some(found);
                }
            }
        }

        // 2. Wildcard pattern matching (e.g. "@core/*" -> "src/core/*")
        // TypeScript picks the longest prefix match.
        let mut matching_patterns: Vec<(&String, &Vec<String>, usize)> = Vec::new();

        for (pattern, targets) in &self.paths {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                if specifier.starts_with(prefix)
                    && specifier.ends_with(suffix)
                    && specifier.len() >= prefix.len() + suffix.len()
                {
                    matching_patterns.push((pattern, targets, prefix.len()));
                }
            }
        }

        // Sort descending by prefix length (longest prefix match first)
        matching_patterns.sort_by_key(|b| std::cmp::Reverse(b.2));

        for (pattern, targets, prefix_len) in matching_patterns {
            let (_, suffix) = pattern.split_once('*').unwrap();
            let matched_sub = &specifier[prefix_len..specifier.len() - suffix.len()];

            for target in targets {
                let replaced = target.replace('*', matched_sub);
                let candidate = base_dir.join(replaced);
                if let Some(found) = self.probe_candidate(&candidate) {
                    return Some(found);
                }
            }
        }

        None
    }

    /// Probe node_modules in workspace
    fn resolve_node_modules(&self, specifier: &str) -> Option<ResolvedPath> {
        let node_modules_root = normalize_path(&self.workspace_root.join("node_modules"));
        let node_modules_dir = normalize_path(&node_modules_root.join(specifier));
        if !node_modules_dir.starts_with(&node_modules_root)
            || !self.is_within_workspace(&node_modules_dir)
        {
            return None;
        }
        if let Some(found) = self.probe_candidate(&node_modules_dir) {
            if self.is_within_workspace(&found) {
                return Some(ResolvedPath {
                    target: ResolvedTarget::File(found),
                    raw_specifier: specifier.to_string(),
                    is_external: true,
                });
            }
        }

        None
    }
}

impl PathResolver for TypeScriptResolver {
    fn resolve(&self, source_file: &Path, specifier: &str) -> Result<ResolvedPath, ResolverError> {
        let trimmed = specifier.trim();
        if trimmed.is_empty() {
            return Err(ResolverError::InvalidSpecifier(
                "Empty import specifier".to_string(),
            ));
        }

        // 1. Relative imports (./, ../)
        if trimmed.starts_with("./")
            || trimmed.starts_with("../")
            || trimmed == "."
            || trimmed == ".."
        {
            let source_dir = source_file.parent().unwrap_or_else(|| Path::new("."));
            let candidate = source_dir.join(trimmed);

            if let Some(found) = self.probe_candidate(&candidate) {
                return Ok(ResolvedPath::file(found, trimmed));
            }

            return Err(ResolverError::NotFound {
                specifier: trimmed.to_string(),
                source_file: source_file.to_path_buf(),
            });
        }

        // 2. Absolute imports starting with / (relative to workspace or root)
        if trimmed.starts_with('/') {
            let candidate =
                normalize_path(&self.workspace_root.join(trimmed.trim_start_matches('/')));
            if !self.is_within_workspace(&candidate) {
                return Err(ResolverError::InvalidSpecifier(format!(
                    "Import path escapes workspace root: '{trimmed}'"
                )));
            }
            if let Some(found) = self.probe_candidate(&candidate) {
                if !self.is_within_workspace(&found) {
                    return Err(ResolverError::InvalidSpecifier(format!(
                        "Import path escapes workspace root: '{trimmed}'"
                    )));
                }
                return Ok(ResolvedPath::file(found, trimmed));
            }
        }

        // 3. Compiler options path aliases (@core/*, @/*, etc.)
        if let Some(found) = self.resolve_path_alias(trimmed) {
            return Ok(ResolvedPath::file(found, trimmed));
        }

        // 4. Compiler options baseUrl resolution (if baseUrl is set and specifier is non-relative)
        if let Some(base_dir) = &self.base_url {
            let candidate = base_dir.join(trimmed);
            if let Some(found) = self.probe_candidate(&candidate) {
                return Ok(ResolvedPath::file(found, trimmed));
            }
        }

        // 5. Node modules in workspace
        if let Some(res) = self.resolve_node_modules(trimmed) {
            return Ok(res);
        }

        // 6. Built-in Node modules and external packages (e.g. 'react', 'fs', 'path', '@types/node')
        Ok(ResolvedPath::external(trimmed, trimmed))
    }

    fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    fn language_id(&self) -> &'static str {
        "typescript"
    }
}

/// Helper to strip JSON comments (`// ...` and `/* ... */`) and trailing commas for tolerant parsing.
fn strip_json_comments_and_trailing_commas(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;

    while let Some(c) = chars.next() {
        if in_string {
            result.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }

        if c == '"' {
            in_string = true;
            result.push(c);
            continue;
        }

        if c == '/' {
            if let Some(&next) = chars.peek() {
                if next == '/' {
                    // Line comment: skip until newline
                    chars.next();
                    for next_char in chars.by_ref() {
                        if next_char == '\n' {
                            result.push('\n');
                            break;
                        }
                    }
                    continue;
                } else if next == '*' {
                    // Block comment: skip until */
                    chars.next();
                    let mut prev = ' ';
                    for next_char in chars.by_ref() {
                        if prev == '*' && next_char == '/' {
                            break;
                        }
                        if next_char == '\n' {
                            result.push('\n');
                        }
                        prev = next_char;
                    }
                    continue;
                }
            }
        }

        result.push(c);
    }

    // Clean up trailing commas before '}' or ']' (UTF-8 safe, outside string literals)
    let mut cleaned = String::with_capacity(result.len());
    let mut iter = result.chars().peekable();
    let mut in_str = false;
    let mut esc = false;
    while let Some(c) = iter.next() {
        if in_str {
            cleaned.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
            cleaned.push(c);
            continue;
        }
        if c == ',' {
            let mut lookahead = iter.clone();
            let next_non_ws = lookahead.find(|ch| !matches!(ch, ' ' | '\t' | '\r' | '\n'));
            if matches!(next_non_ws, Some('}') | Some(']')) {
                continue;
            }
        }
        cleaned.push(c);
    }

    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_json_comments() {
        let json = r#"
        // Configuration
        {
            /* compiler flags */
            "compilerOptions": {
                "baseUrl": ".", // current directory
                "paths": {
                    "@/*": ["src/*"],
                },
            },
        }
        "#;
        let cleaned = strip_json_comments_and_trailing_commas(json);
        let parsed: Result<TsConfig, _> = serde_json::from_str(&cleaned);
        assert!(parsed.is_ok(), "Failed to parse: {:?}", parsed.err());
        let config = parsed.unwrap();
        assert_eq!(
            config.compiler_options.unwrap().base_url,
            Some(".".to_string())
        );
    }

    #[test]
    fn test_strip_json_comments_preserves_utf8() {
        let json = r#"{
            // 日本語コメント
            "compilerOptions": {
                "baseUrl": "./café",
                "paths": {
                    "@日本語/*": ["src/café/*"],
                    "@comma/*": ["a, }"],
                },
            },
        }"#;
        let cleaned = strip_json_comments_and_trailing_commas(json);
        let config: TsConfig = serde_json::from_str(&cleaned).expect("UTF-8 tsconfig should parse");
        let opts = config.compiler_options.unwrap();
        assert_eq!(opts.base_url.as_deref(), Some("./café"));
        let paths = opts.paths.unwrap();
        assert_eq!(
            paths.get("@日本語/*").unwrap(),
            &vec!["src/café/*".to_string()]
        );
        assert_eq!(paths.get("@comma/*").unwrap(), &vec!["a, }".to_string()]);
    }

    #[test]
    fn test_probe_candidate_dotted_filenames() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();
        let target = src.join("user.service.ts");
        fs::write(&target, "export class UserService {}").unwrap();
        let decoys = src.join("user.ts");
        fs::write(&decoys, "export class Wrong {}").unwrap();
        let caller = src.join("index.ts");
        fs::write(&caller, "import './user.service';").unwrap();

        let resolver = TypeScriptResolver::new(root);
        let resolved = resolver.resolve(&caller, "./user.service").unwrap();
        assert_eq!(resolved.as_file(), Some(normalize_path(&target).as_path()));

        let resolved_esm = resolver.resolve(&caller, "./user.service.js").unwrap();
        assert_eq!(
            resolved_esm.as_file(),
            Some(normalize_path(&target).as_path())
        );
    }

    #[test]
    fn test_rejects_traversal_escaping_workspace_root() {
        let parent = tempfile::tempdir().unwrap();
        let workspace = parent.path().join("workspace");
        fs::create_dir_all(workspace.join("src")).unwrap();
        fs::create_dir_all(workspace.join("node_modules")).unwrap();
        let secret = parent.path().join("secret.ts");
        fs::write(&secret, "export const secret = 1;").unwrap();
        let caller = workspace.join("src/index.ts");
        fs::write(&caller, "").unwrap();

        let resolver = TypeScriptResolver::new(&workspace);

        let err = resolver.resolve(&caller, "/../secret");
        assert!(
            matches!(err, Err(ResolverError::InvalidSpecifier(_))),
            "Expected InvalidSpecifier for escaping absolute import, got {err:?}"
        );

        let nm_res = resolver.resolve_node_modules("../../secret");
        assert!(
            nm_res.is_none(),
            "node_modules traversal escaping workspace root must return None"
        );
    }
}
