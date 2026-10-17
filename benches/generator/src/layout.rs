//! Package and layer layout coordinator for synthetic polyglot monorepo.

use crate::cli::SupportedLanguage;
use crate::rng::DeterministicRng;
use crate::templates::{GoTemplate, PythonTemplate, RustTemplate, TypeScriptTemplate};

/// Represents a single generated file with forward-slash relative path and content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    /// Normalized relative path (e.g. "packages/pkg_00_ts/src/domain/entities.ts").
    pub path: String,
    /// Exact file content with standard `\n` line endings.
    pub content: String,
}

impl GeneratedFile {
    /// Constructs a new `GeneratedFile`.
    pub fn new(path: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: content.into(),
        }
    }

    /// Computes the number of lines of code in this file.
    pub fn line_count(&self) -> usize {
        self.content.lines().count()
    }
}

/// Metadata for a package in the synthetic monorepo.
#[derive(Debug, Clone)]
pub struct PackageLayout {
    /// 0-based package index.
    pub index: usize,
    /// Package folder name (e.g. "pkg_00_ts").
    pub name: String,
    /// Target programming language.
    pub language: SupportedLanguage,
    /// Whether an intentional domain leak boundary violation is injected.
    pub has_domain_leak: bool,
    /// Whether an intentional circular dependency trap is injected.
    pub has_cycle_trap: bool,
}

/// Coordinates monorepo layout, file distribution, configs, and violation injection.
#[derive(Debug)]
pub struct LayoutCoordinator;

impl LayoutCoordinator {
    /// Plans the package layout across languages and violation distribution.
    pub fn plan_packages(
        package_count: usize,
        languages: &[SupportedLanguage],
    ) -> Vec<PackageLayout> {
        let mut packages = Vec::with_capacity(package_count);
        let num_langs = languages.len();

        for i in 0..package_count {
            let language = languages[i % num_langs];
            let name = format!("pkg_{:02}_{}", i, language.as_str());

            // Inject 5 intentional domain leaks: packages 0, 1, 2, 3, 4 (or modulo package_count)
            let has_domain_leak = i < 5 || (package_count < 5 && i == (i % 5));

            // Inject 2 intentional circular import traps: packages 0, 1 (or modulo package_count)
            let has_cycle_trap = i < 2;

            packages.push(PackageLayout {
                index: i,
                name,
                language,
                has_domain_leak,
                has_cycle_trap,
            });
        }

        packages
    }

    /// Generates the root `archon.config.json` configuring Clean Architecture layers and rules.
    pub fn generate_root_archon_config() -> String {
        r#"{
  "$schema": "https://raw.githubusercontent.com/WantedChip/Archon/main/crates/archon-core/schema/archon.schema.json",
  "version": "1",
  "root": ".",
  "ignore": [
    "**/node_modules/**",
    "**/target/**",
    "**/dist/**",
    "**/.git/**"
  ],
  "layers": [
    {
      "name": "domain",
      "patterns": [
        "**/domain/**",
        "**/domain"
      ],
      "description": "Core enterprise business logic, entities, and repository interfaces"
    },
    {
      "name": "application",
      "patterns": [
        "**/application/**",
        "**/application"
      ],
      "description": "Application use cases, commands, queries, and DTO orchestration"
    },
    {
      "name": "infrastructure",
      "patterns": [
        "**/infrastructure/**",
        "**/infrastructure"
      ],
      "description": "Database repositories, HTTP clients, and external service adapters"
    },
    {
      "name": "presentation",
      "patterns": [
        "**/ui/**",
        "**/ui",
        "**/api/**",
        "**/api"
      ],
      "description": "User interface components and HTTP route handlers"
    }
  ],
  "rules": [
    {
      "name": "domain-isolation",
      "from": "domain",
      "deny": [
        "application",
        "infrastructure",
        "presentation"
      ],
      "severity": "error",
      "message": "Domain layer must remain pure and not depend on outer layers"
    },
    {
      "name": "application-boundary",
      "from": "application",
      "deny": [
        "infrastructure",
        "presentation"
      ],
      "severity": "error",
      "message": "Application layer must not depend on concrete infrastructure or presentation"
    },
    {
      "name": "infrastructure-boundary",
      "from": "infrastructure",
      "deny": [
        "presentation"
      ],
      "severity": "error",
      "message": "Infrastructure layer must not depend on presentation"
    },
    {
      "name": "presentation-boundary",
      "from": "presentation",
      "deny": [
        "infrastructure"
      ],
      "severity": "error",
      "message": "Presentation layer must not directly depend on infrastructure"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error"
  }
}
"#
        .to_string()
    }

