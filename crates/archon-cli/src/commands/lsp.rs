//! Handler for `archon lsp` stdio Language Server Protocol server.

use anyhow::Result;

use crate::cli::EXIT_SUCCESS;

/// Runs the Archon Language Server Protocol daemon over stdio.
pub fn run() -> Result<i32> {
    eprintln!("Archon Language Server Protocol (LSP) daemon starting over stdio...");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(archon_lsp::serve_stdio())?;
    Ok(EXIT_SUCCESS)
}
