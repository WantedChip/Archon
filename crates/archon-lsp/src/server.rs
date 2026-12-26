//! Language Server Protocol implementation for Archon.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result as AnyhowResult;
use tokio::sync::{Mutex, RwLock};
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{async_trait, Client, LanguageServer, LspService, Server};

use crate::diagnostics::convert_violations_to_diagnostics_with_texts;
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
    /// Set of document URIs currently published with active diagnostics.
    published_uris: Arc<Mutex<HashSet<Url>>>,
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
            published_uris: Arc::new(Mutex::new(HashSet::new())),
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
    pub async fn trigger_debounced_parse(&self, uri: Url, version: i32) {
        let mut pending = self.pending_parses.lock().await;

        // Abort previous pending parse for this document if still queued
        if let Some(existing) = pending.remove(&uri) {
            existing.abort();
        }

        let state = Arc::clone(&self.state);
        let uri_clone = uri.clone();
        let pending_map = Arc::clone(&self.pending_parses);
        let published_uris = Arc::clone(&self.published_uris);
        let client = self.client.clone();
        let delay = self.debounce_duration;

        let handle = tokio::spawn(async move {
            tokio::time::sleep(delay).await;

            // Re-parse dirty document content in background
            {
                let mut state_guard = state.write().await;
                if let Err(e) = state_guard.parse_document(&uri_clone) {
                    tracing::warn!("Background re-parsing failed for '{}': {}", uri_clone, e);
                }
            }

            // Immediately publish updated diagnostics following parse
            Self::publish_diagnostics_impl(
                &client,
                &state,
                &published_uris,
                Some((&uri_clone, Some(version))),
            )
            .await;

            // Remove completed task from pending map
            let mut map = pending_map.lock().await;
            map.remove(&uri_clone);
        });

        pending.insert(uri, handle);
    }

    /// Immediately re-parses the document without debouncing and publishes diagnostics.
    pub async fn parse_immediate(&self, uri: &Url) -> AnyhowResult<()> {
        let mut pending = self.pending_parses.lock().await;
        if let Some(existing) = pending.remove(uri) {
            existing.abort();
        }
        drop(pending);

        let version = {
            let mut state = self.state.write().await;
            state.parse_document(uri)?;
            state.get_document(uri).map(|d| d.version)
        };

        self.publish_diagnostics_all(Some((uri, version))).await;
        Ok(())
    }

    /// Publishes updated diagnostics across open documents and workspace files.
    pub async fn publish_diagnostics_all(&self, target: Option<(&Url, Option<i32>)>) {
        Self::publish_diagnostics_impl(&self.client, &self.state, &self.published_uris, target)
            .await;
    }

    /// Internal static implementation of diagnostic publication.
    pub async fn publish_diagnostics_impl(
        client: &Client,
        state: &Arc<RwLock<ServerState>>,
        published_uris: &Arc<Mutex<HashSet<Url>>>,
        target: Option<(&Url, Option<i32>)>,
    ) {
        let (violations, open_docs, doc_texts, root) = {
            let mut state_guard = state.write().await;
            let violations = state_guard.evaluate_violations();
            let open_docs: Vec<(Url, i32, String)> = state_guard
                .documents
                .values()
                .map(|d| (d.uri.clone(), d.version, d.rel_path.clone()))
                .collect();
            let doc_texts: HashMap<Url, String> = state_guard
                .documents
                .values()
                .map(|d| (d.uri.clone(), d.text.clone()))
                .collect();
            let root = state_guard.workspace_root.clone();
            (violations, open_docs, doc_texts, root)
        };

        let docs_summary: Vec<(Url, String)> = open_docs
            .iter()
            .map(|(u, _, rel)| (u.clone(), rel.clone()))
            .collect();

        let mut diag_map = convert_violations_to_diagnostics_with_texts(
            &violations,
            &docs_summary,
            root.as_deref(),
            Some(&doc_texts),
        );

        let mut pub_guard = published_uris.lock().await;

        // 1. Publish for target document if provided
        if let Some((target_uri, target_version)) = target {
            let diags = diag_map.remove(target_uri).unwrap_or_default();
            if diags.is_empty() {
                pub_guard.remove(target_uri);
            } else {
                pub_guard.insert(target_uri.clone());
            }
            client
                .publish_diagnostics(target_uri.clone(), diags, target_version)
                .await;
        }

        // 2. Publish for all other open documents
        for (doc_uri, doc_version, _) in &open_docs {
            if Some(doc_uri) != target.map(|(u, _)| u) {
                let diags = diag_map.remove(doc_uri).unwrap_or_default();
                if diags.is_empty() {
                    pub_guard.remove(doc_uri);
                } else {
                    pub_guard.insert(doc_uri.clone());
                }
                client
                    .publish_diagnostics(doc_uri.clone(), diags, Some(*doc_version))
                    .await;
            }
        }

        // 3. Clear any previously published URIs that are now clean and not open
        let mut to_clear = Vec::new();
        for prev_uri in pub_guard.iter() {
            if !diag_map.contains_key(prev_uri) && !open_docs.iter().any(|(u, _, _)| u == prev_uri)
            {
                to_clear.push(prev_uri.clone());
            }
        }
        for clear_uri in to_clear {
            client
                .publish_diagnostics(clear_uri.clone(), Vec::new(), None)
                .await;
            pub_guard.remove(&clear_uri);
        }

        // 4. Publish any remaining workspace files with active violations
        for (file_uri, diags) in diag_map {
            if !diags.is_empty() {
                pub_guard.insert(file_uri.clone());
                client.publish_diagnostics(file_uri, diags, None).await;
            }
        }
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

        // Spawn background initial workspace scanning without holding the state lock across disk I/O
        let state = Arc::clone(&self.state);
        let client = self.client.clone();
        let published_uris = Arc::clone(&self.published_uris);
        tokio::spawn(async move {
            let snapshot = {
                let mut state_guard = state.write().await;
                state_guard.scan_snapshot()
            };

            if let Some(snapshot) = snapshot {
                let scan_res = tokio::task::spawn_blocking(move || {
                    ServerState::perform_workspace_scan(snapshot)
                })
                .await;

                match scan_res {
                    Ok(Ok(output)) => {
                        let file_count = output.discovered_files.len();
                        {
                            let mut state_guard = state.write().await;
                            state_guard.apply_scan_output(output);
                        }
                        tracing::info!(
                            "Archon initial workspace scan complete. Discovered {} files.",
                            file_count
                        );
                        client
                            .log_message(
                                MessageType::INFO,
                                format!("Archon workspace scan complete ({file_count} files)."),
                            )
                            .await;
                    }
                    Ok(Err(e)) => {
                        let err_msg = e.to_string();
                        if err_msg.contains("Failed to load Archon config") {
                            tracing::error!("{}", err_msg);
                            client.log_message(MessageType::ERROR, &err_msg).await;
                            client.show_message(MessageType::ERROR, &err_msg).await;
                        } else {
                            tracing::warn!("Initial workspace scan encountered error: {}", err_msg);
                            client
                                .log_message(
                                    MessageType::WARNING,
                                    format!("Archon workspace scan warning: {err_msg}"),
                                )
                                .await;
                        }
                    }
                    Err(join_err) => {
                        tracing::error!("Background workspace scan task panicked: {}", join_err);
                        client
                            .log_message(
                                MessageType::ERROR,
                                format!("Archon workspace scan task failed: {join_err}"),
                            )
                            .await;
                    }
                }
            } else {
                let mut state_guard = state.write().await;
                state_guard.scan_completed = true;
            }

            // Publish initial diagnostics across workspace
            Self::publish_diagnostics_impl(&client, &state, &published_uris, None).await;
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

        {
            let mut state = self.state.write().await;
            if let Err(e) = state.open_document(uri.clone(), version, language_id, text) {
                tracing::warn!("Failed to open document '{}': {}", uri, e);
            }
        }

        self.publish_diagnostics_all(Some((&uri, Some(version))))
            .await;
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
        {
            let mut state = self.state.write().await;
            if let Err(e) = state.close_document(&uri) {
                tracing::warn!("Failed to close document '{}': {}", uri, e);
            }
        }

        // Clear diagnostics for closed document
        self.client
            .publish_diagnostics(uri.clone(), Vec::new(), None)
            .await;
        {
            let mut pub_guard = self.published_uris.lock().await;
            pub_guard.remove(&uri);
        }

        // Refresh remaining open documents
        self.publish_diagnostics_all(None).await;
    }

    async fn did_change_watched_files(&self, params: DidChangeWatchedFilesParams) {
        let err = {
            let mut state = self.state.write().await;
            state.handle_watched_files_change(params.changes).err()
        };

        if let Some(e) = err {
            let msg = format!("Archon watched files update failed: {e}");
            tracing::error!("{}", msg);
            let msg_type = if msg.contains("Failed to load Archon config") {
                MessageType::ERROR
            } else {
                MessageType::WARNING
            };
            self.client.log_message(msg_type, &msg).await;
            if msg_type == MessageType::ERROR {
                self.client.show_message(MessageType::ERROR, &msg).await;
            }
        }

        self.publish_diagnostics_all(None).await;
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let state = self.state.read().await;
        let hover = crate::hover::HoverProvider::provide_hover(&params, &state);
        Ok(hover)
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let state = self.state.read().await;
        let actions = crate::code_actions::CodeActionProvider::provide_actions(&params, &state);
        if actions.is_empty() {
            Ok(None)
        } else {
            Ok(Some(actions))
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