    /// Generates root virtual `Cargo.toml` enabling `RustResolver` multi-crate discovery.
    pub fn generate_root_cargo_toml() -> String {
        r#"[workspace]
resolver = "2"
members = [
    "packages/*",
]
"#
        .to_string()
    }

    /// Generates all files for a specific package layout.
    pub fn generate_package_files(
        layout: &PackageLayout,
        items_count: usize,
        rng: &mut DeterministicRng,
    ) -> Vec<GeneratedFile> {
        let mut files = Vec::new();
        let prefix = format!("packages/{}", layout.name);

        match layout.language {
            SupportedLanguage::TypeScript => {
                // Configs
                files.push(GeneratedFile::new(
                    format!("{prefix}/package.json"),
                    TypeScriptTemplate::generate_package_json(&layout.name),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/tsconfig.json"),
                    TypeScriptTemplate::generate_tsconfig_json(),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/index.ts"),
                    TypeScriptTemplate::generate_root_index(),
                ));

                // Domain layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/entities.ts"),
                    TypeScriptTemplate::generate_domain_entities(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/value_objects.ts"),
                    TypeScriptTemplate::generate_domain_value_objects(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/repository.ts"),
                    TypeScriptTemplate::generate_domain_repository(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/events.ts"),
                    TypeScriptTemplate::generate_domain_events(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/index.ts"),
                    TypeScriptTemplate::generate_domain_index(),
                ));

                // Application layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/application/dto.ts"),
                    TypeScriptTemplate::generate_app_dtos(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/application/use_cases.ts"),
                    TypeScriptTemplate::generate_app_use_cases(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/application/index.ts"),
                    TypeScriptTemplate::generate_app_index(),
                ));

                // Infrastructure layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/infrastructure/database.ts"),
                    TypeScriptTemplate::generate_infra_database(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/infrastructure/client.ts"),
                    TypeScriptTemplate::generate_infra_client(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/infrastructure/index.ts"),
                    TypeScriptTemplate::generate_infra_index(),
                ));

                // UI layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/ui/routes.ts"),
                    TypeScriptTemplate::generate_ui_routes(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/ui/components.tsx"),
                    TypeScriptTemplate::generate_ui_components(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/ui/index.ts"),
                    TypeScriptTemplate::generate_ui_index(),
                ));

                // Violations
                if layout.has_domain_leak {
                    files.push(GeneratedFile::new(
                        format!("{prefix}/src/domain/leak.ts"),
                        TypeScriptTemplate::generate_intentional_domain_leak(),
                    ));
                }

                if layout.has_cycle_trap {
                    files.push(GeneratedFile::new(
                        format!("{prefix}/src/application/cycle_a.ts"),
                        TypeScriptTemplate::generate_cycle_a(),
                    ));
                    files.push(GeneratedFile::new(
                        format!("{prefix}/src/application/cycle_b.ts"),
                        TypeScriptTemplate::generate_cycle_b(),
                    ));
                }
            }
            SupportedLanguage::Python => {
                // Config
                files.push(GeneratedFile::new(
                    format!("{prefix}/pyproject.toml"),
                    PythonTemplate::generate_pyproject_toml(&layout.name),
                ));

                // Domain layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/models.py"),
                    PythonTemplate::generate_domain_models(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/value_objects.py"),
                    PythonTemplate::generate_domain_value_objects(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/repository.py"),
                    PythonTemplate::generate_domain_repository(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/events.py"),
                    PythonTemplate::generate_domain_events(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/__init__.py"),
                    PythonTemplate::generate_domain_init(),
                ));

                // Application layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/application/dto.py"),
                    PythonTemplate::generate_app_dtos(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/application/services.py"),
                    PythonTemplate::generate_app_services(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/application/__init__.py"),
                    PythonTemplate::generate_app_init(),
                ));

                // Infrastructure layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/infrastructure/database.py"),
                    PythonTemplate::generate_infra_database(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/infrastructure/http_client.py"),
                    PythonTemplate::generate_infra_http_client(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/infrastructure/__init__.py"),
                    PythonTemplate::generate_infra_init(),
                ));

                // API layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/api/handlers.py"),
                    PythonTemplate::generate_api_handlers(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/api/serializers.py"),
                    PythonTemplate::generate_api_serializers(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/api/__init__.py"),
                    PythonTemplate::generate_api_init(),
                ));

                // Violations
                if layout.has_domain_leak {
                    files.push(GeneratedFile::new(
                        format!("{prefix}/domain/leak.py"),
                        PythonTemplate::generate_intentional_domain_leak(),
                    ));
                }

                if layout.has_cycle_trap {
                    files.push(GeneratedFile::new(
                        format!("{prefix}/application/cycle_a.py"),
                        PythonTemplate::generate_cycle_a(),
                    ));
                    files.push(GeneratedFile::new(
                        format!("{prefix}/application/cycle_b.py"),
                        PythonTemplate::generate_cycle_b(),
                    ));
                }
            }
            SupportedLanguage::Go => {
                // Config
                files.push(GeneratedFile::new(
                    format!("{prefix}/go.mod"),
                    GoTemplate::generate_go_mod(&layout.name),
                ));

                // Domain layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/entity.go"),
                    GoTemplate::generate_domain_entities(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/value_objects.go"),
                    GoTemplate::generate_domain_value_objects(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/repository.go"),
                    GoTemplate::generate_domain_repository(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/domain/events.go"),
                    GoTemplate::generate_domain_events(items_count, rng),
                ));

                // Application layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/application/dto.go"),
                    GoTemplate::generate_app_dtos(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/application/service.go"),
                    GoTemplate::generate_app_services(items_count, &layout.name, rng),
                ));

                // Infrastructure layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/infrastructure/repository.go"),
                    GoTemplate::generate_infra_database(items_count, &layout.name, rng),
                ));

                // API layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/api/routes.go"),
                    GoTemplate::generate_api_routes(items_count, &layout.name, rng),
                ));

                // Violations
                if layout.has_domain_leak {
                    files.push(GeneratedFile::new(
                        format!("{prefix}/domain/leak.go"),
                        GoTemplate::generate_intentional_domain_leak(&layout.name),
                    ));
                }
            }
            SupportedLanguage::Rust => {
                // Config
                files.push(GeneratedFile::new(
                    format!("{prefix}/Cargo.toml"),
                    RustTemplate::generate_cargo_toml(&layout.name),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/lib.rs"),
                    RustTemplate::generate_lib_rs(),
                ));

                // Domain layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/mod.rs"),
                    RustTemplate::generate_domain_mod(layout.has_domain_leak),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/entity.rs"),
                    RustTemplate::generate_domain_entities(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/value_objects.rs"),
                    RustTemplate::generate_domain_value_objects(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/repository.rs"),
                    RustTemplate::generate_domain_repository(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/domain/events.rs"),
                    RustTemplate::generate_domain_events(items_count, rng),
                ));

                // Application layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/application/mod.rs"),
                    RustTemplate::generate_app_mod(),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/application/dto.rs"),
                    RustTemplate::generate_app_dtos(items_count, rng),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/application/use_cases.rs"),
                    RustTemplate::generate_app_use_cases(items_count, rng),
                ));

                // Infrastructure layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/infrastructure/mod.rs"),
                    RustTemplate::generate_infra_mod(),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/infrastructure/database.rs"),
                    RustTemplate::generate_infra_database(items_count, rng),
                ));

                // API layer
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/api/mod.rs"),
                    RustTemplate::generate_api_mod(),
                ));
                files.push(GeneratedFile::new(
                    format!("{prefix}/src/api/routes.rs"),
                    RustTemplate::generate_api_routes(items_count, rng),
                ));

                // Violations
                if layout.has_domain_leak {
                    files.push(GeneratedFile::new(
                        format!("{prefix}/src/domain/leak.rs"),
                        RustTemplate::generate_intentional_domain_leak(),
                    ));
                }
            }
        }

        files
    }
}
