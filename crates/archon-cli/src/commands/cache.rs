//! Handler for `archon cache` management subcommands.

use std::path::Path;

use anyhow::Result;
use archon_core::cache::DEFAULT_CACHE_DIR;

use crate::cli::{CacheCommands, EXIT_ERROR, EXIT_SUCCESS};

/// Dispatches cache subcommands.
pub fn run(cmd: &CacheCommands) -> Result<i32> {
    match cmd {
        CacheCommands::Clean { path } => run_clean(path),
    }
}

/// Cleans the persistent incremental cache directory.
fn run_clean(root: &Path) -> Result<i32> {
    let cache_dir = root.join(DEFAULT_CACHE_DIR);

    if cache_dir.exists() {
        if let Err(e) = std::fs::remove_dir_all(&cache_dir) {
            eprintln!(
                "Error: Failed to clean cache directory at '{}': {e}",
                cache_dir.display()
            );
            return Ok(EXIT_ERROR);
        }
        println!(
            "Successfully cleaned Archon cache at '{}'",
            cache_dir.display()
        );
    } else {
        println!("Cache directory '{}' is already clean", cache_dir.display());
    }

    Ok(EXIT_SUCCESS)
}
