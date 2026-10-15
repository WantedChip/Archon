//! Configuration module for Archon architectural rules, layers, and policies.
//!
//! Provides declarative schema definitions, JSON/YAML deserialization with syntax
//! and line error reporting, semantic validation, directory discovery, and
//! automated JSON Schema generation.

pub mod schema;
pub mod validator;

pub use schema::{
    default_ignore_patterns, ArchonConfig, BaselineConfig, CyclesConfig, LayerDefinition,
    PublicApiConfig, RuleDefinition, RuleMode, RuleSeverity,
};
pub use validator::{ConfigValidationError, ConfigValidator};

use crate::error::{ArchonError, Result};

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

/// Standard configuration file names searched during directory discovery in priority order.
pub const CONFIG_FILENAMES: &[&str] = &[
    "archon.config.json",
    "archon.config.yaml",
    "archon.config.yml",
];

/// Parse and validate an `ArchonConfig` from a JSON string.
///
/// Returns detailed syntax and line error diagnostics on parse failures,
/// and semantic validation errors if layer definitions, rules, or globs are invalid.
pub fn from_json_str(content: &str) -> Result<ArchonConfig> {
    let config: ArchonConfig = serde_json::from_str(content).map_err(|e| {
        ArchonError::ConfigError(format!(
            "JSON syntax error at line {}, column {}: {}",
            e.line(),
            e.column(),
            e
        ))
    })?;

    ConfigValidator::validate_with_source(&config, content)
        .map_err(|e| ArchonError::ConfigError(e.to_string()))?;

    Ok(config)
}

/// Parse and validate an `ArchonConfig` from a YAML string.
///
/// Returns detailed syntax and line error diagnostics on parse failures,
/// and semantic validation errors if layer definitions, rules, or globs are invalid.
pub fn from_yaml_str(content: &str) -> Result<ArchonConfig> {
    let config: ArchonConfig = serde_yaml::from_str(content).map_err(|e| {
        if let Some(loc) = e.location() {
            ArchonError::ConfigError(format!(
                "YAML syntax error at line {}, column {}: {}",
                loc.line(),
                loc.column(),
                e
            ))
        } else {
            ArchonError::ConfigError(format!("YAML syntax error: {}", e))
        }
    })?;

    ConfigValidator::validate_with_source(&config, content)
        .map_err(|e| ArchonError::ConfigError(e.to_string()))?;

    Ok(config)
}

/// Parse and validate an `ArchonConfig` from a string, auto-detecting JSON vs YAML format.
pub fn from_str_auto(content: &str) -> Result<ArchonConfig> {
    let trimmed = content.trim();
    if trimmed.starts_with('{') {
        from_json_str(content)
    } else {
        match from_yaml_str(content) {
            Ok(cfg) => Ok(cfg),
            Err(yaml_err) => {
                // If YAML parsing failed, also attempt JSON before returning error
                match from_json_str(content) {
                    Ok(cfg) => Ok(cfg),
                    Err(_) => Err(yaml_err),
                }
            }
        }
    }
}

/// Generate the JSON Schema (Draft-07) root schema object for `ArchonConfig`.
pub fn generate_schema() -> schemars::schema::RootSchema {
    schemars::schema_for!(ArchonConfig)
}

/// Generate a standardized, pretty-printed JSON Schema string for editor autocompletion (VS Code).
pub fn generate_schema_json() -> Result<String> {
    serde_json::to_string_pretty(&generate_schema())
        .map_err(|e| ArchonError::ConfigError(format!("Failed to serialize JSON schema: {}", e)))
}

#[cfg(not(target_arch = "wasm32"))]
/// Search up the directory hierarchy starting from `start_dir` for an Archon configuration file.
///
/// Searches for `archon.config.json`, `archon.config.yaml`, and `archon.config.yml` in order.
pub fn find_config_file(start_dir: impl AsRef<Path>) -> Option<PathBuf> {
    let mut current = start_dir.as_ref().to_path_buf();
    if current.is_file() {
        if let Some(parent) = current.parent() {
            current = parent.to_path_buf();
        }
    }

    loop {
        for filename in CONFIG_FILENAMES {
            let candidate = current.join(filename);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        if !current.pop() {
            break;
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
/// Load and validate configuration from a specific file path on disk.
pub fn from_file(path: impl AsRef<Path>) -> Result<ArchonConfig> {
    let path = path.as_ref();
    let content = std::fs::read_to_string(path).map_err(|e| {
        ArchonError::ConfigError(format!(
            "Failed to read config file '{}': {}",
            path.display(),
            e
        ))
    })?;

    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    match ext.to_lowercase().as_str() {
        "json" => from_json_str(&content),
        "yaml" | "yml" => from_yaml_str(&content),
        _ => from_str_auto(&content),
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Discover an Archon configuration file searching up from `start_dir`, then parse and validate it.
///
/// Returns the parsed configuration and the absolute/canonical path to the discovered config file.
pub fn discover(start_dir: impl AsRef<Path>) -> Result<(ArchonConfig, PathBuf)> {
    let start = start_dir.as_ref();
    if let Some(path) = find_config_file(start) {
        let config = from_file(&path)?;
        Ok((config, path))
    } else {
        Err(ArchonError::ConfigError(format!(
            "No Archon configuration file ({}) found in '{}' or any parent directory",
            CONFIG_FILENAMES.join(", "),
            start.display()
        )))
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Discover and load the Archon configuration file starting from the current working directory.
pub fn discover_from_current_dir() -> Result<(ArchonConfig, PathBuf)> {
    let cwd = std::env::current_dir().map_err(|e| {
        ArchonError::ConfigError(format!("Failed to determine current directory: {}", e))
    })?;
    discover(cwd)
}

impl ArchonConfig {
    /// Parse and validate an `ArchonConfig` from a JSON string.
    pub fn from_json_str(content: &str) -> Result<Self> {
        from_json_str(content)
    }

    /// Parse and validate an `ArchonConfig` from a YAML string.
    pub fn from_yaml_str(content: &str) -> Result<Self> {
        from_yaml_str(content)
    }

    /// Parse and validate an `ArchonConfig` from a string, auto-detecting JSON vs YAML.
    pub fn from_str_auto(content: &str) -> Result<Self> {
        from_str_auto(content)
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Load and validate configuration from a file on disk.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        from_file(path)
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Discover, load, and validate configuration searching up from `start_dir`.
    pub fn discover(start_dir: impl AsRef<Path>) -> Result<(Self, PathBuf)> {
        discover(start_dir)
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Discover, load, and validate configuration searching up from the current working directory.
    pub fn discover_from_current_dir() -> Result<(Self, PathBuf)> {
        discover_from_current_dir()
    }
}
