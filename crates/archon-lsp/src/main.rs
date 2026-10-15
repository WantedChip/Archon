//! Archon Language Server Protocol (LSP) stdio daemon entry point.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing::info!("Initializing Archon LSP stdio daemon...");
    archon_lsp::serve_stdio().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_lsp_target_bin_name() {
        assert_eq!(env!("CARGO_BIN_NAME"), "archon-lsp");
    }
}
