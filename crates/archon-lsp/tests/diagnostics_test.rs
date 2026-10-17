//! Real-time architectural diagnostic publisher integration tests for Archon LSP.

use std::sync::Arc;
use std::time::Duration;

use archon_core::config::{ArchonConfig, LayerDefinition, RuleDefinition, RuleMode, RuleSeverity};
use archon_lsp::diagnostics::diagnostics_for_document;
use archon_lsp::server::{create_service_with_state, ArchonLanguageServer};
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

/// Reads messages until a publishDiagnostics notification matching `expected_uri` and optional `expected_version` is found.
async fn read_lsp_diagnostics(
    reader: &mut (impl AsyncReadExt + Unpin),
    expected_uri: &str,
    expected_version: Option<i32>,
) -> anyhow::Result<serde_json::Value> {
    loop {
        let msg = read_lsp_message(reader).await?;
        if msg.get("method").and_then(|m| m.as_str()) == Some("textDocument/publishDiagnostics") {
            let params = &msg["params"];
            if params["uri"].as_str() == Some(expected_uri) {
                if let Some(ver) = expected_version {
                    if params.get("version").and_then(|v| v.as_i64()) == Some(ver as i64) {
                        return Ok(msg);
                    }
                } else {
                    return Ok(msg);
                }
            }
        }
    }
}

/// Helper to set up a workspace with custom Archon configuration.
fn setup_workspace_with_config(config: ArchonConfig) -> (tempfile::TempDir, ServerState) {
    let dir = tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // Write config to archon.config.json
    let config_json = serde_json::to_string_pretty(&config).unwrap();
    std::fs::write(root.join("archon.config.json"), config_json).unwrap();

    let mut state = ServerState::with_workspace_root(root);
    let _ = state.load_config();
    (dir, state)
}

#[tokio::test]
async fn test_boundary_violation_diagnostic_generation_and_exact_range() {
    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition {
            name: Some("no-infra-in-domain".to_string()),
            from: "domain".to_string(),
            allow: Vec::new(),
            deny: vec!["infra".to_string()],
            to: Some("infra".to_string()),
            mode: Some(RuleMode::Deny),
            severity: RuleSeverity::Error,
            message: Some("Domain layer cannot import Infrastructure layer".to_string()),
        }],
        ..ArchonConfig::default()
    };

    let (dir, state) = setup_workspace_with_config(config);
    let state_arc = Arc::new(tokio::sync::RwLock::new(state));
    let (service, _socket) = create_service_with_state(Arc::clone(&state_arc));
    let server =
        ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state_arc));

    let root = dir.path().to_path_buf();
    let infra_path = root.join("src/infra/db.ts");
    std::fs::create_dir_all(infra_path.parent().unwrap()).unwrap();
    std::fs::write(&infra_path, "export class Database {}\n").unwrap();

    let domain_path = root.join("src/domain/user.ts");
    std::fs::create_dir_all(domain_path.parent().unwrap()).unwrap();
    let violating_code = "import { Database } from '../infra/db';\n\nexport class UserService {\n    db = new Database();\n}\n";
    std::fs::write(&domain_path, violating_code).unwrap();

    let domain_uri = Url::from_file_path(&domain_path).unwrap();

    // Open violating document
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: domain_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: violating_code.to_string(),
            },
        })
        .await;

    // Verify diagnostics generated on user.ts
    let state_guard = state_arc.read().await;
    let violations = state_guard.evaluate_violations_ref();
    let diags =
        diagnostics_for_document(&domain_uri, "src/domain/user.ts", &violations, Some(&root));

    assert_eq!(
        diags.len(),
        1,
        "Expected exactly 1 boundary violation diagnostic"
    );
    let d = &diags[0];
    assert_eq!(d.severity, Some(DiagnosticSeverity::ERROR));
    assert_eq!(d.source, Some("archon".to_string()));
    assert_eq!(
        d.code,
        Some(NumberOrString::String(
            "archon(no-infra-in-domain)".to_string()
        ))
    );

    // Range should exactly target line 1 (0-based line 0) import statement
    assert_eq!(d.range.start.line, 0);
    assert_eq!(d.range.start.character, 0);
    assert_eq!(d.range.end.line, 0);
    assert!(d.range.end.character >= 30);

    // Message must include explanation and remediation hint
    assert!(d
        .message
        .contains("Domain layer cannot import Infrastructure layer"));
    assert!(d.message.contains("Remediation: Invert dependency"));
}

