//! Archon command-line interface binary entry point.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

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

/// Available subcommands for the Archon CLI.
#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum Commands {
    /// Check architectural rules and boundary constraints.
    Check {
        /// Target path or directory to inspect.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match &cli.command {
        Some(Commands::Check { path }) => {
            println!("Archon: checking architecture at {}", path.display());
        }
        None => {
            println!("Archon architectural linter. Run with --help for usage.");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parse_default() {
        let args = Cli::parse_from(["archon"]);
        assert!(args.command.is_none());
    }

    #[test]
    fn test_cli_parse_check_command() {
        let args = Cli::parse_from(["archon", "check", "src"]);
        assert_eq!(
            args.command,
            Some(Commands::Check {
                path: PathBuf::from("src")
            })
        );
    }
}
