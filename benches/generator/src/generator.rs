//! Core monorepo generation engine and telemetry reporting.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};

use crate::cli::{GeneratorArgs, SupportedLanguage};
use crate::layout::{GeneratedFile, LayoutCoordinator};
use crate::rng::DeterministicRng;

/// Telemetry summary for an individual generated package.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PackageSummary {
    /// Package name.
    pub name: String,
    /// Language string.
    pub language: String,
    /// Number of files in the package.
    pub file_count: usize,
    /// Total lines of code in the package.
    pub loc: usize,
    /// Whether an intentional domain leak was injected.
    pub has_domain_leak: bool,
    /// Whether an intentional circular trap was injected.
    pub has_cycle_trap: bool,
}

/// Comprehensive telemetry report of the synthetic monorepo generation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct GenerationReport {
    /// Target lines of code requested.
    pub target_loc: usize,
    /// Actual total lines of code generated.
    pub total_loc: usize,
    /// Total number of packages generated.
    pub packages_count: usize,
    /// Total number of files generated.
    pub files_count: usize,
    /// Elapsed generation time in milliseconds.
    pub duration_ms: u128,
    /// Relative paths to injected domain leak files.
    pub domain_leaks: Vec<String>,
    /// Relative paths to injected circular dependency loop files.
    pub cycle_traps: Vec<String>,
    /// Breakdown of lines of code by programming language.
    pub language_loc: HashMap<String, usize>,
    /// Per-package summary records.
    pub packages: Vec<PackageSummary>,
    /// Output directory on disk.
    pub output_dir: PathBuf,
}

/// Synthetic Polyglot Monorepo Generator.
#[derive(Debug)]
pub struct MonorepoGenerator {
    args: GeneratorArgs,
}

impl MonorepoGenerator {
    /// Creates a new generator instance from CLI arguments.
    pub fn new(args: GeneratorArgs) -> Self {
        Self { args }
    }

    /// Generates in-memory files and layout according to configured arguments.
    pub fn generate_files(&self) -> Result<(Vec<GeneratedFile>, GenerationReport)> {
        let start_time = Instant::now();
        let languages = self
            .args
            .parse_languages()
            .map_err(|e| anyhow::anyhow!(e))?;

        let package_layouts = LayoutCoordinator::plan_packages(self.args.packages, &languages);

        // Estimate initial items_count per file to reach target_loc
        // Each package has ~15 files. Base lines per package ~ 200 lines.
        // Each item adds ~ 280 lines across package files.
        let loc_per_pkg = self.args.loc / usize::max(1, self.args.packages);
        let mut items_count = (loc_per_pkg.saturating_sub(150) as f64 / 280.0).ceil() as usize;
        items_count = usize::max(1, items_count);

        let mut files = Vec::new();
        let mut total_loc = 0;

        // Loop to guarantee that total_loc meets or exceeds target_loc
        let mut attempts = 0;
        while attempts < 10 {
            attempts += 1;
            files.clear();
            let mut rng = DeterministicRng::new(self.args.seed);

            // Add root configuration files
            files.push(GeneratedFile::new(
                "archon.config.json",
                LayoutCoordinator::generate_root_archon_config(),
            ));
            files.push(GeneratedFile::new(
                "Cargo.toml",
                LayoutCoordinator::generate_root_cargo_toml(),
            ));

            // Generate package files
            for layout in &package_layouts {
                let pkg_files =
                    LayoutCoordinator::generate_package_files(layout, items_count, &mut rng);
                files.extend(pkg_files);
            }

            total_loc = files.iter().map(|f| f.line_count()).sum();
            if total_loc >= self.args.loc {
                break;
            }
            items_count += 1;
        }

        // Compile telemetry metrics
        let mut domain_leaks = Vec::new();
        let mut cycle_traps = Vec::new();
        let mut language_loc: HashMap<String, usize> = HashMap::new();
        let mut package_summaries = Vec::with_capacity(package_layouts.len());

        for layout in &package_layouts {
            let pkg_prefix = format!("packages/{}/", layout.name);
            let pkg_files: Vec<&GeneratedFile> = files
                .iter()
                .filter(|f| f.path.starts_with(&pkg_prefix))
                .collect();
            let pkg_loc: usize = pkg_files.iter().map(|f| f.line_count()).sum();

            *language_loc
                .entry(layout.language.display_name().to_string())
                .or_insert(0) += pkg_loc;

            if layout.has_domain_leak {
                let leak_path = match layout.language {
                    SupportedLanguage::TypeScript => {
                        format!("packages/{}/src/domain/leak.ts", layout.name)
                    }
                    SupportedLanguage::Python => {
                        format!("packages/{}/domain/leak.py", layout.name)
                    }
                    SupportedLanguage::Go => {
                        format!("packages/{}/domain/leak.go", layout.name)
                    }
                    SupportedLanguage::Rust => {
                        format!("packages/{}/src/domain/leak.rs", layout.name)
                    }
                };
                domain_leaks.push(leak_path);
            }

            if layout.has_cycle_trap {
                let (cycle_a, cycle_b) = match layout.language {
                    SupportedLanguage::TypeScript => (
                        format!("packages/{}/src/application/cycle_a.ts", layout.name),
                        format!("packages/{}/src/application/cycle_b.ts", layout.name),
                    ),
                    SupportedLanguage::Python => (
                        format!("packages/{}/application/cycle_a.py", layout.name),
                        format!("packages/{}/application/cycle_b.py", layout.name),
                    ),
                    _ => (
                        format!("packages/{}/application/cycle_a.ts", layout.name),
                        format!("packages/{}/application/cycle_b.ts", layout.name),
                    ),
                };
                cycle_traps.push(cycle_a);
                cycle_traps.push(cycle_b);
            }

            package_summaries.push(PackageSummary {
                name: layout.name.clone(),
                language: layout.language.display_name().to_string(),
                file_count: pkg_files.len(),
                loc: pkg_loc,
                has_domain_leak: layout.has_domain_leak,
                has_cycle_trap: layout.has_cycle_trap,
            });
        }

        let duration_ms = start_time.elapsed().as_millis();

        let report = GenerationReport {
            target_loc: self.args.loc,
            total_loc,
            packages_count: package_layouts.len(),
            files_count: files.len(),
            duration_ms,
            domain_leaks,
            cycle_traps,
            language_loc,
            packages: package_summaries,
            output_dir: self.args.output_dir.clone(),
        };

        Ok((files, report))
    }