#[tokio::test]
async fn test_fixing_illegal_import_clears_diagnostic() {
    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition {
            name: Some("no-infra-in-domain".to_string()),
            from: "domain".to_string(),
            allow: Vec::new(),
            deny: vec!["infra".to_string()],
            to: Some("infra".to_string()),
            mode: Some(RuleMode::Deny),
            severity: RuleSeverity::Error,
            message: Some("Domain layer cannot import Infrastructure layer".to_string()),
        }],
        ..ArchonConfig::default()
    };

    let (dir, state) = setup_workspace_with_config(config);
    let state_arc = Arc::new(tokio::sync::RwLock::new(state));
    let (service, _socket) = create_service_with_state(Arc::clone(&state_arc));
    let server =
        ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state_arc));

    let root = dir.path().to_path_buf();
    let infra_path = root.join("src/infra/db.ts");
    std::fs::create_dir_all(infra_path.parent().unwrap()).unwrap();
    std::fs::write(&infra_path, "export class Database {}\n").unwrap();

    let domain_path = root.join("src/domain/user.ts");
    std::fs::create_dir_all(domain_path.parent().unwrap()).unwrap();
    let violating_code = "import { Database } from '../infra/db';\n\nexport class UserService {}\n";
    std::fs::write(&domain_path, violating_code).unwrap();

    let domain_uri = Url::from_file_path(&domain_path).unwrap();

    // 1. Open violating document
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: domain_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: violating_code.to_string(),
            },
        })
        .await;

    {
        let state_guard = state_arc.read().await;
        let violations = state_guard.evaluate_violations_ref();
        let diags =
            diagnostics_for_document(&domain_uri, "src/domain/user.ts", &violations, Some(&root));
        assert_eq!(diags.len(), 1);
    }

    // 2. Fix document content: remove illegal import
    let clean_code = "export class UserService {\n    name = 'clean';\n}\n";
    server
        .did_change(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: domain_uri.clone(),
                version: 2,
            },
            content_changes: vec![TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: clean_code.to_string(),
            }],
        })
        .await;

    // Trigger parse without waiting for debounce in test
    server.parse_immediate(&domain_uri).await.unwrap();

    // 3. Diagnostics must be completely cleared immediately
    let state_guard = state_arc.read().await;
    let violations = state_guard.evaluate_violations_ref();
    let diags =
        diagnostics_for_document(&domain_uri, "src/domain/user.ts", &violations, Some(&root));
    assert_eq!(
        diags.len(),
        0,
        "Expected diagnostics to be cleared after fixing forbidden import"
    );
}

#[tokio::test]
async fn test_circular_dependency_diagnostics_span_all_participating_imports() {
    let mut config = ArchonConfig::default();
    config.cycles.enabled = true;
    config.cycles.severity = RuleSeverity::Error;

    let (dir, state) = setup_workspace_with_config(config);
    let state_arc = Arc::new(tokio::sync::RwLock::new(state));
    let (service, _socket) = create_service_with_state(Arc::clone(&state_arc));
    let server =
        ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state_arc));

    let root = dir.path().to_path_buf();
    let src_dir = root.join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    let a_path = src_dir.join("a.ts");
    let b_path = src_dir.join("b.ts");

    let a_code = "import { b } from './b';\nexport const a = b + 1;\n";
    let b_code = "import { a } from './a';\nexport const b = a + 1;\n";

    std::fs::write(&a_path, a_code).unwrap();
    std::fs::write(&b_path, b_code).unwrap();

    let a_uri = Url::from_file_path(&a_path).unwrap();
    let b_uri = Url::from_file_path(&b_path).unwrap();

    // Open both files
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: a_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: a_code.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: b_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: b_code.to_string(),
            },
        })
        .await;

    let state_guard = state_arc.read().await;
    let violations = state_guard.evaluate_violations_ref();
    let diags_a = diagnostics_for_document(&a_uri, "src/a.ts", &violations, Some(&root));
    assert_eq!(diags_a.len(), 1, "Expected cycle diagnostic on src/a.ts");
    assert_eq!(diags_a[0].severity, Some(DiagnosticSeverity::ERROR));
    assert_eq!(
        diags_a[0].code,
        Some(NumberOrString::String("archon(cycles)".to_string()))
    );
    assert_eq!(diags_a[0].range.start.line, 0); // Spans import statement on line 1
    assert!(diags_a[0].message.contains("Circular dependency detected"));
    assert!(diags_a[0].message.contains("a.ts"));
    assert!(diags_a[0].message.contains("b.ts"));

    // Related information in a.ts points to b.ts
    let related_a = diags_a[0].related_information.as_ref().unwrap();
    assert_eq!(related_a.len(), 1);
    assert_eq!(related_a[0].location.uri, b_uri);

    // Verify diagnostics on src/b.ts
    let diags_b = diagnostics_for_document(&b_uri, "src/b.ts", &violations, Some(&root));
    assert_eq!(diags_b.len(), 1, "Expected cycle diagnostic on src/b.ts");
    assert_eq!(diags_b[0].severity, Some(DiagnosticSeverity::ERROR));
    assert_eq!(
        diags_b[0].code,
        Some(NumberOrString::String("archon(cycles)".to_string()))
    );
    assert_eq!(diags_b[0].range.start.line, 0); // Spans import statement on line 1
    assert!(diags_b[0].message.contains("Circular dependency detected"));

    // Related information in b.ts points to a.ts
    let related_b = diags_b[0].related_information.as_ref().unwrap();
    assert_eq!(related_b.len(), 1);
    assert_eq!(related_b[0].location.uri, a_uri);
}

