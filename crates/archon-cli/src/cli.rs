//! Clap CLI command definitions and argument parser for Archon.

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

/// Exit code indicating clean execution with zero violations.
pub const EXIT_SUCCESS: i32 = 0;
/// Exit code indicating architectural boundary, public API, or circular dependency violations detected.
pub const EXIT_VIOLATIONS: i32 = 1;
/// Exit code indicating configuration error, invalid CLI flags, or file I/O error.
pub const EXIT_ERROR: i32 = 2;

/// Formats for reporting rule validation results in `check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum CheckFormat {
    /// Human-readable terminal text output (default).
    #[default]
    Text,
    /// Structured JSON output containing summary, active violations, and baseline diff.
    Json,
    /// Static Analysis Results Interchange Format (SARIF 2.1.0 JSON).
    Sarif,
    /// GitHub Pull Request markdown comment format.
    #[value(name = "github-pr", alias = "pr", alias = "github_pr")]
    GithubPr,
}

/// Formats for blast-radius reachability analysis in `impact`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum ImpactFormat {
    /// Human-readable terminal summary (default).
    #[default]
    Text,
    /// Structured JSON dataset of impacted nodes and blast-radius telemetry.
    Json,
}

/// Diagram serialization formats in `graph`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum GraphFormat {
    /// Mermaid.js flowchart markdown diagram (default).
    #[default]
    Mermaid,
    /// Graphviz DOT syntax.
    Dot,
    /// Node-link JSON dataset for D3.js or Cytoscape.
    Json,
}

/// Aggregation levels for exported dependency graphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum GraphMode {
    /// Symbol and entity level granularity (default).
    #[default]
    Entity,
    /// Entities collapsed into parent files.
    File,
    /// Files and entities collapsed into architectural layers.
    Layer,
}

/// Archon architectural linter and dependency graph engine.
#[derive(Debug, Parser)]
#[command(
    name = "archon",
    author,
    version,
    about = "Blazing-fast polyglot architectural linter and dependency graph engine",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

/// Available subcommands for Archon CLI.
#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum Commands {
    /// Run architectural rule validation, public API verification, and cycle checks.
    #[command(alias = "scan")]
    Check {
        /// Target path or directory to inspect.
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Output format (text, json, sarif).
        #[arg(short, long, value_enum, default_value_t = CheckFormat::Text)]
        format: CheckFormat,

        /// Explicit path to Archon configuration file (default: auto-discover).
        #[arg(short, long)]
        config: Option<PathBuf>,

        /// Path to baseline snapshot file (default: archon.todo.json).
        #[arg(short, long)]
        baseline: Option<PathBuf>,

        /// Treat warnings as errors, failing on any warning.
        #[arg(long)]
        strict: bool,

        /// Output GitHub workflow command annotations (::error, ::warning).
        #[arg(long = "github-annotations")]
        github_annotations: bool,

        /// Scan only git staged files.
        #[arg(long, conflicts_with = "diff")]
        staged: bool,

        /// Scan files changed since git ref.
        #[arg(long, conflicts_with = "staged")]
        diff: Option<String>,

        /// Bypass the content-hashed incremental cache.
        #[arg(long)]
        no_cache: bool,
    },

    /// Manage architectural violation baselines (record and prune).
    Baseline {
        #[command(subcommand)]
        command: BaselineCommands,
    },

    /// Compute blast-radius downstream reachability impact of mutating a symbol or file.
    Impact {
        /// Target symbol name, fully qualified symbol identifier, or file path.
        symbol: String,

        /// Target root directory to inspect.
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum directed traversal hop depth cutoff.
        #[arg(short, long)]
        depth: Option<usize>,

        /// Output format (text, json).
        #[arg(short, long, value_enum, default_value_t = ImpactFormat::Text)]
        format: ImpactFormat,

        /// Explicit path to Archon configuration file.
        #[arg(short, long)]
        config: Option<PathBuf>,
    },

    /// Generate an architecture diagram or export dependency graph.
    Graph {
        /// Root directory of the repository to inspect.
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Export diagram format (mermaid, dot, json).
        #[arg(short, long, value_enum, default_value_t = GraphFormat::Mermaid)]
        format: GraphFormat,

        /// Output file path (if omitted, writes to stdout).
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Filter nodes by architectural layer name.
        #[arg(short, long)]
        layer: Option<String>,

        /// Traversal neighborhood depth around focus node.
        #[arg(short, long)]
        depth: Option<usize>,

        /// Center focus node identifier or file path for neighborhood extraction.
        #[arg(long)]
        focus: Option<String>,

        /// Granularity aggregation mode (entity, file, layer).
        #[arg(short, long, value_enum, default_value_t = GraphMode::Entity)]
        mode: GraphMode,

        /// Explicit path to Archon configuration file.
        #[arg(short, long)]
        config: Option<PathBuf>,
    },

    /// Scaffold a default archon.config.json by auto-detecting project structure.
    Init {
        /// Target project directory to initialize.
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Force overwrite if archon.config.json already exists.
        #[arg(short, long)]
        force: bool,
    },

    /// Manage persistent incremental cache files.
    Cache {
        #[command(subcommand)]
        command: CacheCommands,
    },

    /// Spawn Language Server Protocol daemon over stdio.
    Lsp,
}

/// Baseline subcommands.
#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum BaselineCommands {
    /// Snapshot existing violations into archon.todo.json baseline.
    Record {
        /// Root directory to inspect.
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Path to output baseline snapshot file (default: config baseline.path or archon.todo.json).
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Explicit path to Archon configuration file.
        #[arg(short, long)]
        config: Option<PathBuf>,
    },

    /// Prune resolved or stale violations from baseline snapshot.
    Prune {
        /// Root directory to inspect.
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Path to baseline snapshot file to prune (default: config baseline.path or archon.todo.json).
        #[arg(long = "path", alias = "baseline-path")]
        baseline_path: Option<PathBuf>,

        /// Explicit path to Archon configuration file.
        #[arg(short, long)]
        config: Option<PathBuf>,
    },
}

/// Cache subcommands.
#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum CacheCommands {
    /// Clear .archon/cache binary cache files.
    Clean {
        /// Root directory containing .archon/cache.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}
