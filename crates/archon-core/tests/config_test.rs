//! Comprehensive integration and unit tests for Archon declarative configuration.
//!
//! Validates:
//! - JSON & YAML configuration deserialization.
//! - Sensible default values when optional fields are omitted.
//! - Detailed syntax and line/column error reporting on malformed files.
//! - Semantic validation diagnostics (unknown layer refs, invalid globs, duplicates, etc.).
//! - Circular layer definition detection (hierarchies and dependency rules).
//! - Automated Draft-07 JSON Schema generation.
//! - Directory hierarchy discovery and format precedence.

use archon_core::config::{
    find_config_file, from_file, from_json_str, from_str_auto, from_yaml_str, generate_schema,
    generate_schema_json, ArchonConfig, LayerDefinition, RuleDefinition, RuleMode, RuleSeverity,
    CONFIG_FILENAMES,
};
use std::fs;

#[test]
fn test_valid_json_config() {
    let json_data = r#"{
  "$schema": "https://archon.dev/schema.json",
  "version": "1",
  "root": ".",
  "ignore": ["**/tests/**", "**/fixtures/**"],
  "layers": [
    {
      "name": "domain",
      "patterns": ["src/domain/**"],
      "description": "Pure domain entities and business rules",
      "facade": "src/domain/index.ts"
    },
    {
      "name": "application",
      "patterns": ["src/application/**"],
      "description": "Use cases and application logic"
    },
    {
      "name": "infrastructure",
      "patterns": ["src/infrastructure/**"],
      "description": "Database, external APIs, and adapters"
    },
    {
      "name": "presentation",
      "patterns": ["src/presentation/**", "src/ui/**"],
      "description": "User interface and API controllers"
    }
  ],
  "rules": [
    {
      "name": "Presentation to application",
      "from": "presentation",
      "allow": ["application"],
      "severity": "error"
    },
    {
      "name": "Application to domain",
      "from": "application",
      "allow": ["domain"],
      "severity": "error"
    },
    {
      "name": "Infrastructure to domain",
      "from": "infrastructure",
      "allow": ["domain"],
      "severity": "warn"
    },
    {
      "name": "Domain isolation",
      "from": "domain",
      "deny": ["infrastructure", "presentation", "application"],
      "severity": "error",
      "message": "Domain layer must remain strictly decoupled from outer layers"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error",
    "max_depth": 10,
    "ignore_type_only": true
  },
  "public_api": {
    "enabled": true,
    "severity": "warn",
    "entry_points": ["src/index.ts"],
    "enforce_layer_facades": true
  },
  "baseline": {
    "enabled": true,
    "path": "archon.todo.json",
    "fail_on_untracked": true
  },
  "require_ignore_reason": true
}"#;

    let config = from_json_str(json_data).expect("Valid JSON config should parse");
    assert_eq!(config.version.as_deref(), Some("1"));
    assert_eq!(config.layers.len(), 4);
    assert_eq!(config.rules.len(), 4);
    assert!(config.cycles.enabled);
    assert_eq!(config.cycles.severity, RuleSeverity::Error);
    assert_eq!(config.cycles.max_depth, Some(10));
    assert!(config.cycles.ignore_type_only);
    assert!(config.public_api.enabled);
    assert_eq!(config.public_api.severity, RuleSeverity::Warn);
    assert!(config.public_api.enforce_layer_facades);
    assert!(config.baseline.enabled);
    assert_eq!(config.baseline.path, "archon.todo.json");
    assert!(config.baseline.fail_on_untracked);
    assert!(config.require_ignore_reason);

    // Verify round-trip serialization
    let serialized = serde_json::to_string(&config).expect("Serialization must succeed");
    let reparsed = from_json_str(&serialized).expect("Reparsing must succeed");
    assert_eq!(config, reparsed);
}

#[test]
fn test_valid_yaml_config() {
    let yaml_data = r#"
version: "1"
root: "."
layers:
  - name: core
    patterns:
      - "crates/archon-core/**"
    description: "Core algorithms and data structures"
  - name: parser
    patterns:
      - "crates/archon-parser/**"
    allowed_dependencies:
      - core
  - name: cli
    patterns:
      - "crates/archon-cli/**"
rules:
  - from: cli
    allow:
      - core
      - parser
    severity: error
cycles:
  enabled: true
  severity: error
public_api:
  enabled: false
"#;

    let config = from_yaml_str(yaml_data).expect("Valid YAML config should parse");
    assert_eq!(config.layers.len(), 3);
    assert_eq!(config.rules.len(), 1);
    assert_eq!(config.rules[0].from, "cli");
    assert_eq!(config.rules[0].allow, vec!["core", "parser"]);
    assert_eq!(config.rules[0].severity, RuleSeverity::Error);
}

