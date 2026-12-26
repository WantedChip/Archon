//! Archon command-line interface binary entry point.

use clap::Parser;

pub mod cli;
pub mod commands;
pub mod formatters;
pub mod git;
pub mod scanner;

use cli::{Cli, Commands, EXIT_ERROR, EXIT_SUCCESS};

fn main() {
    let cli = Cli::parse();
    let code = match run(cli) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            EXIT_ERROR
        }
    };
    std::process::exit(code);
}

/// Dispatches parsed CLI arguments to the appropriate command handler.
pub fn run(cli: Cli) -> anyhow::Result<i32> {
    match cli.command {
        Some(Commands::Check {
            path,
            format,
            config,
            baseline,
            strict,
            github_annotations,
            staged,
            diff,
            no_cache,
        }) => commands::check::run(commands::check::CheckOptions {
            path,
            format,
            config,
            baseline,
            strict,
            github_annotations,
            staged,
            diff,
            no_cache,
        }),
        Some(Commands::Baseline { command }) => commands::baseline::run(&command),
        Some(Commands::Impact {
            symbol,
            path,
            depth,
            format,
            config,
        }) => commands::impact::run(&symbol, &path, depth, format, config),
        Some(Commands::Graph {
            path,
            format,
            output,
            layer,
            depth,
            focus,
            mode,
            config,
        }) => commands::graph::run(commands::graph::GraphCommandOptions {
            root: path,
            format,
            output,
            layer,
            depth,
            focus,
            mode,
            config,
        }),
        Some(Commands::Init { path, force }) => commands::init::run(&path, force),
        Some(Commands::Cache { command }) => commands::cache::run(&command),
        Some(Commands::Lsp) => commands::lsp::run(),
        None => {
            println!("Archon architectural linter. Run with --help for usage.");
            Ok(EXIT_SUCCESS)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_cli_parse_default() {
        let args = Cli::parse_from(["archon"]);
        assert!(args.command.is_none());
    }

    #[test]
    fn test_cli_parse_check_command() {
        let args = Cli::parse_from(["archon", "check", "src", "--strict"]);
        match args.command {
            Some(Commands::Check { path, strict, .. }) => {
                assert_eq!(path, PathBuf::from("src"));
                assert!(strict);
            }
            _ => panic!("Expected check command"),
        }
    }

    #[test]
    fn test_cli_parse_scan_alias() {
        let args = Cli::parse_from(["archon", "scan", "crates", "--no-cache"]);
        match args.command {
            Some(Commands::Check { path, no_cache, .. }) => {
                assert_eq!(path, PathBuf::from("crates"));
                assert!(no_cache);
            }
            _ => panic!("Expected scan alias to resolve to check"),
        }
    }

    #[test]
    fn test_cli_parse_baseline_subcommands() {
        let rec = Cli::parse_from(["archon", "baseline", "record", "--output", "custom.json"]);
        match rec.command {
            Some(Commands::Baseline {
                command: cli::BaselineCommands::Record { output, .. },
            }) => {
                assert_eq!(output, Some(PathBuf::from("custom.json")));
            }
            _ => panic!("Expected baseline record"),
        }

        let prune = Cli::parse_from(["archon", "baseline", "prune", "--path", "custom.json"]);
        match prune.command {
            Some(Commands::Baseline {
                command: cli::BaselineCommands::Prune { baseline_path, .. },
            }) => {
                assert_eq!(baseline_path, Some(PathBuf::from("custom.json")));
            }
            _ => panic!("Expected baseline prune"),
        }
    }

    #[test]
    fn test_cli_parse_impact_command() {
        let args = Cli::parse_from([
            "archon",
            "impact",
            "UserService",
            "src",
            "--depth",
            "3",
            "--format",
            "json",
        ]);
        match args.command {
            Some(Commands::Impact {
                symbol,
                path,
                depth,
                format,
                ..
            }) => {
                assert_eq!(symbol, "UserService");
                assert_eq!(path, PathBuf::from("src"));
                assert_eq!(depth, Some(3));
                assert_eq!(format, cli::ImpactFormat::Json);
            }
            _ => panic!("Expected impact command"),
        }
    }

    #[test]
    fn test_cli_parse_graph_command() {
        let args = Cli::parse_from([
            "archon", "graph", "src", "--format", "dot", "--mode", "layer",
        ]);
        match args.command {
            Some(Commands::Graph {
                path, format, mode, ..
            }) => {
                assert_eq!(path, PathBuf::from("src"));
                assert_eq!(format, cli::GraphFormat::Dot);
                assert_eq!(mode, cli::GraphMode::Layer);
            }
            _ => panic!("Expected graph command"),
        }
    }

    #[test]
    fn test_cli_parse_init_command() {
        let args = Cli::parse_from(["archon", "init", "my-app", "--force"]);
        match args.command {
            Some(Commands::Init { path, force }) => {
                assert_eq!(path, PathBuf::from("my-app"));
                assert!(force);
            }
            _ => panic!("Expected init command"),
        }
    }

    #[test]
    fn test_cli_parse_cache_clean() {
        let args = Cli::parse_from(["archon", "cache", "clean", "my-app"]);
        match args.command {
            Some(Commands::Cache {
                command: cli::CacheCommands::Clean { path },
            }) => {
                assert_eq!(path, PathBuf::from("my-app"));
            }
            _ => panic!("Expected cache clean"),
        }
    }
}
