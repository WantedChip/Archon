//! Handler for `archon impact` blast-radius reachability analysis.

use std::path::{Path, PathBuf};

use anyhow::Result;
use archon_core::config::ArchonConfig;
use archon_core::graph::ImpactConfig;

use crate::cli::{ImpactFormat, EXIT_ERROR, EXIT_SUCCESS};
use crate::scanner::scan_and_build_graph;

/// Computes blast-radius reachability impact of mutating `symbol` in `root`.
pub fn run(
    symbol: &str,
    root: &Path,
    depth: Option<usize>,
    format: ImpactFormat,
    config_path: Option<PathBuf>,
) -> Result<i32> {
    let config = if let Some(ref cp) = config_path {
        match ArchonConfig::from_file(cp) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config '{}': {e}", cp.display());
                return Ok(EXIT_ERROR);
            }
        }
    } else {
        match archon_core::config::find_config_file(root) {
            Some(cfg_path) => match ArchonConfig::from_file(&cfg_path) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("Error loading config '{}': {e}", cfg_path.display());
                    return Ok(EXIT_ERROR);
                }
            },
            None => ArchonConfig::default(),
        }
    };

    let scan_result = match scan_and_build_graph(root, &config, false) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Error scanning repository: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    let mut impact_config = ImpactConfig::new();
    if let Some(d) = depth {
        impact_config = impact_config.with_max_depth(d);
    }

    let report = match scan_result
        .graph
        .analyze_impact_with_config(symbol, impact_config)
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Error analyzing impact: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    match format {
        ImpactFormat::Json => {
            let json = serde_json::to_string_pretty(&report)
                .map_err(|e| anyhow::anyhow!("Failed to serialize impact report to JSON: {e}"))?;
            println!("{json}");
        }
        ImpactFormat::Text => {
            println!("{}", report.summary());
        }
    }

    Ok(EXIT_SUCCESS)
}
