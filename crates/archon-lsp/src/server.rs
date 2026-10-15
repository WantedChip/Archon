//! Language Server Protocol implementation for Archon.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result as AnyhowResult;
use tokio::sync::{Mutex, RwLock};
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{async_trait, Client, LanguageServer, LspService, Server};

use crate::state::ServerState;

/// Language Server Protocol implementation for Archon architecture engine.
#[derive(Debug)]
pub struct ArchonLanguageServer {
    /// LSP client handle for diagnostics, logs, and telemetry.
    client: Client,
    /// Shared mutable server state.
    state: Arc<RwLock<ServerState>>,
    /// Debounce duration before triggering background AST re-parsing.
    debounce_duration: Duration,
    /// Active debouncing tasks per document URI.
    pending_parses: Arc<Mutex<HashMap<Url, tokio::task::JoinHandle<()>>>>,
}

impl ArchonLanguageServer {
    /// Creates a new `ArchonLanguageServer` with default 15ms debounce duration.
    pub fn new(client: Client, state: Arc<RwLock<ServerState>>) -> Self {
        Self::with_debounce(client, state, Duration::from_millis(15))
    }

    /// Creates a new `ArchonLanguageServer` with configurable debounce duration.
    pub fn with_debounce(
        client: Client,
        state: Arc<RwLock<ServerState>>,
        debounce_duration: Duration,
    ) -> Self {
        Self {
            client,
            state,
            debounce_duration,
            pending_parses: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Returns a clone of the shared server state handle.
    pub fn state(&self) -> Arc<RwLock<ServerState>> {
        Arc::clone(&self.state)
    }

    /// Returns a reference to the LSP client handle.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Triggers debounced re-parsing for the specified document URI.
    pub async fn trigger_debounced_parse(&self, uri: Url, _version: i32) {
        let mut pending = self.pending_parses.lock().await;

        // Abort previous pending parse for this document if still queued
        if let Some(existing) = pending.remove(&uri) {
            existing.abort();
        }

        let state = Arc::clone(&self.state);
        let uri_clone = uri.clone();
        let pending_map = Arc::clone(&self.pending_parses);
        let delay = self.debounce_duration;

        let handle = tokio::spawn(async move {
            tokio::time::sleep(delay).await;

            // Re-parse dirty document content in background
            let mut state_guard = state.write().await;
            if let Err(e) = state_guard.parse_document(&uri_clone) {
                tracing::warn!("Background re-parsing failed for '{}': {}", uri_clone, e);
            }

            // Remove completed task from pending map
            let mut map = pending_map.lock().await;
            map.remove(&uri_clone);
        });

        pending.insert(uri, handle);
    }

    /// Immediately re-parses the document without debouncing.
    pub async fn parse_immediate(&self, uri: &Url) -> AnyhowResult<()> {
        let mut pending = self.pending_parses.lock().await;
        if let Some(existing) = pending.remove(uri) {
            existing.abort();
        }
        drop(pending);

        let mut state = self.state.write().await;
        state.parse_document(uri)
    }
}

#[async_trait]
impl LanguageServer for ArchonLanguageServer {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let mut state = self.state.write().await;

        #[allow(deprecated)]
        if let Some(root_uri) = params.root_uri {
            if let Ok(root_path) = root_uri.to_file_path() {
                state.set_workspace_root(root_path);
            }
        } else if let Some(root_path_str) = params.root_path {
            state.set_workspace_root(std::path::PathBuf::from(root_path_str));
        }

        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                ..ServerCapabilities::default()
            },
            server_info: Some(ServerInfo {
                name: "archon-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _params: InitializedParams) {
        tracing::info!("Archon Language Server initialized. Spawning background workspace scan...");
        self.client
            .log_message(MessageType::INFO, "Archon LSP initialized.")
            .await;

        // Spawn background initial workspace scanning
        let state = Arc::clone(&self.state);
        let client = self.client.clone();
        tokio::spawn(async move {
            let mut state_guard = state.write().await;
            if let Err(e) = state_guard.scan_workspace() {
                tracing::warn!("Initial workspace scan encountered error: {}", e);
                client
                    .log_message(
                        MessageType::WARNING,
                        format!("Archon workspace scan warning: {e}"),
                    )
                    .await;
            } else {
                tracing::info!(
                    "Archon initial workspace scan complete. Discovered {} files.",
                    state_guard.discovered_files.len()
                );
                client
                    .log_message(
                        MessageType::INFO,
                        format!(
                            "Archon workspace scan complete ({} files).",
                            state_guard.discovered_files.len()
                        ),
                    )
                    .await;
            }
        });
    }

    async fn shutdown(&self) -> Result<()> {
        tracing::info!("Archon Language Server shutdown requested.");
        let mut state = self.state.write().await;
        state.shutdown();
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let version = params.text_document.version;
        let language_id = params.text_document.language_id;
        let text = params.text_document.text;

        let mut state = self.state.write().await;
        if let Err(e) = state.open_document(uri.clone(), version, language_id, text) {
            tracing::warn!("Failed to open document '{}': {}", uri, e);
        }
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        let version = params.text_document.version;

        {
            let mut state = self.state.write().await;
            if let Err(e) = state.update_document_content(&uri, version, params.content_changes) {
                tracing::warn!("Failed to update document buffer '{}': {}", uri, e);
                return;
            }
        }

        self.trigger_debounced_parse(uri, version).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri;
        let mut state = self.state.write().await;
        if let Err(e) = state.close_document(&uri) {
            tracing::warn!("Failed to close document '{}': {}", uri, e);
        }
    }

    async fn did_change_watched_files(&self, params: DidChangeWatchedFilesParams) {
        let mut state = self.state.write().await;
        if let Err(e) = state.handle_watched_files_change(params.changes) {
            tracing::warn!("Failed to handle watched files change: {}", e);
        }
    }
}

/// Helper function to create a new LSP service and server state.
pub fn create_service() -> (
    LspService<ArchonLanguageServer>,
    tower_lsp::ClientSocket,
    Arc<RwLock<ServerState>>,
) {
    let state = Arc::new(RwLock::new(ServerState::new()));
    let state_clone = Arc::clone(&state);
    let (service, socket) =
        LspService::new(|client| ArchonLanguageServer::new(client, state_clone));
    (service, socket, state)
}

/// Helper function to create a new LSP service with a given state.
pub fn create_service_with_state(
    state: Arc<RwLock<ServerState>>,
) -> (LspService<ArchonLanguageServer>, tower_lsp::ClientSocket) {
    let state_clone = Arc::clone(&state);
    let (service, socket) =
        LspService::new(|client| ArchonLanguageServer::new(client, state_clone));
    (service, socket)
}

/// Runs the Archon Language Server Protocol daemon over stdio.
pub async fn serve_stdio() -> AnyhowResult<()> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket, _state) = create_service();
    Server::new(stdin, stdout, socket).serve(service).await;

    Ok(())
}
