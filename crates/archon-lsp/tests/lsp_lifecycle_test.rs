//! End-to-end integration tests for Archon LSP daemon lifecycle and document synchronization.

use std::sync::Arc;
use std::time::{Duration, Instant};

use archon_lsp::server::{create_service, ArchonLanguageServer};
use archon_lsp::state::ServerState;
use tempfile::tempdir;
use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
use tower_lsp::lsp_types::*;
use tower_lsp::{LanguageServer, Server};

/// Formats a JSON-RPC payload with standard LSP HTTP-like headers.
fn format_lsp_message(json: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{}", json.len(), json).into_bytes()
}

/// Reads a single framed LSP message from an async stream.
async fn read_lsp_message(
    reader: &mut (impl AsyncReadExt + Unpin),
) -> anyhow::Result<serde_json::Value> {
    let mut header_buf = Vec::new();
    let mut byte = [0u8; 1];

    // Read headers until "\r\n\r\n"
    loop {
        reader.read_exact(&mut byte).await?;
        header_buf.push(byte[0]);
        if header_buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }

    let header_str = String::from_utf8_lossy(&header_buf);
    let mut content_length = 0;
    for line in header_str.lines() {
        if let Some(len_str) = line.strip_prefix("Content-Length: ") {
            content_length = len_str.trim().parse::<usize>()?;
        }
    }

    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).await?;
    let val: serde_json::Value = serde_json::from_slice(&body)?;
    Ok(val)
}

/// Reads messages from the server until a response matching `expected_id` is found.
async fn read_lsp_response(
    reader: &mut (impl AsyncReadExt + Unpin),
    expected_id: i64,
) -> anyhow::Result<serde_json::Value> {
    loop {
        let msg = read_lsp_message(reader).await?;
        if msg.get("id").and_then(|v| v.as_i64()) == Some(expected_id) {
            return Ok(msg);
        }
    }
}

#[tokio::test]
async fn test_initialize_handshake() {
    let state = Arc::new(tokio::sync::RwLock::new(ServerState::new()));
    let (service, _socket) = archon_lsp::create_service_with_state(Arc::clone(&state));
    let server = ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state));

    let dir = tempdir().unwrap();
    let root_path = dir.path().to_path_buf();
    let root_uri = Url::from_directory_path(&root_path).unwrap();

    let init_params = InitializeParams {
        root_uri: Some(root_uri.clone()),
        capabilities: ClientCapabilities::default(),
        ..InitializeParams::default()
    };

    let result = server.initialize(init_params).await.unwrap();

    // Verify negotiated capabilities
    assert_eq!(
        result.capabilities.text_document_sync,
        Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL))
    );
    assert_eq!(
        result.capabilities.hover_provider,
        Some(HoverProviderCapability::Simple(true))
    );
    assert_eq!(
        result.capabilities.code_action_provider,
        Some(CodeActionProviderCapability::Simple(true))
    );

    // Verify server info
    let info = result.server_info.unwrap();
    assert_eq!(info.name, "archon-lsp");
    assert!(!info.version.unwrap().is_empty());

    // Verify state workspace root
    let state_guard = state.read().await;
    assert_eq!(state_guard.workspace_root.as_ref(), Some(&root_path));
}