#[tokio::test]
async fn test_breaking_cycle_clears_diagnostics_for_all_participating_files() {
    let mut config = ArchonConfig::default();
    config.cycles.enabled = true;
    config.cycles.severity = RuleSeverity::Error;

    let (dir, state) = setup_workspace_with_config(config);
    let state_arc = Arc::new(tokio::sync::RwLock::new(state));
    let (service, _socket) = create_service_with_state(Arc::clone(&state_arc));
    let server =
        ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state_arc));

    let root = dir.path().to_path_buf();
    let src_dir = root.join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    let a_path = src_dir.join("a.ts");
    let b_path = src_dir.join("b.ts");

    let a_code = "import { b } from './b';\nexport const a = b + 1;\n";
    let b_code = "import { a } from './a';\nexport const b = a + 1;\n";

    std::fs::write(&a_path, a_code).unwrap();
    std::fs::write(&b_path, b_code).unwrap();

    let a_uri = Url::from_file_path(&a_path).unwrap();
    let b_uri = Url::from_file_path(&b_path).unwrap();

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: a_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: a_code.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: b_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: b_code.to_string(),
            },
        })
        .await;

    // Break the cycle by editing b.ts
    let clean_b = "export const b = 42;\n";
    server
        .did_change(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: b_uri.clone(),
                version: 2,
            },
            content_changes: vec![TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: clean_b.to_string(),
            }],
        })
        .await;

    server.parse_immediate(&b_uri).await.unwrap();

    let state_guard = state_arc.read().await;
    let violations = state_guard.evaluate_violations_ref();

    // Both a.ts and b.ts diagnostics must now be cleared
    let diags_a = diagnostics_for_document(&a_uri, "src/a.ts", &violations, Some(&root));
    let diags_b = diagnostics_for_document(&b_uri, "src/b.ts", &violations, Some(&root));

    assert_eq!(
        diags_a.len(),
        0,
        "Cycle diagnostic in a.ts should be cleared"
    );
    assert_eq!(
        diags_b.len(),
        0,
        "Cycle diagnostic in b.ts should be cleared"
    );
}

#[tokio::test]
async fn test_diagnostics_reflect_configured_severity_levels() {
    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("app", vec!["src/app/**".to_string()]),
            LayerDefinition::new("warn_target", vec!["src/warn/**".to_string()]),
            LayerDefinition::new("info_target", vec!["src/info/**".to_string()]),
        ],
        rules: vec![
            RuleDefinition {
                name: Some("warn-rule".to_string()),
                from: "app".to_string(),
                allow: Vec::new(),
                deny: vec!["warn_target".to_string()],
                to: Some("warn_target".to_string()),
                mode: Some(RuleMode::Deny),
                severity: RuleSeverity::Warn,
                message: Some("App should not depend on warn target".to_string()),
            },
            RuleDefinition {
                name: Some("info-rule".to_string()),
                from: "app".to_string(),
                allow: Vec::new(),
                deny: vec!["info_target".to_string()],
                to: Some("info_target".to_string()),
                mode: Some(RuleMode::Deny),
                severity: RuleSeverity::Info,
                message: Some("App should not depend on info target".to_string()),
            },
        ],
        ..ArchonConfig::default()
    };

    let (dir, state) = setup_workspace_with_config(config);
    let state_arc = Arc::new(tokio::sync::RwLock::new(state));
    let (service, _socket) = create_service_with_state(Arc::clone(&state_arc));
    let server =
        ArchonLanguageServer::new(service.inner().client().clone(), Arc::clone(&state_arc));

    let root = dir.path().to_path_buf();
    let warn_path = root.join("src/warn/mod.ts");
    let info_path = root.join("src/info/mod.ts");
    let app_path = root.join("src/app/main.ts");

    std::fs::create_dir_all(warn_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(info_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(app_path.parent().unwrap()).unwrap();

    std::fs::write(&warn_path, "export const W = 1;\n").unwrap();
    std::fs::write(&info_path, "export const I = 2;\n").unwrap();

    let app_code = "import { W } from '../warn/mod';\nimport { I } from '../info/mod';\n";
    std::fs::write(&app_path, app_code).unwrap();

    let app_uri = Url::from_file_path(&app_path).unwrap();

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: app_uri.clone(),
                language_id: "typescript".to_string(),
                version: 1,
                text: app_code.to_string(),
            },
        })
        .await;

    let state_guard = state_arc.read().await;
    let violations = state_guard.evaluate_violations_ref();
    let diags = diagnostics_for_document(&app_uri, "src/app/main.ts", &violations, Some(&root));

    assert_eq!(
        diags.len(),
        2,
        "Expected 2 diagnostics with different severities"
    );

    let warn_diag = diags
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("archon(warn-rule)".to_string())))
        .expect("warn diagnostic present");
    assert_eq!(warn_diag.severity, Some(DiagnosticSeverity::WARNING));

    let info_diag = diags
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("archon(info-rule)".to_string())))
        .expect("info diagnostic present");
    assert_eq!(info_diag.severity, Some(DiagnosticSeverity::INFORMATION));
}