#[test]
fn test_sensible_defaults() {
    let empty_json = "{}";
    let config = from_json_str(empty_json).expect("Empty JSON should parse with sensible defaults");

    assert_eq!(config.version.as_deref(), Some("1"));
    assert_eq!(config.root, ".");
    assert!(!config.ignore.is_empty());
    assert!(config.ignore.contains(&"**/node_modules/**".to_string()));
    assert!(config.ignore.contains(&"**/target/**".to_string()));
    assert!(config.layers.is_empty());
    assert!(config.rules.is_empty());
    assert!(config.cycles.enabled);
    assert_eq!(config.cycles.severity, RuleSeverity::Error);
    assert!(!config.cycles.ignore_type_only);
    assert!(!config.public_api.enabled);
    assert!(!config.baseline.enabled);
    assert_eq!(config.baseline.path, "archon.todo.json");
    assert!(config.baseline.fail_on_untracked);
    assert!(!config.require_ignore_reason);
}

#[test]
fn test_json_syntax_error_with_line_column() {
    let malformed_json = "{\n  \"version\": \"1\",\n  \"layers\": [\n}";
    let result = from_json_str(malformed_json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("JSON syntax error at line 4"),
        "Expected error at line 4, got: {}",
        err_msg
    );
}

#[test]
fn test_yaml_syntax_error_with_line_column() {
    let malformed_yaml = "version: 1\nlayers:\n  - name: core\n  patterns: [";
    let result = from_yaml_str(malformed_yaml);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("YAML syntax error at line"),
        "Expected YAML syntax error with line coordinate, got: {}",
        err_msg
    );
}

