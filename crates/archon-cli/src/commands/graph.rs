//! Handler for `archon graph` architecture diagram and dependency graph export.

use std::path::PathBuf;

use anyhow::Result;
use archon_core::config::ArchonConfig;
use archon_core::graph::{AggregationMode, ExportFormat, ExportOptions};

use crate::cli::{GraphFormat, GraphMode, EXIT_ERROR, EXIT_SUCCESS};
use crate::scanner::scan_and_build_graph;

/// Configuration options for the `graph` command.
#[derive(Debug, Clone)]
pub struct GraphCommandOptions {
    /// Root directory of the repository to inspect.
    pub root: PathBuf,
    /// Export diagram format.
    pub format: GraphFormat,
    /// Output file path (if omitted, writes to stdout).
    pub output: Option<PathBuf>,
    /// Filter nodes by architectural layer name.
    pub layer: Option<String>,
    /// Traversal neighborhood depth around focus node.
    pub depth: Option<usize>,
    /// Center focus node identifier or file path.
    pub focus: Option<String>,
    /// Granularity aggregation mode.
    pub mode: GraphMode,
    /// Explicit path to Archon configuration file.
    pub config: Option<PathBuf>,
}

/// Generates and exports an architectural dependency diagram.
pub fn run(options: GraphCommandOptions) -> Result<i32> {
    let config = if let Some(ref cp) = options.config {
        match ArchonConfig::from_file(cp) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config '{}': {e}", cp.display());
                return Ok(EXIT_ERROR);
            }
        }
    } else {
        match archon_core::config::find_config_file(&options.root) {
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

    let scan_result = match scan_and_build_graph(&options.root, &config, false) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Error scanning repository: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    let export_format = match options.format {
        GraphFormat::Mermaid => ExportFormat::Mermaid,
        GraphFormat::Dot => ExportFormat::Dot,
        GraphFormat::Json => ExportFormat::Json,
    };

    let aggregation = match options.mode {
        GraphMode::Entity => AggregationMode::Entity,
        GraphMode::File => AggregationMode::File,
        GraphMode::Layer => AggregationMode::Layer,
    };

    let mut export_opts = ExportOptions::new(export_format);
    export_opts.aggregation = aggregation;
    export_opts.depth = options.depth;
    export_opts.focus_node = options.focus;
    if let Some(l) = options.layer {
        export_opts.layers = Some(vec![l]);
    }

    let exported = match scan_result.graph.export_with_options(&export_opts) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error exporting graph: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    if let Some(ref out_path) = options.output {
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        if let Err(e) = std::fs::write(out_path, &exported) {
            eprintln!("Error writing graph to '{}': {e}", out_path.display());
            return Ok(EXIT_ERROR);
        }
        println!("Exported architecture graph to '{}'", out_path.display());
    } else {
        println!("{exported}");
    }

    Ok(EXIT_SUCCESS)
}
