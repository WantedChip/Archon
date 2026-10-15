//! Semantic configuration validation engine for Archon.
//!
//! Validates `ArchonConfig` instances:
//! - Ensures layer names are non-empty, unique, and valid identifiers.
//! - Ensures all layer, ignore, and entry point glob patterns are syntactically valid.
//! - Verifies that rules and layer references point to declared, valid layers.
//! - Detects circular layer definitions across layer hierarchies and allowed dependencies.
//! - Pins error locations (1-based line and column numbers) when original source text is provided.

use std::collections::{HashMap, HashSet};
use thiserror::Error;

use super::schema::{ArchonConfig, LayerDefinition, RuleDefinition, RuleMode};

/// Specific configuration validation error with optional source text coordinates.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub struct ConfigValidationError {
    /// Human-readable diagnostic description of the validation failure.
    pub message: String,

    /// Configuration field or key associated with the error.
    pub field: Option<String>,

    /// 1-based line number in source text, if available.
    pub line: Option<usize>,

    /// 1-based column number in source text, if available.
    pub column: Option<usize>,
}

impl std::fmt::Display for ConfigValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.line, self.column) {
            (Some(l), Some(c)) => {
                write!(f, "at line {}, column {}: {}", l, c, self.message)
            }
            (Some(l), None) => {
                write!(f, "at line {}: {}", l, self.message)
            }
            (None, _) => {
                write!(f, "{}", self.message)
            }
        }
    }
}

/// Helper to locate the first occurrence of a token in source text.
pub fn find_token_location(source: &str, token: &str) -> (Option<usize>, Option<usize>) {
    if token.is_empty() {
        return (None, None);
    }
    for (line_idx, line) in source.lines().enumerate() {
        if let Some(col_idx) = line.find(token) {
            return (Some(line_idx + 1), Some(col_idx + 1));
        }
    }
    (None, None)
}

/// Semantic validator for Archon configuration files.
#[derive(Debug, Default)]
pub struct ConfigValidator;

impl ConfigValidator {
    /// Perform semantic validation on an `ArchonConfig` without source coordinates.
    pub fn validate(config: &ArchonConfig) -> Result<(), ConfigValidationError> {
        Self::validate_internal(config, None)
    }

    /// Perform semantic validation on an `ArchonConfig`, extracting line numbers from `source`.
    pub fn validate_with_source(
        config: &ArchonConfig,
        source: &str,
    ) -> Result<(), ConfigValidationError> {
        Self::validate_internal(config, Some(source))
    }