#[test]
fn test_validation_empty_layer_name() {
    let json = r#"{
  "layers": [
    { "name": "", "patterns": ["src/**"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Layer name cannot be empty"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_duplicate_layer_name() {
    let json = r#"{
  "layers": [
    { "name": "domain", "patterns": ["src/domain/**"] },
    { "name": "domain", "patterns": ["src/models/**"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Duplicate layer name 'domain'"),
        "Got: {}",
        err_msg
    );
    assert!(
        err_msg.contains("line"),
        "Expected line number in duplicate error: {}",
        err_msg
    );
}

#[test]
fn test_validation_layer_without_patterns() {
    let json = r#"{
  "layers": [
    { "name": "domain", "patterns": [] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Layer 'domain' has no glob patterns defined"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_invalid_glob_pattern() {
    let json = r#"{
  "layers": [
    { "name": "core", "patterns": ["[a-"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Invalid glob pattern '[a-' in layer 'core'"),
        "Got: {}",
        err_msg
    );
    assert!(
        err_msg.contains("line 3"),
        "Expected line number 3 in glob error: {}",
        err_msg
    );
}

#[test]
fn test_validation_invalid_ignore_glob() {
    let json = r#"{
  "ignore": ["[invalid-"]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Invalid ignore glob pattern"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_invalid_public_api_glob() {
    let json = r#"{
  "public_api": {
    "entry_points": ["[bad-glob-"]
  }
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Invalid public API entry point glob pattern"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_non_existent_source_layer() {
    let json = r#"{
  "layers": [
    { "name": "domain", "patterns": ["src/domain/**"] }
  ],
  "rules": [
    { "from": "non_existent_layer", "allow": ["domain"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Rule references non-existent source layer 'non_existent_layer'"),
        "Got: {}",
        err_msg
    );
    assert!(
        err_msg.contains("line 6"),
        "Expected line number 6 for non-existent source layer: {}",
        err_msg
    );
}

#[test]
fn test_validation_non_existent_allowed_layer() {
    let json = r#"{
  "layers": [
    { "name": "ui", "patterns": ["src/ui/**"] }
  ],
  "rules": [
    { "from": "ui", "allow": ["ghost_layer"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("references non-existent allowed layer 'ghost_layer'"),
        "Got: {}",
        err_msg
    );
    assert!(
        err_msg.contains("line 6"),
        "Expected line number 6 for non-existent allowed layer: {}",
        err_msg
    );
}

#[test]
fn test_validation_non_existent_denied_layer() {
    let json = r#"{
  "layers": [
    { "name": "ui", "patterns": ["src/ui/**"] }
  ],
  "rules": [
    { "from": "ui", "deny": ["phantom_layer"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("references non-existent denied layer 'phantom_layer'"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_non_existent_target_to_layer() {
    let json = r#"{
  "layers": [
    { "name": "ui", "patterns": ["src/ui/**"] }
  ],
  "rules": [
    { "from": "ui", "to": "missing_layer", "mode": "deny" }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("references non-existent target layer 'missing_layer'"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_simultaneously_allowed_and_denied() {
    let json = r#"{
  "layers": [
    { "name": "ui", "patterns": ["src/ui/**"] },
    { "name": "domain", "patterns": ["src/domain/**"] }
  ],
  "rules": [
    { "from": "ui", "allow": ["domain"], "deny": ["domain"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("cannot be simultaneously allowed and denied"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_non_existent_parent_layer() {
    let json = r#"{
  "layers": [
    { "name": "sub", "patterns": ["src/sub/**"], "parent": "orphan_parent" }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("references non-existent parent layer 'orphan_parent'"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_circular_layer_hierarchy() {
    let json = r#"{
  "layers": [
    { "name": "layer_a", "patterns": ["src/a/**"], "parent": "layer_b" },
    { "name": "layer_b", "patterns": ["src/b/**"], "parent": "layer_a" }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Circular layer hierarchy detected"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_circular_layer_dependencies_via_rules() {
    let json = r#"{
  "layers": [
    { "name": "layer_a", "patterns": ["src/a/**"] },
    { "name": "layer_b", "patterns": ["src/b/**"] }
  ],
  "rules": [
    { "from": "layer_a", "allow": ["layer_b"] },
    { "from": "layer_b", "allow": ["layer_a"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Circular layer dependency definition detected"),
        "Got: {}",
        err_msg
    );
    assert!(err_msg.contains("layer_a -> layer_b -> layer_a"));
}

#[test]
fn test_validation_circular_layer_dependencies_transitive() {
    let json = r#"{
  "layers": [
    { "name": "a", "patterns": ["src/a/**"] },
    { "name": "b", "patterns": ["src/b/**"] },
    { "name": "c", "patterns": ["src/c/**"] }
  ],
  "rules": [
    { "from": "a", "allow": ["b"] },
    { "from": "b", "allow": ["c"] },
    { "from": "c", "allow": ["a"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Circular layer dependency definition detected"),
        "Got: {}",
        err_msg
    );
}

#[test]
fn test_validation_self_dependency_is_allowed() {
    let json = r#"{
  "layers": [
    { "name": "domain", "patterns": ["src/domain/**"] }
  ],
  "rules": [
    { "from": "domain", "allow": ["domain"] }
  ]
}"#;
    let result = from_json_str(json);
    assert!(
        result.is_ok(),
        "Self-dependency within a single layer must be allowed, got: {:?}",
        result.err()
    );
}

#[test]
fn test_json_schema_generation() {
    let root_schema = generate_schema();
    assert_eq!(
        root_schema.meta_schema.as_deref(),
        Some("http://json-schema.org/draft-07/schema#")
    );

    let schema_json = generate_schema_json().expect("Schema JSON serialization must succeed");
    assert!(schema_json.contains("\"title\": \"ArchonConfig\""));
    assert!(schema_json.contains("\"layers\""));
    assert!(schema_json.contains("\"rules\""));
    assert!(schema_json.contains("\"cycles\""));
    assert!(schema_json.contains("\"public_api\""));
    assert!(schema_json.contains("\"baseline\""));
    assert!(schema_json.contains("\"require_ignore_reason\""));

    // Verify schema parses as valid JSON
    let parsed_value: serde_json::Value =
        serde_json::from_str(&schema_json).expect("Generated schema must be valid JSON");
    assert!(parsed_value.is_object());
}

#[test]
fn test_auto_detect_json_vs_yaml() {
    let json_str = r#"{"version": "1", "layers": [{"name": "core", "patterns": ["src/**"]}]}"#;
    let yaml_str = "version: '1'\nlayers:\n  - name: core\n    patterns: ['src/**']\n";

    let from_json = from_str_auto(json_str).expect("Auto should parse JSON");
    let from_yaml = from_str_auto(yaml_str).expect("Auto should parse YAML");

    assert_eq!(from_json.version, from_yaml.version);
    assert_eq!(from_json.layers.len(), from_yaml.layers.len());
}

#[test]
fn test_layer_and_rule_builders() {
    let layer = LayerDefinition::new("domain", vec!["src/domain/**".to_string()])
        .with_description("Domain logic")
        .with_facade("src/domain/index.ts")
        .with_allowed_dependencies(vec!["shared".to_string()])
        .with_parent("core");

    assert_eq!(layer.name, "domain");
    assert_eq!(layer.description.as_deref(), Some("Domain logic"));
    assert_eq!(layer.facade.as_deref(), Some("src/domain/index.ts"));
    assert_eq!(layer.allowed_dependencies, vec!["shared"]);
    assert_eq!(layer.parent.as_deref(), Some("core"));

    let allow_rule = RuleDefinition::allow("ui", vec!["domain".to_string()])
        .with_name("UI to domain")
        .with_severity(RuleSeverity::Warn)
        .with_message("Only use domain facades");

    assert_eq!(allow_rule.from, "ui");
    assert_eq!(allow_rule.allow, vec!["domain"]);
    assert_eq!(allow_rule.severity, RuleSeverity::Warn);
    assert_eq!(
        allow_rule.message.as_deref(),
        Some("Only use domain facades")
    );

    let deny_rule = RuleDefinition::deny("domain", vec!["ui".to_string()]);
    assert_eq!(deny_rule.from, "domain");
    assert_eq!(deny_rule.deny, vec!["ui"]);
    assert_eq!(deny_rule.severity, RuleSeverity::Error);
}

#[test]
fn test_config_discovery_and_precedence() {
    use std::time::{SystemTime, UNIX_EPOCH};

    let unique_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp_root = std::env::temp_dir().join(format!("archon_test_discovery_{}", unique_id));
    let parent_dir = temp_root.join("parent");
    let child_dir = parent_dir.join("child").join("subchild");

    fs::create_dir_all(&child_dir).expect("Failed to create test directories");

    // 1. Initially no config file exists
    assert!(find_config_file(&child_dir).is_none());

    // 2. Write archon.config.yaml in parent directory
    let yaml_path = parent_dir.join("archon.config.yaml");
    fs::write(
        &yaml_path,
        "layers:\n  - name: core\n    patterns: ['src/**']\n",
    )
    .expect("Failed to write yaml config");

    // Searching from subchild should find parent's yaml config
    let found = find_config_file(&child_dir);
    assert_eq!(found, Some(yaml_path.clone()));

    let (discovered_cfg, discovered_path) =
        ArchonConfig::discover(&child_dir).expect("Discovery should succeed");
    assert_eq!(discovered_path, yaml_path);
    assert_eq!(discovered_cfg.layers.len(), 1);

    // 3. Write archon.config.json in parent directory (higher precedence than yaml)
    let json_path = parent_dir.join("archon.config.json");
    fs::write(
        &json_path,
        r#"{"layers": [{"name": "core", "patterns": ["src/**"]}, {"name": "ui", "patterns": ["ui/**"]}]}"#,
    )
    .expect("Failed to write json config");

    // Searching from subchild should now prefer archon.config.json
    let found_json = find_config_file(&child_dir);
    assert_eq!(found_json, Some(json_path.clone()));

    let (discovered_json_cfg, discovered_json_path) =
        ArchonConfig::discover(&child_dir).expect("Discovery should succeed");
    assert_eq!(discovered_json_path, json_path);
    assert_eq!(discovered_json_cfg.layers.len(), 2);

    // 4. Test loading directly via from_file
    let direct_cfg = from_file(&json_path).expect("from_file must succeed");
    assert_eq!(direct_cfg.layers.len(), 2);

    // Clean up
    let _ = fs::remove_dir_all(&temp_root);
}

#[test]
fn test_config_filenames_constant() {
    assert_eq!(
        CONFIG_FILENAMES,
        &[
            "archon.config.json",
            "archon.config.yaml",
            "archon.config.yml"
        ]
    );
}

#[test]
fn test_rule_mode_display_and_severity_display() {
    assert_eq!(RuleSeverity::Error.to_string(), "error");
    assert_eq!(RuleSeverity::Warn.to_string(), "warn");
    assert_eq!(RuleSeverity::Info.to_string(), "info");
    assert_eq!(RuleSeverity::Off.to_string(), "off");

    assert_eq!(RuleMode::Allow.to_string(), "allow");
    assert_eq!(RuleMode::Deny.to_string(), "deny");
}

#[test]
fn test_committed_json_schema_is_in_sync() {
    let schema_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("schema/archon.schema.json");
    let generated = generate_schema_json().expect("Schema JSON generation must succeed");
    let committed = fs::read_to_string(&schema_path)
        .expect("crates/archon-core/schema/archon.schema.json must exist");
    assert_eq!(
        committed.replace("\r\n", "\n").trim(),
        generated.replace("\r\n", "\n").trim(),
        "Committed archon.schema.json is out of sync with generate_schema_json()"
    );
}
