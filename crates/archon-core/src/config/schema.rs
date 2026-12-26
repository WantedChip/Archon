//! Declarative configuration schema for Archon architectural guardrails.
//!
//! Defines the complete serde-compatible configuration model:
//! - [`ArchonConfig`]: Root configuration schema (`archon.config.json` / `archon.config.yaml`).
//! - [`LayerDefinition`]: Architectural layer definitions with glob patterns.
//! - [`RuleDefinition`]: Layer boundary dependency rules (allow/deny).
//! - [`CyclesConfig`]: Circular dependency analysis configuration.
//! - [`PublicApiConfig`]: Public API and facade visibility enforcement.
//! - [`BaselineConfig`]: Legacy baseline violation tracking (`archon.todo.json`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Severity level for rule violations and configuration diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RuleSeverity {
    /// Violation fails the check and halts CI/builds.
    #[default]
    Error,
    /// Violation generates a warning diagnostic without failing the check.
    Warn,
    /// Violation generates an informational diagnostic.
    Info,
    /// Rule is disabled.
    Off,
}

impl std::fmt::Display for RuleSeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Error => write!(f, "error"),
            Self::Warn => write!(f, "warn"),
            Self::Info => write!(f, "info"),
            Self::Off => write!(f, "off"),
        }
    }
}

/// Mode of enforcement for a layer boundary rule when a single target is specified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RuleMode {
    /// Target layer is permitted to be imported.
    Allow,
    /// Target layer is forbidden from being imported.
    #[default]
    Deny,
}

impl std::fmt::Display for RuleMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Allow => write!(f, "allow"),
            Self::Deny => write!(f, "deny"),
        }
    }
}

/// Definition of an architectural layer identified by name and file glob patterns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayerDefinition {
    /// Unique identifier for the layer (e.g. "domain", "infrastructure", "ui").
    pub name: String,

    /// Glob patterns matching source files belonging to this layer.
    #[serde(default)]
    pub patterns: Vec<String>,

    /// Optional human-readable description of the layer's architectural purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Optional explicit facade entry point for this layer (e.g. "src/domain/index.ts").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,

    /// Optional allowed dependencies (layers this layer is permitted to import).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_dependencies: Vec<String>,

    /// Optional parent layer for hierarchical/nested layer architectures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

impl LayerDefinition {
    /// Construct a new layer definition with a name and pattern list.
    pub fn new(name: impl Into<String>, patterns: Vec<String>) -> Self {
        Self {
            name: name.into(),
            patterns,
            description: None,
            facade: None,
            allowed_dependencies: Vec::new(),
            parent: None,
        }
    }

    /// Set an optional description.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Set an optional facade pattern or entry point.
    pub fn with_facade(mut self, facade: impl Into<String>) -> Self {
        self.facade = Some(facade.into());
        self
    }

    /// Set allowed dependencies for this layer.
    pub fn with_allowed_dependencies(mut self, deps: Vec<String>) -> Self {
        self.allowed_dependencies = deps;
        self
    }

    /// Set an optional parent layer.
    pub fn with_parent(mut self, parent: impl Into<String>) -> Self {
        self.parent = Some(parent.into());
        self
    }
}

/// Declarative boundary rule restricting dependencies between architectural layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleDefinition {
    /// Optional identifier or descriptive title for this rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    /// The source layer originating the dependency.
    pub from: String,

    /// Target layers explicitly permitted to be imported by `from`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,

    /// Target layers explicitly forbidden from being imported by `from`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deny: Vec<String>,

    /// Single target layer (used in combination with `mode`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,

    /// Enforcement mode (`allow` or `deny`) when `to` is specified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<RuleMode>,

    /// Diagnostic severity when this rule is violated. Defaults to `Error`.
    #[serde(default)]
    pub severity: RuleSeverity,

    /// Optional custom diagnostic message to display on violation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl RuleDefinition {
    /// Create a rule specifying allowed target layers for a source layer.
    pub fn allow(from: impl Into<String>, allow: Vec<String>) -> Self {
        Self {
            name: None,
            from: from.into(),
            allow,
            deny: Vec::new(),
            to: None,
            mode: None,
            severity: RuleSeverity::Error,
            message: None,
        }
    }

    /// Create a rule specifying denied target layers for a source layer.
    pub fn deny(from: impl Into<String>, deny: Vec<String>) -> Self {
        Self {
            name: None,
            from: from.into(),
            allow: Vec::new(),
            deny,
            to: None,
            mode: None,
            severity: RuleSeverity::Error,
            message: None,
        }
    }

    /// Set an optional name or label.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the violation severity.
    pub fn with_severity(mut self, severity: RuleSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Set a custom violation message.
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }
}

fn default_true() -> bool {
    true
}

/// Configuration for circular dependency analysis and enforcement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CyclesConfig {
    /// Whether circular dependency detection is enabled. Defaults to `true`.
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Diagnostic severity when a circular dependency is detected. Defaults to `Error`.
    #[serde(default)]
    pub severity: RuleSeverity,

    /// Maximum cycle search depth or path length. `None` indicates unbounded traversal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_depth: Option<usize>,

    /// Whether to ignore cycles formed solely by compile-time type-only imports. Defaults to `false`.
    #[serde(default)]
    pub ignore_type_only: bool,
}

impl Default for CyclesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            severity: RuleSeverity::Error,
            max_depth: None,
            ignore_type_only: false,
        }
    }
}

