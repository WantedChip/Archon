//! Handler for `archon init` scaffolding default architectural configuration.

use std::path::Path;

use anyhow::Result;
use archon_core::config::{
    ArchonConfig, CyclesConfig, LayerDefinition, RuleDefinition, RuleSeverity,
};

use crate::cli::{EXIT_ERROR, EXIT_SUCCESS};

/// Scaffolds a default `archon.config.json` file in `target_dir`.
pub fn run(target_dir: &Path, force: bool) -> Result<i32> {
    let config_path = target_dir.join("archon.config.json");

    if config_path.exists() && !force {
        eprintln!(
            "Error: configuration file already exists at '{}'. Use --force to overwrite.",
            config_path.display()
        );
        return Ok(EXIT_ERROR);
    }

    let config = detect_and_scaffold_config(target_dir);
    let json_content = serde_json::to_string_pretty(&config)
        .map_err(|e| anyhow::anyhow!("Failed to serialize default configuration: {e}"))?;

    if let Some(parent) = config_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    std::fs::write(&config_path, json_content)?;
    println!(
        "Successfully initialized Archon configuration at '{}'",
        config_path.display()
    );

    Ok(EXIT_SUCCESS)
}

/// Detects project structure in `root` and builds a tailored `ArchonConfig`.
fn detect_and_scaffold_config(root: &Path) -> ArchonConfig {
    let has_cargo = root.join("Cargo.toml").exists();
    let has_package_json = root.join("package.json").exists();
    let has_go_mod = root.join("go.mod").exists();
    let has_python = root.join("pyproject.toml").exists()
        || root.join("setup.py").exists()
        || root.join("requirements.txt").exists();

    let (layers, rules) = if has_cargo {
        let is_multi_crate = root.join("crates").is_dir();
        if is_multi_crate {
            (
                vec![
                    LayerDefinition::new(
                        "core",
                        vec![
                            "crates/*-core/**".to_string(),
                            "src/core/**".to_string(),
                            "src/domain/**".to_string(),
                        ],
                    ),
                    LayerDefinition::new(
                        "parser",
                        vec![
                            "crates/*-parser/**".to_string(),
                            "src/parser/**".to_string(),
                        ],
                    ),
                    LayerDefinition::new(
                        "cli",
                        vec![
                            "crates/*-cli/**".to_string(),
                            "src/cli/**".to_string(),
                            "src/main.rs".to_string(),
                        ],
                    ),
                ],
                vec![
                    RuleDefinition::deny("core", vec!["cli".to_string(), "parser".to_string()])
                        .with_name("CoreCannotDependOnCliOrParser")
                        .with_severity(RuleSeverity::Error),
                    RuleDefinition::allow("cli", vec!["core".to_string(), "parser".to_string()])
                        .with_name("CliCanDependOnCoreAndParser"),
                ],
            )
        } else {
            (
                vec![
                    LayerDefinition::new(
                        "domain",
                        vec!["src/domain/**".to_string(), "src/models/**".to_string()],
                    ),
                    LayerDefinition::new(
                        "application",
                        vec![
                            "src/application/**".to_string(),
                            "src/services/**".to_string(),
                        ],
                    ),
                    LayerDefinition::new(
                        "infrastructure",
                        vec![
                            "src/infra/**".to_string(),
                            "src/infrastructure/**".to_string(),
                        ],
                    ),
                ],
                vec![RuleDefinition::deny(
                    "domain",
                    vec!["application".to_string(), "infrastructure".to_string()],
                )
                .with_name("DomainIsolation")
                .with_severity(RuleSeverity::Error)],
            )
        }
    } else if has_package_json {
        (
            vec![
                LayerDefinition::new(
                    "domain",
                    vec![
                        "src/domain/**".to_string(),
                        "src/models/**".to_string(),
                        "src/entities/**".to_string(),
                    ],
                ),
                LayerDefinition::new(
                    "application",
                    vec![
                        "src/application/**".to_string(),
                        "src/services/**".to_string(),
                        "src/usecases/**".to_string(),
                    ],
                ),
                LayerDefinition::new(
                    "infrastructure",
                    vec![
                        "src/infra/**".to_string(),
                        "src/infrastructure/**".to_string(),
                        "src/database/**".to_string(),
                    ],
                ),
                LayerDefinition::new(
                    "presentation",
                    vec![
                        "src/controllers/**".to_string(),
                        "src/routes/**".to_string(),
                        "src/api/**".to_string(),
                        "src/ui/**".to_string(),
                    ],
                ),
            ],
            vec![
                RuleDefinition::deny(
                    "domain",
                    vec![
                        "presentation".to_string(),
                        "infrastructure".to_string(),
                        "application".to_string(),
                    ],
                )
                .with_name("DomainIsolation")
                .with_severity(RuleSeverity::Error),
                RuleDefinition::deny("application", vec!["presentation".to_string()])
                    .with_name("AppCannotDependOnPresentation")
                    .with_severity(RuleSeverity::Error),
            ],
        )
    } else if has_go_mod {
        (
            vec![
                LayerDefinition::new(
                    "domain",
                    vec![
                        "pkg/domain/**".to_string(),
                        "internal/domain/**".to_string(),
                    ],
                ),
                LayerDefinition::new(
                    "service",
                    vec![
                        "pkg/service/**".to_string(),
                        "internal/service/**".to_string(),
                    ],
                ),
                LayerDefinition::new("cmd", vec!["cmd/**".to_string()]),
            ],
            vec![
                RuleDefinition::deny("domain", vec!["service".to_string(), "cmd".to_string()])
                    .with_name("DomainIsolation")
                    .with_severity(RuleSeverity::Error),
            ],
        )
    } else if has_python {
        (
            vec![
                LayerDefinition::new(
                    "domain",
                    vec![
                        "src/domain/**".to_string(),
                        "*/domain/**".to_string(),
                        "*/models.py".to_string(),
                    ],
                ),
                LayerDefinition::new(
                    "services",
                    vec!["src/services/**".to_string(), "*/services/**".to_string()],
                ),
                LayerDefinition::new(
                    "api",
                    vec![
                        "src/api/**".to_string(),
                        "*/api/**".to_string(),
                        "*/views.py".to_string(),
                    ],
                ),
            ],
            vec![
                RuleDefinition::deny("domain", vec!["services".to_string(), "api".to_string()])
                    .with_name("DomainIsolation")
                    .with_severity(RuleSeverity::Error),
            ],
        )
    } else {
        (
            vec![
                LayerDefinition::new(
                    "domain",
                    vec!["src/domain/**".to_string(), "src/models/**".to_string()],
                ),
                LayerDefinition::new(
                    "application",
                    vec![
                        "src/application/**".to_string(),
                        "src/services/**".to_string(),
                    ],
                ),
                LayerDefinition::new(
                    "infrastructure",
                    vec![
                        "src/infra/**".to_string(),
                        "src/infrastructure/**".to_string(),
                    ],
                ),
            ],
            vec![RuleDefinition::deny(
                "domain",
                vec!["application".to_string(), "infrastructure".to_string()],
            )
            .with_name("DomainIsolation")
            .with_severity(RuleSeverity::Error)],
        )
    };

    ArchonConfig {
        schema: Some(
            "https://raw.githubusercontent.com/WantedChip/archon/main/crates/archon-core/schema/archon.schema.json"
                .to_string(),
        ),
        layers,
        rules,
        cycles: CyclesConfig {
            enabled: true,
            max_depth: Some(10),
            ignore_type_only: false,
            severity: RuleSeverity::Error,
        },
        ..Default::default()
    }
}
