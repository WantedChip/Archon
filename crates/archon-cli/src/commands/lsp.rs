//! Handler for `archon lsp` stdio Language Server Protocol server.

use anyhow::Result;

use crate::cli::EXIT_SUCCESS;

/// Runs the Archon Language Server Protocol daemon over stdio.
pub fn run() -> Result<i32> {
    eprintln!("Archon Language Server Protocol (LSP) daemon starting over stdio...");
    // LSP server daemon lifecycle is implemented in archon-lsp (phase v0.5)
    Ok(EXIT_SUCCESS)
}