impl CyclesConfig {
    /// Creates a new `CyclesConfig` with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables circular dependency analysis.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the diagnostic severity for cycle violations.
    pub fn with_severity(mut self, severity: RuleSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Sets the maximum cycle traversal search depth or path length.
    pub fn with_max_depth(mut self, max_depth: Option<usize>) -> Self {
        self.max_depth = max_depth;
        self
    }

    /// Sets whether cycles formed solely by compile-time type-only imports are ignored.
    pub fn with_ignore_type_only(mut self, ignore: bool) -> Self {
        self.ignore_type_only = ignore;
        self
    }
}

/// Configuration for public API and facade visibility enforcement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicApiConfig {
    /// Whether public API visibility rules are enforced. Defaults to `false`.
    #[serde(default)]
    pub enabled: bool,

    /// Diagnostic severity when a private entity is accessed from outside. Defaults to `Error`.
    #[serde(default)]
    pub severity: RuleSeverity,

    /// Entry points defining public surfaces for the codebase or packages.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry_points: Vec<String>,

    /// Whether cross-layer imports must strictly pass through designated layer facades. Defaults to `false`.
    #[serde(default)]
    pub enforce_layer_facades: bool,
}

impl Default for PublicApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            severity: RuleSeverity::Error,
            entry_points: Vec::new(),
            enforce_layer_facades: false,
        }
    }
}

impl PublicApiConfig {
    /// Creates a new `PublicApiConfig` with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables public API enforcement.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the diagnostic severity for violations.
    pub fn with_severity(mut self, severity: RuleSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Sets public API entry points.
    pub fn with_entry_points(mut self, entry_points: Vec<String>) -> Self {
        self.entry_points = entry_points;
        self
    }

    /// Enables or disables strict layer facade enforcement.
    pub fn with_enforce_layer_facades(mut self, enforce: bool) -> Self {
        self.enforce_layer_facades = enforce;
        self
    }
}

fn default_baseline_path() -> String {
    "archon.todo.json".to_string()
}

/// Configuration for legacy baseline violation snapshots (`archon.todo.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BaselineConfig {
    /// Whether baseline violation tracking is enabled. Defaults to `false`.
    #[serde(default)]
    pub enabled: bool,

    /// Path to the baseline snapshot file. Defaults to `"archon.todo.json"`.
    #[serde(default = "default_baseline_path")]
    pub path: String,

    /// Whether to fail the check if untracked new violations are introduced. Defaults to `true`.
    #[serde(default = "default_true")]
    pub fail_on_untracked: bool,
}

impl Default for BaselineConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: default_baseline_path(),
            fail_on_untracked: true,
        }
    }
}

impl BaselineConfig {
    /// Creates a new `BaselineConfig` with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables baseline tracking.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the path to the baseline snapshot file.
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// Sets whether to fail on untracked violations.
    pub fn with_fail_on_untracked(mut self, fail: bool) -> Self {
        self.fail_on_untracked = fail;
        self
    }
}

fn default_root() -> String {
    ".".to_string()
}

/// Default file ignore patterns for common build output, dependencies, and cache directories.
pub fn default_ignore_patterns() -> Vec<String> {
    vec![
        "**/node_modules/**".to_string(),
        "**/target/**".to_string(),
        "**/dist/**".to_string(),
        "**/.git/**".to_string(),
        "**/vendor/**".to_string(),
        "**/__pycache__/**".to_string(),
        "**/.venv/**".to_string(),
    ]
}

fn default_version() -> Option<String> {
    Some("1".to_string())
}

/// Root configuration schema for Archon architectural boundary verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchonConfig {
    /// JSON Schema URI for editor autocompletion and validation.
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,

    /// Schema specification version (e.g. "1").
    #[serde(default = "default_version", skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,

    /// Root directory for path resolution. Defaults to `"."`.
    #[serde(default = "default_root")]
    pub root: String,

    /// Glob patterns for files or directories ignored during architectural scanning.
    #[serde(
        default = "default_ignore_patterns",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub ignore: Vec<String>,

    /// Architectural layer definitions partitioning the codebase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerDefinition>,

    /// Declarative boundary rules governing dependencies between layers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleDefinition>,

    /// Configuration for circular dependency detection.
    #[serde(default)]
    pub cycles: CyclesConfig,

    /// Configuration for public API and facade boundary enforcement.
    #[serde(default)]
    pub public_api: PublicApiConfig,

    /// Configuration for legacy baseline violation tracking.
    #[serde(default)]
    pub baseline: BaselineConfig,

    /// Whether inline ignore comments (`// archon-ignore`) require an explicit justification reason.
    #[serde(default)]
    pub require_ignore_reason: bool,
}

impl Default for ArchonConfig {
    fn default() -> Self {
        Self {
            schema: None,
            version: Some("1".to_string()),
            root: default_root(),
            ignore: default_ignore_patterns(),
            layers: Vec::new(),
            rules: Vec::new(),
            cycles: CyclesConfig::default(),
            public_api: PublicApiConfig::default(),
            baseline: BaselineConfig::default(),
            require_ignore_reason: false,
        }
    }
}

impl ArchonConfig {
    /// Configures whether inline ignore directives require an explicit justification reason.
    pub fn with_require_ignore_reason(mut self, require: bool) -> Self {
        self.require_ignore_reason = require;
        self
    }

    /// Sets the circular dependency configuration.
    pub fn with_cycles(mut self, cycles: CyclesConfig) -> Self {
        self.cycles = cycles;
        self
    }

    /// Sets the public API and facade configuration.
    pub fn with_public_api(mut self, public_api: PublicApiConfig) -> Self {
        self.public_api = public_api;
        self
    }

    /// Sets the legacy baseline configuration.
    pub fn with_baseline(mut self, baseline: BaselineConfig) -> Self {
        self.baseline = baseline;
        self
    }
}