#[tokio::test]
async fn test_document_lifecycle_open_change_close() {
    let state = Arc::new(tokio::sync::RwLock::new(ServerState::new()));
    let (service, _socket) = archon_lsp::create_service_with_state(Arc::clone(&state));
    let server = ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state));

    let dir = tempdir().unwrap();
    let root_path = dir.path().to_path_buf();
    let file_path = root_path.join("service.ts");
    std::fs::write(&file_path, "export class InitialService {}\n").unwrap();

    let uri = Url::from_file_path(&file_path).unwrap();
    {
        let mut state_guard = state.write().await;
        state_guard.set_workspace_root(root_path);
    }

    // 1. did_open
    let open_params = DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "typescript".to_string(),
            version: 1,
            text: "export class InitialService {}\n".to_string(),
        },
    };
    server.did_open(open_params).await;

    {
        let state_guard = state.read().await;
        let buf = state_guard
            .get_document(&uri)
            .expect("Document should be stored");
        assert_eq!(buf.version, 1);
        assert!(!buf.is_dirty);
        assert_eq!(buf.last_parsed_version, Some(1));
        assert!(state_guard.graph.contains_node("service.ts"));
    }

    // 2. did_change
    let change_params = DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "export class InitialService {}\nexport class AddedEntity {}\n".to_string(),
        }],
    };
    server.did_change(change_params).await;

    // Immediately after did_change, buffer is updated and marked dirty
    {
        let state_guard = state.read().await;
        let buf = state_guard.get_document(&uri).unwrap();
        assert_eq!(buf.version, 2);
        assert!(buf.is_dirty);
        assert!(buf.text.contains("AddedEntity"));
    }

    // Immediately trigger parse to update graph
    server.parse_immediate(&uri).await.unwrap();

    {
        let state_guard = state.read().await;
        let buf = state_guard.get_document(&uri).unwrap();
        assert!(!buf.is_dirty);
        assert_eq!(buf.last_parsed_version, Some(2));
    }

    // 3. did_close reverts to disk version
    let close_params = DidCloseTextDocumentParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
    };
    server.did_close(close_params).await;

    {
        let state_guard = state.read().await;
        assert!(state_guard.get_document(&uri).is_none());
        // Graph is reverted to disk version
        assert!(state_guard.graph.contains_node("service.ts"));
    }
}

#[tokio::test]
async fn test_document_incremental_change() {
    let state = Arc::new(tokio::sync::RwLock::new(ServerState::new()));
    let (service, _socket) = archon_lsp::create_service_with_state(Arc::clone(&state));
    let server = ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state));

    let uri = Url::parse("file:///workspace/src/model.py").unwrap();

    // Open python model
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "python".to_string(),
                version: 1,
                text: "class User:\n    pass\n".to_string(),
            },
        })
        .await;

    // Incremental range edit: replace "pass" with "name: str"
    server
        .did_change(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 2,
            },
            content_changes: vec![TextDocumentContentChangeEvent {
                range: Some(Range {
                    start: Position {
                        line: 1,
                        character: 4,
                    },
                    end: Position {
                        line: 1,
                        character: 8,
                    },
                }),
                range_length: None,
                text: "name: str".to_string(),
            }],
        })
        .await;

    let text = {
        let state_guard = state.read().await;
        state_guard.get_document(&uri).unwrap().text.clone()
    };
    assert_eq!(text, "class User:\n    name: str\n");

    server.parse_immediate(&uri).await.unwrap();

    let state_guard = state.read().await;
    let buf = state_guard.get_document(&uri).unwrap();
    assert_eq!(buf.last_parsed_version, Some(2));
}

#[tokio::test]
async fn test_debounced_reparsing_performance() {
    let state = Arc::new(tokio::sync::RwLock::new(ServerState::new()));
    let (service, _socket) = archon_lsp::create_service_with_state(Arc::clone(&state));
    // Set a very small debounce window of 10ms for snappy testing
    let server = ArchonLanguageServer::with_debounce(
        service.inner().client().clone(),
        Arc::clone(&state),
        Duration::from_millis(10),
    );

    let uri = Url::parse("file:///workspace/src/rapid.ts").unwrap();

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: "export const count = 0;\n".to_string(),
            },
        })
        .await;

    let start = Instant::now();

    // Fire 5 rapid did_change events (simulating fast typing)
    for i in 2..=6 {
        server
            .did_change(DidChangeTextDocumentParams {
                text_document: VersionedTextDocumentIdentifier {
                    uri: uri.clone(),
                    version: i,
                },
                content_changes: vec![TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: format!("export const count = {i};\n"),
                }],
            })
            .await;
    }

    // Wait for debounced re-parsing to complete
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(15)).await;
        let state_guard = state.read().await;
        if let Some(buf) = state_guard.get_document(&uri) {
            if !buf.is_dirty {
                break;
            }
        }
    }

    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(500),
        "Debounced re-parsing took too long: {:?}",
        elapsed
    );

    let state_guard = state.read().await;
    let buf = state_guard.get_document(&uri).unwrap();
    assert_eq!(buf.version, 6);
    assert!(!buf.is_dirty);
    assert_eq!(buf.last_parsed_version, Some(6));
    assert!(buf.text.contains("count = 6;"));
}

