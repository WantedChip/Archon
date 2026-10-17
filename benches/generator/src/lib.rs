//! Synthetic Polyglot Monorepo Generator for Archon benchmarks.
//!
//! Generates reproducible, realistic multi-package codebases spanning
//! TypeScript, Python, Go, and Rust adhering to Clean Architecture principles,
//! with injected boundary violations and circular dependency traps.

pub mod cli;
pub mod generator;
pub mod layout;
pub mod rng;
pub mod templates;

pub use cli::{GeneratorArgs, SupportedLanguage};
pub use generator::{GenerationReport, MonorepoGenerator, PackageSummary};
pub use layout::{GeneratedFile, LayoutCoordinator, PackageLayout};
pub use rng::DeterministicRng;

use anyhow::Result;

/// Primary helper to run monorepo generation from parsed CLI arguments.
pub fn run(args: GeneratorArgs) -> Result<GenerationReport> {
    let generator = MonorepoGenerator::new(args);
    generator.generate()
}