    fn validate_internal(
        config: &ArchonConfig,
        source: Option<&str>,
    ) -> Result<(), ConfigValidationError> {
        let make_err =
            |msg: String, field: Option<&str>, token: Option<&str>| -> ConfigValidationError {
                let (line, column) = match (source, token) {
                    (Some(src), Some(tok)) => find_token_location(src, tok),
                    _ => (None, None),
                };
                ConfigValidationError {
                    message: msg,
                    field: field.map(ToString::to_string),
                    line,
                    column,
                }
            };

        // 1. Validate layers
        let mut defined_layers = HashSet::new();
        for layer in &config.layers {
            let trimmed_name = layer.name.trim();
            if trimmed_name.is_empty() {
                return Err(make_err(
                    "Layer name cannot be empty".to_string(),
                    Some("layers[].name"),
                    Some("name"),
                ));
            }

            if !defined_layers.insert(layer.name.clone()) {
                return Err(make_err(
                    format!(
                        "Duplicate layer name '{}' defined in configuration",
                        layer.name
                    ),
                    Some("layers[].name"),
                    Some(&layer.name),
                ));
            }

            // Patterns must not be empty
            if layer.patterns.is_empty() {
                return Err(make_err(
                    format!(
                        "Layer '{}' has no glob patterns defined. Each layer must specify at least one pattern.",
                        layer.name
                    ),
                    Some("layers[].patterns"),
                    Some(&layer.name),
                ));
            }

            // Validate all glob patterns for this layer
            for pattern in &layer.patterns {
                if pattern.trim().is_empty() {
                    return Err(make_err(
                        format!("Layer '{}' contains an empty glob pattern", layer.name),
                        Some("layers[].patterns"),
                        Some(&layer.name),
                    ));
                }

                if let Err(e) = globset::Glob::new(pattern) {
                    return Err(make_err(
                        format!(
                            "Invalid glob pattern '{}' in layer '{}': {}",
                            pattern, layer.name, e
                        ),
                        Some("layers[].patterns"),
                        Some(pattern),
                    ));
                }
            }

            // Validate facade glob if present
            if let Some(ref facade) = layer.facade {
                if facade.trim().is_empty() {
                    return Err(make_err(
                        format!("Layer '{}' contains an empty facade pattern", layer.name),
                        Some("layers[].facade"),
                        Some(&layer.name),
                    ));
                }
                if let Err(e) = globset::Glob::new(facade) {
                    return Err(make_err(
                        format!(
                            "Invalid facade glob pattern '{}' in layer '{}': {}",
                            facade, layer.name, e
                        ),
                        Some("layers[].facade"),
                        Some(facade),
                    ));
                }
            }
        }

        // 2. Validate ignore patterns
        for pattern in &config.ignore {
            if pattern.trim().is_empty() {
                return Err(make_err(
                    "Configuration contains an empty ignore pattern".to_string(),
                    Some("ignore"),
                    Some("ignore"),
                ));
            }
            if let Err(e) = globset::Glob::new(pattern) {
                return Err(make_err(
                    format!("Invalid ignore glob pattern '{}': {}", pattern, e),
                    Some("ignore"),
                    Some(pattern),
                ));
            }
        }

        // 3. Validate public_api entry points
        for entry in &config.public_api.entry_points {
            if entry.trim().is_empty() {
                return Err(make_err(
                    "Public API configuration contains an empty entry point pattern".to_string(),
                    Some("public_api.entry_points"),
                    Some("entry_points"),
                ));
            }
            if let Err(e) = globset::Glob::new(entry) {
                return Err(make_err(
                    format!(
                        "Invalid public API entry point glob pattern '{}': {}",
                        entry, e
                    ),
                    Some("public_api.entry_points"),
                    Some(entry),
                ));
            }
        }

        // 4. Validate layer references in LayerDefinition
        let available_layers_str = if defined_layers.is_empty() {
            "(none)".to_string()
        } else {
            let mut list: Vec<&str> = defined_layers.iter().map(String::as_str).collect();
            list.sort_unstable();
            list.join(", ")
        };

        for layer in &config.layers {
            // Parent reference
            if let Some(ref parent) = layer.parent {
                if !defined_layers.contains(parent) {
                    return Err(make_err(
                        format!(
                            "Layer '{}' references non-existent parent layer '{}'. Available layers: {}",
                            layer.name, parent, available_layers_str
                        ),
                        Some("layers[].parent"),
                        Some(parent),
                    ));
                }
            }

            // Allowed dependencies references
            for dep in &layer.allowed_dependencies {
                if dep != "*" && !defined_layers.contains(dep) {
                    return Err(make_err(
                        format!(
                            "Layer '{}' references non-existent allowed dependency '{}'. Available layers: {}",
                            layer.name, dep, available_layers_str
                        ),
                        Some("layers[].allowed_dependencies"),
                        Some(dep),
                    ));
                }
            }
        }

        // 5. Validate rules and layer references
        for rule in &config.rules {
            // `from` layer reference
            if rule.from != "*" && !defined_layers.contains(&rule.from) {
                return Err(make_err(
                    format!(
                        "Rule references non-existent source layer '{}'. Available layers: {}",
                        rule.from, available_layers_str
                    ),
                    Some("rules[].from"),
                    Some(&rule.from),
                ));
            }

            // `allow` targets
            for target in &rule.allow {
                if target != "*" && !defined_layers.contains(target) {
                    return Err(make_err(
                        format!(
                            "Rule for layer '{}' references non-existent allowed layer '{}'. Available layers: {}",
                            rule.from, target, available_layers_str
                        ),
                        Some("rules[].allow"),
                        Some(target),
                    ));
                }
            }

            // `deny` targets
            for target in &rule.deny {
                if target != "*" && !defined_layers.contains(target) {
                    return Err(make_err(
                        format!(
                            "Rule for layer '{}' references non-existent denied layer '{}'. Available layers: {}",
                            rule.from, target, available_layers_str
                        ),
                        Some("rules[].deny"),
                        Some(target),
                    ));
                }
            }

            // `to` target
            if let Some(ref target) = rule.to {
                if target != "*" && !defined_layers.contains(target) {
                    return Err(make_err(
                        format!(
                            "Rule for layer '{}' references non-existent target layer '{}'. Available layers: {}",
                            rule.from, target, available_layers_str
                        ),
                        Some("rules[].to"),
                        Some(target),
                    ));
                }
            }

            // Target cannot be both allowed and denied in same rule
            for target in &rule.allow {
                if rule.deny.contains(target) {
                    return Err(make_err(
                        format!(
                            "Layer '{}' cannot be simultaneously allowed and denied in rule for '{}'",
                            target, rule.from
                        ),
                        Some("rules"),
                        Some(target),
                    ));
                }
            }
        }

        // 6. Check for circular layer definitions
        // 6a. Parent hierarchy cycles
        Self::check_parent_hierarchy_cycles(&config.layers, source)?;

        // 6b. Allowed dependency cycles across layers
        Self::check_allowed_dependency_cycles(&config.layers, &config.rules, source)?;

        Ok(())
    }

