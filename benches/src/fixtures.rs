//! Benchmark fixtures and source code generators for Archon benchmarks.

use anyhow::Result;
use generator::rng::DeterministicRng;
use generator::templates::{GoTemplate, PythonTemplate, RustTemplate, TypeScriptTemplate};
use generator::{GeneratorArgs, MonorepoGenerator};
use std::path::Path;

/// Generates a realistic multi-entity TypeScript source file (~500-1000 LOC).
pub fn sample_typescript_source(items_count: usize) -> String {
    let mut rng = DeterministicRng::new(42);
    TypeScriptTemplate::generate_domain_entities(items_count, &mut rng)
}

/// Generates a realistic multi-entity Python source file (~500-1000 LOC).
pub fn sample_python_source(items_count: usize) -> String {
    let mut rng = DeterministicRng::new(42);
    PythonTemplate::generate_domain_models(items_count, &mut rng)
}

/// Generates a realistic multi-entity Go source file (~500-1000 LOC).
pub fn sample_go_source(items_count: usize) -> String {
    let mut rng = DeterministicRng::new(42);
    GoTemplate::generate_domain_entities(items_count, &mut rng)
}

/// Generates a realistic multi-entity Rust source file (~500-1000 LOC).
pub fn sample_rust_source(items_count: usize) -> String {
    let mut rng = DeterministicRng::new(42);
    RustTemplate::generate_domain_entities(items_count, &mut rng)
}

/// Generates a synthetic polyglot monorepo with target LOC for macro-benchmarks.
pub fn generate_benchmark_monorepo(target_dir: &Path, loc: usize) -> Result<()> {
    let args = GeneratorArgs {
        loc,
        packages: 20,
        languages: "ts,py,go,rs".to_string(),
        output_dir: target_dir.to_path_buf(),
        seed: 42,
        validate: false,
    };
    let generator = MonorepoGenerator::new(args);
    generator.generate()?;
    Ok(())
}
