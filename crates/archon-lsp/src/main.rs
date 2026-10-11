//! Archon Language Server Protocol (LSP) stdio daemon entry point.

fn main() -> anyhow::Result<()> {
    tracing::info!("Initializing Archon LSP stdio daemon...");
    eprintln!("Archon LSP daemon initialized (stdio mode).");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_lsp_target_bin_name() {
        assert_eq!(env!("CARGO_BIN_NAME"), "archon-lsp");
    }
}