    /// Check for circular references in parent layer hierarchies.
    fn check_parent_hierarchy_cycles(
        layers: &[LayerDefinition],
        source: Option<&str>,
    ) -> Result<(), ConfigValidationError> {
        let mut parent_map: HashMap<&str, &str> = HashMap::new();
        for layer in layers {
            if let Some(ref parent) = layer.parent {
                parent_map.insert(layer.name.as_str(), parent.as_str());
            }
        }

        for start in parent_map.keys() {
            let mut visited: HashSet<&str> = HashSet::new();
            let mut curr = *start;
            let mut path = vec![curr];

            while let Some(&parent) = parent_map.get(curr) {
                if parent == *start {
                    path.push(parent);
                    let cycle_repr = path.join(" -> ");
                    let (line, column) = match source {
                        Some(src) => find_token_location(src, curr),
                        None => (None, None),
                    };
                    return Err(ConfigValidationError {
                        message: format!("Circular layer hierarchy detected: {}", cycle_repr),
                        field: Some("layers[].parent".to_string()),
                        line,
                        column,
                    });
                }
                if !visited.insert(parent) {
                    break;
                }
                curr = parent;
                path.push(curr);
            }
        }

        Ok(())
    }

    /// Check for circular dependencies formed by allowed layer relations.
    ///
    /// In architectural layering, cross-layer allowed dependencies must not form
    /// closed dependency cycles (e.g. A allows B and B allows A). Self-dependencies
    /// within the same layer are permitted.
    fn check_allowed_dependency_cycles(
        layers: &[LayerDefinition],
        rules: &[RuleDefinition],
        source: Option<&str>,
    ) -> Result<(), ConfigValidationError> {
        let mut adj: HashMap<String, HashSet<String>> = HashMap::new();

        // Populate from LayerDefinition.allowed_dependencies
        for layer in layers {
            for dep in &layer.allowed_dependencies {
                if dep != "*" && dep != &layer.name {
                    adj.entry(layer.name.clone())
                        .or_default()
                        .insert(dep.clone());
                }
            }
        }

        // Populate from RuleDefinition allowances
        for rule in rules {
            if rule.from == "*" {
                continue;
            }
            // `allow` targets
            for target in &rule.allow {
                if target != "*" && target != &rule.from {
                    adj.entry(rule.from.clone())
                        .or_default()
                        .insert(target.clone());
                }
            }
            // `to` target with RuleMode::Allow
            if let (Some(ref to), Some(RuleMode::Allow)) = (&rule.to, rule.mode) {
                if to != "*" && to != &rule.from {
                    adj.entry(rule.from.clone()).or_default().insert(to.clone());
                }
            }
        }

        // DFS cycle detection using 3 states: 0 = unvisited, 1 = visiting, 2 = visited
        let mut state: HashMap<&str, u8> = HashMap::new();
        let mut path: Vec<&str> = Vec::new();

        fn dfs<'a>(
            node: &'a str,
            adj: &'a HashMap<String, HashSet<String>>,
            state: &mut HashMap<&'a str, u8>,
            path: &mut Vec<&'a str>,
        ) -> Option<Vec<String>> {
            state.insert(node, 1);
            path.push(node);

            if let Some(neighbors) = adj.get(node) {
                // Sort for deterministic error reporting
                let mut sorted_neighbors: Vec<&str> =
                    neighbors.iter().map(String::as_str).collect();
                sorted_neighbors.sort_unstable();

                for next in sorted_neighbors {
                    if next == node {
                        continue;
                    }
                    match state.get(next) {
                        Some(1) => {
                            let cycle_start = path.iter().position(|&n| n == next).unwrap_or(0);
                            let mut cycle: Vec<String> =
                                path[cycle_start..].iter().map(|&s| s.to_string()).collect();
                            cycle.push(next.to_string());
                            return Some(cycle);
                        }
                        Some(2) => {}
                        _ => {
                            if let Some(cycle) = dfs(next, adj, state, path) {
                                return Some(cycle);
                            }
                        }
                    }
                }
            }

            path.pop();
            state.insert(node, 2);
            None
        }

        let mut all_nodes: Vec<&str> = adj.keys().map(String::as_str).collect();
        all_nodes.sort_unstable();

        for node in all_nodes {
            if state.get(node).copied().unwrap_or(0) == 0 {
                if let Some(cycle) = dfs(node, &adj, &mut state, &mut path) {
                    let offending_layer = cycle.first().cloned().unwrap_or_default();
                    let cycle_repr = cycle.join(" -> ");
                    let (line, column) = match source {
                        Some(src) => find_token_location(src, &offending_layer),
                        None => (None, None),
                    };
                    return Err(ConfigValidationError {
                        message: format!(
                            "Circular layer dependency definition detected: {}",
                            cycle_repr
                        ),
                        field: Some("rules[].allow".to_string()),
                        line,
                        column,
                    });
                }
            }
        }

        Ok(())
    }
}