#[tokio::test]
async fn test_jsonrpc_realtime_diagnostic_wire_transport() {
    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition {
            name: Some("no-infra-in-domain".to_string()),
            from: "domain".to_string(),
            allow: Vec::new(),
            deny: vec!["infra".to_string()],
            to: Some("infra".to_string()),
            mode: Some(RuleMode::Deny),
            severity: RuleSeverity::Error,
            message: Some("Forbidden infra import".to_string()),
        }],
        ..ArchonConfig::default()
    };

    let dir = tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(
        root.join("archon.config.json"),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();

    let infra_path = root.join("src/infra/db.ts");
    std::fs::create_dir_all(infra_path.parent().unwrap()).unwrap();
    std::fs::write(&infra_path, "export class Database {}\n").unwrap();

    let domain_path = root.join("src/domain/user.ts");
    std::fs::create_dir_all(domain_path.parent().unwrap()).unwrap();
    std::fs::write(&domain_path, "export class UserService {}\n").unwrap();

    let (client_read, mut server_write) = duplex(64 * 1024);
    let (mut client_write, server_read) = duplex(64 * 1024);

    let state = Arc::new(tokio::sync::RwLock::new(ServerState::with_workspace_root(
        root.clone(),
    )));
    let (service, socket) = create_service_with_state(state);

    tokio::spawn(async move {
        Server::new(server_read, &mut server_write, socket)
            .serve(service)
            .await;
    });

    let mut client_read = client_read;

    // 1. Initialize
    let root_uri = Url::from_directory_path(&root).unwrap();
    let init_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "capabilities": {},
            "rootUri": root_uri.to_string()
        }
    })
    .to_string();

    client_write
        .write_all(&format_lsp_message(&init_req))
        .await
        .unwrap();

    // Read init response
    loop {
        let msg = read_lsp_message(&mut client_read).await.unwrap();
        if msg.get("id").and_then(|v| v.as_i64()) == Some(1) {
            break;
        }
    }

    // 2. Initialized notification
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

    // Allow background scan to complete
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 3. Open violating file
    let user_uri = Url::from_file_path(&domain_path).unwrap();
    let violating_text = "import { Database } from '../infra/db';\nexport class UserService {}\n";
    let did_open = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": user_uri.to_string(),
                "languageId": "typescript",
                "version": 1,
                "text": violating_text
            }
        }
    })
    .to_string();

    client_write
        .write_all(&format_lsp_message(&did_open))
        .await
        .unwrap();

    // Read publishDiagnostics notification for version 1
    let diag_notif = read_lsp_diagnostics(&mut client_read, user_uri.as_str(), Some(1))
        .await
        .unwrap();

    assert_eq!(
        diag_notif["params"]["uri"].as_str().unwrap(),
        user_uri.as_str()
    );
    let diagnostics = diag_notif["params"]["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["source"], "archon");
    assert_eq!(diagnostics[0]["code"], "archon(no-infra-in-domain)");
    assert_eq!(diagnostics[0]["severity"], 1); // Error = 1

    // 4. Change file to clean version
    let clean_text = "export class UserService {}\n";
    let did_change = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {
                "uri": user_uri.to_string(),
                "version": 2
            },
            "contentChanges": [
                {
                    "text": clean_text
                }
            ]
        }
    })
    .to_string();

    client_write
        .write_all(&format_lsp_message(&did_change))
        .await
        .unwrap();

    // Read publishDiagnostics notification for version 2
    let clean_diag_notif = read_lsp_diagnostics(&mut client_read, user_uri.as_str(), Some(2))
        .await
        .unwrap();

    assert_eq!(
        clean_diag_notif["params"]["uri"].as_str().unwrap(),
        user_uri.as_str()
    );
    let clean_diagnostics = clean_diag_notif["params"]["diagnostics"]
        .as_array()
        .unwrap();
    assert_eq!(
        clean_diagnostics.len(),
        0,
        "Diagnostics must be cleared in publishDiagnostics notification"
    );
}