    /// Generates the synthetic codebase and writes all files to disk.
    pub fn generate(&self) -> Result<GenerationReport> {
        let (files, mut report) = self.generate_files()?;
        let write_start = Instant::now();

        fs::create_dir_all(&self.args.output_dir).with_context(|| {
            format!(
                "Failed to create output directory '{}'",
                self.args.output_dir.display()
            )
        })?;

        for file in &files {
            let target_path = self.args.output_dir.join(&file.path);
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("Failed to create directory '{}'", parent.display())
                })?;
            }
            fs::write(&target_path, file.content.as_bytes())
                .with_context(|| format!("Failed to write file '{}'", target_path.display()))?;
        }

        report.duration_ms += write_start.elapsed().as_millis();

        if self.args.validate {
            Self::validate_generated_files(&self.args.output_dir, &files)?;
        }

        Ok(report)
    }

    /// Validates all generated source code files using `archon-parser`.
    pub fn validate_generated_files(root: &Path, files: &[GeneratedFile]) -> Result<()> {
        let ts_parser = TypeScriptParser::new();
        let py_parser = PythonParser::new();
        let go_parser = GoParser::new();
        let rs_parser = RustParser::new();

        for file in files {
            let path_str = &file.path;
            let full_path = root.join(path_str);

            if path_str.ends_with(".ts") || path_str.ends_with(".tsx") {
                let res = ts_parser
                    .parse(&full_path.to_string_lossy(), &file.content)
                    .with_context(|| format!("TypeScript parse failure in '{}'", file.path))?;
                if res.has_errors() {
                    anyhow::bail!("Syntax error detected in TypeScript file '{}'", file.path);
                }
            } else if path_str.ends_with(".py") {
                let res = py_parser
                    .parse(&full_path.to_string_lossy(), &file.content)
                    .with_context(|| format!("Python parse failure in '{}'", file.path))?;
                if res.has_errors() {
                    let errs: Vec<_> = res.diagnostics.iter().map(|d| &d.message).collect();
                    anyhow::bail!(
                        "Syntax error detected in Python file '{}': {:?}",
                        file.path,
                        errs
                    );
                }
            } else if path_str.ends_with(".go") {
                let res = go_parser
                    .parse(&full_path.to_string_lossy(), &file.content)
                    .with_context(|| format!("Go parse failure in '{}'", file.path))?;
                if res.has_errors() {
                    anyhow::bail!("Syntax error detected in Go file '{}'", file.path);
                }
            } else if path_str.ends_with(".rs") {
                let res = rs_parser
                    .parse(&full_path.to_string_lossy(), &file.content)
                    .with_context(|| format!("Rust parse failure in '{}'", file.path))?;
                if res.has_errors() {
                    anyhow::bail!("Syntax error detected in Rust file '{}'", file.path);
                }
            }
        }

        Ok(())
    }
}