#[tokio::test]
async fn test_shutdown_and_exit_lifecycle() {
    let state = Arc::new(tokio::sync::RwLock::new(ServerState::new()));
    let (service, _socket) = archon_lsp::create_service_with_state(Arc::clone(&state));
    let server = ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state));

    assert!(!state.read().await.is_shutdown);

    server.shutdown().await.unwrap();

    assert!(state.read().await.is_shutdown);
}

#[tokio::test]
async fn test_watched_files_disk_changes() {
    let state = Arc::new(tokio::sync::RwLock::new(ServerState::new()));
    let (service, _socket) = archon_lsp::create_service_with_state(Arc::clone(&state));
    let server = ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state));

    let dir = tempdir().unwrap();
    let root_path = dir.path().to_path_buf();
    let file_path = root_path.join("watched.rs");
    std::fs::write(&file_path, "pub fn watched() {}\n").unwrap();

    let uri = Url::from_file_path(&file_path).unwrap();
    {
        let mut state_guard = state.write().await;
        state_guard.set_workspace_root(root_path);
    }

    // Created event
    let event = FileEvent {
        uri: uri.clone(),
        typ: FileChangeType::CREATED,
    };
    server
        .did_change_watched_files(DidChangeWatchedFilesParams {
            changes: vec![event],
        })
        .await;

    {
        let state_guard = state.read().await;
        assert!(state_guard.graph.contains_node("watched.rs"));
    }

    // Deleted event
    let delete_event = FileEvent {
        uri: uri.clone(),
        typ: FileChangeType::DELETED,
    };
    server
        .did_change_watched_files(DidChangeWatchedFilesParams {
            changes: vec![delete_event],
        })
        .await;

    {
        let state_guard = state.read().await;
        assert!(!state_guard.graph.contains_node("watched.rs"));
    }
}

#[tokio::test]
async fn test_mock_jsonrpc_client_handshake_and_lifecycle() {
    let (mut client_write, server_read) = duplex(1024 * 64);
    let (server_write, mut client_read) = duplex(1024 * 64);

    let (service, socket, state) = create_service();

    let server_task = tokio::spawn(async move {
        Server::new(server_read, server_write, socket)
            .serve(service)
            .await;
    });

    // 1. Send initialize request
    let init_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "capabilities": {},
            "rootUri": "file:///test/workspace"
        }
    })
    .to_string();

    client_write
        .write_all(&format_lsp_message(&init_req))
        .await
        .unwrap();

    let init_resp = read_lsp_response(&mut client_read, 1).await.unwrap();
    assert_eq!(init_resp["id"], 1);
    assert_eq!(
        init_resp["result"]["capabilities"]["textDocumentSync"],
        1 // TextDocumentSyncKind::FULL = 1
    );
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "archon-lsp");

    // 2. Send initialized notification
    let initialized_notif = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "initialized",
        "params": {}
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&initialized_notif))
        .await
        .unwrap();

    // 3. Send textDocument/didOpen
    let did_open = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": "file:///test/workspace/src/index.ts",
                "languageId": "typescript",
                "version": 1,
                "text": "export const ARCHON = 100;\n"
            }
        }
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&did_open))
        .await
        .unwrap();

    // Give server event loop a moment to ingest didOpen
    tokio::time::sleep(Duration::from_millis(20)).await;

    {
        let state_guard = state.read().await;
        let test_uri = Url::parse("file:///test/workspace/src/index.ts").unwrap();
        assert!(state_guard.documents.contains_key(&test_uri));
    }

    // 4. Send shutdown request
    let shutdown_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "shutdown",
        "params": null
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&shutdown_req))
        .await
        .unwrap();

    let shutdown_resp = read_lsp_response(&mut client_read, 2).await.unwrap();
    assert_eq!(shutdown_resp["id"], 2);
    assert!(shutdown_resp["result"].is_null());

    // 5. Send exit notification
    let exit_notif = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "exit",
        "params": null
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&exit_notif))
        .await
        .unwrap();

    // Close client writer (EOF)
    drop(client_write);

    // Wait for server task to finish
    let res = tokio::time::timeout(Duration::from_millis(500), server_task).await;
    assert!(res.is_ok(), "Server should terminate cleanly on exit");
}
