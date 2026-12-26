//! Handler for `archon baseline` violation snapshot recording and pruning.

use std::path::PathBuf;

use anyhow::Result;
use archon_core::baseline::{create_baseline, load_baseline};
use archon_core::config::ArchonConfig;

use crate::cli::{BaselineCommands, EXIT_ERROR, EXIT_SUCCESS};
use crate::scanner::scan_and_build_graph;

/// Dispatches baseline subcommands.
pub fn run(cmd: &BaselineCommands) -> Result<i32> {
    match cmd {
        BaselineCommands::Record {
            path,
            output,
            config,
        } => run_record(path, output.as_ref(), config.as_ref()),
        BaselineCommands::Prune {
            path,
            baseline_path,
            config,
        } => run_prune(path, baseline_path.as_ref(), config.as_ref()),
    }
}

/// Snapshots existing violations into a baseline file.
fn run_record(
    root: &PathBuf,
    output: Option<&PathBuf>,
    config_path: Option<&PathBuf>,
) -> Result<i32> {
    let config = if let Some(cp) = config_path {
        match ArchonConfig::from_file(cp) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config '{}': {e}", cp.display());
                return Ok(EXIT_ERROR);
            }
        }
    } else {
        match ArchonConfig::discover(root) {
            Ok((c, _)) => c,
            Err(e) => {
                eprintln!(
                    "Error discovering Archon config in '{}': {e}",
                    root.display()
                );
                return Ok(EXIT_ERROR);
            }
        }
    };

    let scan_result = match scan_and_build_graph(root, &config, false) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Error scanning repository: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    let mut violations = scan_result.engine.evaluate(&scan_result.graph);
    if config.cycles.enabled {
        violations.extend(
            scan_result
                .engine
                .check_cycle_violations(&scan_result.graph),
        );
    }

    let raw_output = output
        .cloned()
        .unwrap_or_else(|| PathBuf::from(&config.baseline.path));
    let target_file = if raw_output.is_relative() {
        root.join(raw_output)
    } else {
        raw_output
    };

    let baseline = create_baseline(&violations);
    if let Err(e) = baseline.save_to_file(&target_file) {
        eprintln!("Error saving baseline to '{}': {e}", target_file.display());
        return Ok(EXIT_ERROR);
    }

    println!(
        "Recorded {} violation(s) into baseline snapshot at '{}'",
        violations.len(),
        target_file.display()
    );

    Ok(EXIT_SUCCESS)
}

/// Prunes resolved or stale violations from an existing baseline snapshot.
fn run_prune(
    root: &PathBuf,
    baseline_path: Option<&PathBuf>,
    config_path: Option<&PathBuf>,
) -> Result<i32> {
    let config = if let Some(cp) = config_path {
        match ArchonConfig::from_file(cp) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config '{}': {e}", cp.display());
                return Ok(EXIT_ERROR);
            }
        }
    } else {
        match ArchonConfig::discover(root) {
            Ok((c, _)) => c,
            Err(e) => {
                eprintln!(
                    "Error discovering Archon config in '{}': {e}",
                    root.display()
                );
                return Ok(EXIT_ERROR);
            }
        }
    };

    let raw_baseline = baseline_path
        .cloned()
        .unwrap_or_else(|| PathBuf::from(&config.baseline.path));
    let target_file = if raw_baseline.is_relative() {
        root.join(raw_baseline)
    } else {
        raw_baseline
    };

    if !target_file.exists() {
        eprintln!(
            "Error: Baseline snapshot file '{}' does not exist",
            target_file.display()
        );
        return Ok(EXIT_ERROR);
    }

    let mut baseline = match load_baseline(&target_file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!(
                "Error loading baseline file '{}': {e}",
                target_file.display()
            );
            return Ok(EXIT_ERROR);
        }
    };

    let scan_result = match scan_and_build_graph(root, &config, false) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Error scanning repository: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    let mut violations = scan_result.engine.evaluate(&scan_result.graph);
    if config.cycles.enabled {
        violations.extend(
            scan_result
                .engine
                .check_cycle_violations(&scan_result.graph),
        );
    }

    let pruned = baseline.prune(&violations);

    if let Err(e) = baseline.save_to_file(&target_file) {
        eprintln!(
            "Error saving pruned baseline to '{}': {e}",
            target_file.display()
        );
        return Ok(EXIT_ERROR);
    }

    println!(
        "Pruned {} stale violation(s) from baseline snapshot at '{}' ({} remaining)",
        pruned.len(),
        target_file.display(),
        baseline.len()
    );

    Ok(EXIT_SUCCESS)
}
