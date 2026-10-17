//! Command-line interface definitions and arguments for the monorepo generator.

use std::path::PathBuf;
use std::str::FromStr;

use clap::Parser;

/// Supported target programming languages for synthetic packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SupportedLanguage {
    /// TypeScript / JavaScript (`.ts`, `.tsx`)
    TypeScript,
    /// Python (`.py`)
    Python,
    /// Go (`.go`)
    Go,
    /// Rust (`.rs`)
    Rust,
}

impl SupportedLanguage {
    /// String identifier of the language (e.g. "ts", "py", "go", "rs").
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TypeScript => "ts",
            Self::Python => "py",
            Self::Go => "go",
            Self::Rust => "rs",
        }
    }

    /// Full descriptive name of the language.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::TypeScript => "TypeScript",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::Rust => "Rust",
        }
    }
}

impl FromStr for SupportedLanguage {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "ts" | "typescript" | "js" | "javascript" => Ok(Self::TypeScript),
            "py" | "python" => Ok(Self::Python),
            "go" | "golang" => Ok(Self::Go),
            "rs" | "rust" => Ok(Self::Rust),
            other => Err(format!(
                "Unsupported language '{}'. Supported languages: ts, py, go, rs",
                other
            )),
        }
    }
}

/// CLI options for the Synthetic Polyglot Monorepo Generator.
#[derive(Parser, Debug, Clone)]
#[command(
    name = "generator",
    about = "Synthetic Polyglot Monorepo Generator for Archon benchmarks",
    version
)]
pub struct GeneratorArgs {
    /// Target total lines of code (LOC) across all generated packages.
    #[arg(long, default_value_t = 100_000)]
    pub loc: usize,

    /// Number of distinct architectural packages to generate.
    #[arg(long, default_value_t = 20)]
    pub packages: usize,

    /// Comma-separated list of target languages to distribute across packages (ts,py,go,rs).
    #[arg(long, default_value = "ts,py,go,rs")]
    pub languages: String,

    /// Output directory where the synthetic monorepo will be created.
    #[arg(long, default_value = "fixtures/monorepo_100k")]
    pub output_dir: PathBuf,

    /// Deterministic pseudo-random seed ensuring reproducible byte-for-byte generation.
    #[arg(long, default_value_t = 42)]
    pub seed: u64,

    /// Validate all generated source files with archon-parser after generation.
    #[arg(long, default_value_t = false)]
    pub validate: bool,
}

impl GeneratorArgs {
    /// Parses the comma-separated `--languages` string into a vector of [`SupportedLanguage`].
    pub fn parse_languages(&self) -> Result<Vec<SupportedLanguage>, String> {
        let mut result = Vec::new();
        for item in self.languages.split(',') {
            let trimmed = item.trim();
            if !trimmed.is_empty() {
                let lang = SupportedLanguage::from_str(trimmed)?;
                if !result.contains(&lang) {
                    result.push(lang);
                }
            }
        }
        if result.is_empty() {
            return Err("At least one valid language must be specified".to_string());
        }
        Ok(result)
    }
}
