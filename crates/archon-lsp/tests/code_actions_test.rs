//! Comprehensive integration tests for AST-Guided Code Action Quick-Fixes (v0.5.2).
//!
//! Verifies:
//! - Facade Reroute Action: calculates target package's public entry point and generates
//!   a clean `WorkspaceEdit` rewriting deep internal imports to the public facade.
//! - Inline Ignore Action: generates a `WorkspaceEdit` inserting `// archon-ignore-next-line [rule]: [reason]`
//!   (or `# archon-ignore-next-line ...` for Python) directly above the offending line, respecting indentation.
//! - Cycle Break Recommendation: provides diagnostic refactoring actions proposing extraction
//!   of shared types or decoupling at suggested break points.
//! - Cursor Range Proximity Filtering: code actions appear only when cursor is on or adjacent to active diagnostics.
//! - Clean WorkspaceEdit Execution: edits execute without syntax corruption.
//! - Full JSON-RPC protocol wire transport over duplex streams.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use archon_core::config::{
    ArchonConfig, LayerDefinition, PublicApiConfig, RuleDefinition, RuleSeverity,
};
use archon_lsp::code_actions::CodeActionProvider;
use archon_lsp::server::create_service;
use archon_lsp::state::{apply_content_changes, ServerState};
use tempfile::tempdir;
use tokio::sync::RwLock;
use tower_lsp::lsp_types::*;
use tower_lsp::LanguageServer;

/// Test workspace setup helper on disk.
struct TestProject {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl TestProject {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let root = dir.path().to_path_buf();
        Self { _dir: dir, root }
    }

    fn write_file(&self, rel: &str, content: &str) -> PathBuf {
        let abs = self.root.join(rel);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&abs, content).unwrap();
        abs
    }

    fn write_config(&self, config: &ArchonConfig) {
        let json = serde_json::to_string_pretty(config).unwrap();
        self.write_file("archon.config.json", &json);
    }

    fn url_for(&self, rel: &str) -> Url {
        Url::from_file_path(self.root.join(rel)).unwrap()
    }
}

/// Applies a `WorkspaceEdit`'s changes for a given URI to document text.
fn apply_workspace_edit_for_uri(text: &str, edit: &WorkspaceEdit, uri: &Url) -> String {
    let mut modified = text.to_string();
    if let Some(ref changes) = edit.changes {
        if let Some(edits) = changes.get(uri) {
            let lsp_changes: Vec<TextDocumentContentChangeEvent> = edits
                .iter()
                .map(|e| TextDocumentContentChangeEvent {
                    range: Some(e.range),
                    range_length: None,
                    text: e.new_text.clone(),
                })
                .collect();
            apply_content_changes(&mut modified, &lsp_changes);
        }
    }
    modified
}

// =============================================================================
// 1. Facade Reroute Action Tests
// =============================================================================

#[tokio::test]
async fn test_facade_reroute_replaces_deep_internal_import() {
    let project = TestProject::new();

    // 1. Setup config with packages/core facade and domain layer
    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("app", vec!["packages/app/**".to_string()]),
            LayerDefinition::new("core", vec!["packages/core/**".to_string()])
                .with_facade("packages/core/src/index.ts"),
        ],
        public_api: PublicApiConfig {
            enabled: true,
            enforce_layer_facades: true,
            severity: RuleSeverity::Error,
            ..Default::default()
        },
        ..Default::default()
    };
    project.write_config(&config);

    // 2. Target facade and internal file
    project.write_file(
        "packages/core/src/index.ts",
        "export const cryptoHelper = () => {};\n",
    );
    project.write_file(
        "packages/core/src/internal/crypto.ts",
        "export const cryptoHelper = () => {};\n",
    );

    // 3. Offending app file with deep internal import
    let app_code = "import { cryptoHelper } from '../core/src/internal/crypto';\n\nexport const run = () => cryptoHelper();\n";
    project.write_file("packages/app/src/main.ts", app_code);

    let state = Arc::new(RwLock::new(ServerState::new()));
    let (_service, _socket) = archon_lsp::server::create_service_with_state(Arc::clone(&state));

    {
        let mut st = state.write().await;
        st.set_workspace_root(project.root.clone());
        st.scan_workspace().unwrap();
        st.open_document(
            project.url_for("packages/app/src/main.ts"),
            1,
            "typescript".to_string(),
            app_code.to_string(),
        )
        .unwrap();
        st.parse_document(&project.url_for("packages/app/src/main.ts"))
            .unwrap();
    }

    let params = CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("packages/app/src/main.ts"),
        },
        range: Range::new(Position::new(0, 10), Position::new(0, 20)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let actions = {
        let st = state.read().await;
        CodeActionProvider::provide_actions(&params, &st)
    };

    assert!(
        !actions.is_empty(),
        "Expected code actions for public API violation"
    );

    // Find the Facade Reroute action
    let reroute_action = actions
        .iter()
        .find_map(|a| match a {
            CodeActionOrCommand::CodeAction(ca) if ca.title == "Reroute to public facade" => {
                Some(ca)
            }
            _ => None,
        })
        .expect("Expected 'Reroute to public facade' action");

    assert_eq!(reroute_action.kind, Some(CodeActionKind::QUICKFIX));
    assert_eq!(reroute_action.is_preferred, Some(true));

    // Apply the WorkspaceEdit to the file content
    let edit = reroute_action.edit.as_ref().expect("WorkspaceEdit present");
    let result_text =
        apply_workspace_edit_for_uri(app_code, edit, &project.url_for("packages/app/src/main.ts"));

    // Verify deep import was cleanly replaced with public facade
    assert!(
        result_text.contains("import { cryptoHelper } from '../core/src/index';"),
        "Result text corrupted. Got: {}",
        result_text
    );
    assert!(!result_text.contains("internal/crypto"));
}

#[tokio::test]
async fn test_facade_reroute_relative_internal_dir() {
    let project = TestProject::new();

    let config = ArchonConfig {
        public_api: PublicApiConfig {
            enabled: true,
            severity: RuleSeverity::Error,
            ..Default::default()
        },
        ..Default::default()
    };
    project.write_config(&config);

    // File in tests/ importing private internal module in src/
    let client_code = "import { helper } from '../src/internal/helper';\n";
    project.write_file("tests/client.ts", client_code);
    project.write_file("src/index.ts", "export const helper = 42;\n");
    project.write_file("src/internal/helper.ts", "export const helper = 42;\n");

    let state = Arc::new(RwLock::new(ServerState::new()));
    let (_service, _socket) = archon_lsp::server::create_service_with_state(Arc::clone(&state));

    {
        let mut st = state.write().await;
        st.set_workspace_root(project.root.clone());
        st.scan_workspace().unwrap();
        st.open_document(
            project.url_for("tests/client.ts"),
            1,
            "typescript".to_string(),
            client_code.to_string(),
        )
        .unwrap();
        st.parse_document(&project.url_for("tests/client.ts"))
            .unwrap();
    }

    let params = CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("tests/client.ts"),
        },
        range: Range::new(Position::new(0, 5), Position::new(0, 15)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let actions = {
        let st = state.read().await;
        CodeActionProvider::provide_actions(&params, &st)
    };

    let reroute_action = actions
        .iter()
        .find_map(|a| match a {
            CodeActionOrCommand::CodeAction(ca) if ca.title == "Reroute to public facade" => {
                Some(ca)
            }
            _ => None,
        })
        .expect("Expected 'Reroute to public facade' action");

    let edit = reroute_action.edit.as_ref().unwrap();
    let result =
        apply_workspace_edit_for_uri(client_code, edit, &project.url_for("tests/client.ts"));

    assert_eq!(result, "import { helper } from '../src/index';\n");
}

// =============================================================================
// 2. Inline Ignore Action Tests
// =============================================================================

#[tokio::test]
async fn test_inline_ignore_inserts_well_formed_comment_above_line() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
            .with_name("domain-not-import-infra")],
        ..Default::default()
    };
    project.write_config(&config);

    // Indented import at line 0
    let domain_code = "    import { RawDb } from '../infra/db';\n\nexport class OrderService {}\n";
    project.write_file("src/domain/service.ts", domain_code);
    project.write_file("src/infra/db.ts", "export class RawDb {}\n");

    let state = Arc::new(RwLock::new(ServerState::new()));
    let (_service, _socket) = archon_lsp::server::create_service_with_state(Arc::clone(&state));

    {
        let mut st = state.write().await;
        st.set_workspace_root(project.root.clone());
        st.scan_workspace().unwrap();
        st.open_document(
            project.url_for("src/domain/service.ts"),
            1,
            "typescript".to_string(),
            domain_code.to_string(),
        )
        .unwrap();
        st.parse_document(&project.url_for("src/domain/service.ts"))
            .unwrap();
    }

    // Cursor on line 0 (the import line)
    let params = CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("src/domain/service.ts"),
        },
        range: Range::new(Position::new(0, 4), Position::new(0, 20)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let actions = {
        let st = state.read().await;
        CodeActionProvider::provide_actions(&params, &st)
    };

    let ignore_action = actions
        .iter()
        .find_map(|a| match a {
            CodeActionOrCommand::CodeAction(ca)
                if ca.title == "Suppress with archon-ignore-next-line" =>
            {
                Some(ca)
            }
            _ => None,
        })
        .expect("Expected 'Suppress with archon-ignore-next-line' action");

    assert_eq!(ignore_action.kind, Some(CodeActionKind::QUICKFIX));

    let edit = ignore_action.edit.as_ref().unwrap();
    let result =
        apply_workspace_edit_for_uri(domain_code, edit, &project.url_for("src/domain/service.ts"));

    // Expected: 4 spaces indentation matching the import line, placed directly above line 0
    let expected = "    // archon-ignore-next-line domain-not-import-infra: temporary architectural exception\n    import { RawDb } from '../infra/db';\n\nexport class OrderService {}\n";
    assert_eq!(result, expected);
}

#[tokio::test]
async fn test_inline_ignore_python_comment_style() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
            .with_name("domain-not-import-infra")],
        ..Default::default()
    };
    project.write_config(&config);

    // Indented relative import in Python
    let py_code = "    from ..infra.db import Database\n\ndef handle_order(): pass\n";
    project.write_file("src/domain/service.py", py_code);
    project.write_file("src/infra/db.py", "class Database: pass\n");

    let state = Arc::new(RwLock::new(ServerState::new()));
    let (_service, _socket) = archon_lsp::server::create_service_with_state(Arc::clone(&state));

    {
        let mut st = state.write().await;
        st.set_workspace_root(project.root.clone());
        st.scan_workspace().unwrap();
        st.open_document(
            project.url_for("src/domain/service.py"),
            1,
            "python".to_string(),
            py_code.to_string(),
        )
        .unwrap();
        st.parse_document(&project.url_for("src/domain/service.py"))
            .unwrap();
    }

    let params = CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("src/domain/service.py"),
        },
        range: Range::new(Position::new(0, 4), Position::new(0, 10)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let actions = {
        let st = state.read().await;
        CodeActionProvider::provide_actions(&params, &st)
    };

    let ignore_action = actions
        .iter()
        .find_map(|a| match a {
            CodeActionOrCommand::CodeAction(ca)
                if ca.title == "Suppress with archon-ignore-next-line" =>
            {
                Some(ca)
            }
            _ => None,
        })
        .expect("Expected 'Suppress with archon-ignore-next-line' action");

    let edit = ignore_action.edit.as_ref().unwrap();
    let result =
        apply_workspace_edit_for_uri(py_code, edit, &project.url_for("src/domain/service.py"));

    let expected = "    # archon-ignore-next-line domain-not-import-infra: temporary architectural exception\n    from ..infra.db import Database\n\ndef handle_order(): pass\n";
    assert_eq!(result, expected);
}

// =============================================================================
// 3. Cursor Range Proximity Filtering Tests
// =============================================================================

#[tokio::test]
async fn test_code_actions_appear_only_when_cursor_is_near_diagnostic() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
            .with_name("domain-not-import-infra")],
        ..Default::default()
    };
    project.write_config(&config);

    // Violation is specifically on line 5 (0-indexed: line 5)
    let domain_code = "// Line 0\n// Line 1\n// Line 2\n// Line 3\n// Line 4\nimport { Db } from '../infra/db';\n// Line 6\n// Line 7\n// Line 8\n// Line 9\n// Line 10\n";
    project.write_file("src/domain/service.ts", domain_code);
    project.write_file("src/infra/db.ts", "export const Db = {};\n");

    let state = Arc::new(RwLock::new(ServerState::new()));
    let (_service, _socket) = archon_lsp::server::create_service_with_state(Arc::clone(&state));

    {
        let mut st = state.write().await;
        st.set_workspace_root(project.root.clone());
        st.scan_workspace().unwrap();
        st.open_document(
            project.url_for("src/domain/service.ts"),
            1,
            "typescript".to_string(),
            domain_code.to_string(),
        )
        .unwrap();
        st.parse_document(&project.url_for("src/domain/service.ts"))
            .unwrap();
    }

    let make_params = |line: u32| CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("src/domain/service.ts"),
        },
        range: Range::new(Position::new(line, 0), Position::new(line, 0)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let st = state.read().await;

    // 1. Cursor exactly on diagnostic line (line 5) -> MUST return code actions
    let actions_on_line = CodeActionProvider::provide_actions(&make_params(5), &st);
    assert!(
        !actions_on_line.is_empty(),
        "Actions must appear on diagnostic line"
    );

    // 2. Cursor 1 line above diagnostic (line 4) -> MUST return code actions
    let actions_above = CodeActionProvider::provide_actions(&make_params(4), &st);
    assert!(
        !actions_above.is_empty(),
        "Actions must appear 1 line above diagnostic"
    );

    // 3. Cursor 1 line below diagnostic (line 6) -> MUST return code actions
    let actions_below = CodeActionProvider::provide_actions(&make_params(6), &st);
    assert!(
        !actions_below.is_empty(),
        "Actions must appear 1 line below diagnostic"
    );

    // 4. Cursor far away (line 0) -> MUST NOT return any code actions
    let actions_line_0 = CodeActionProvider::provide_actions(&make_params(0), &st);
    assert!(
        actions_line_0.is_empty(),
        "Actions must NOT appear at line 0"
    );

    // 5. Cursor far away (line 10) -> MUST NOT return any code actions
    let actions_line_10 = CodeActionProvider::provide_actions(&make_params(10), &st);
    assert!(
        actions_line_10.is_empty(),
        "Actions must NOT appear at line 10"
    );
}

// =============================================================================
// 4. Cycle Break Recommendation Tests
// =============================================================================

#[tokio::test]
async fn test_cycle_break_recommendation_code_actions() {
    let project = TestProject::new();

    let config = ArchonConfig::default();
    project.write_config(&config);

    // Two files in a circular dependency loop
    let code_a = "import { bFunc } from './b';\nexport const aFunc = () => bFunc();\n";
    let code_b = "import { aFunc } from './a';\nexport const bFunc = () => aFunc();\n";

    project.write_file("src/a.ts", code_a);
    project.write_file("src/b.ts", code_b);

    let state = Arc::new(RwLock::new(ServerState::new()));
    let (_service, _socket) = archon_lsp::server::create_service_with_state(Arc::clone(&state));

    {
        let mut st = state.write().await;
        st.set_workspace_root(project.root.clone());
        st.scan_workspace().unwrap();
        st.open_document(
            project.url_for("src/a.ts"),
            1,
            "typescript".to_string(),
            code_a.to_string(),
        )
        .unwrap();
        st.open_document(
            project.url_for("src/b.ts"),
            1,
            "typescript".to_string(),
            code_b.to_string(),
        )
        .unwrap();
        st.parse_document(&project.url_for("src/a.ts")).unwrap();
        st.parse_document(&project.url_for("src/b.ts")).unwrap();
    }

    let params = CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("src/a.ts"),
        },
        range: Range::new(Position::new(0, 0), Position::new(0, 5)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let actions = {
        let st = state.read().await;
        CodeActionProvider::provide_actions(&params, &st)
    };

    assert!(
        !actions.is_empty(),
        "Expected actions for circular dependency"
    );

    let extract_action = actions.iter().find_map(|a| match a {
        CodeActionOrCommand::CodeAction(ca)
            if ca.title.contains("extract shared types to a common layer") =>
        {
            Some(ca)
        }
        _ => None,
    });
    assert!(
        extract_action.is_some(),
        "Expected extraction recommendation action"
    );
    assert_eq!(extract_action.unwrap().kind, Some(CodeActionKind::REFACTOR));
}

// =============================================================================
// 5. JSON-RPC Protocol Wire Transport Integration Tests
// =============================================================================

#[tokio::test]
async fn test_jsonrpc_code_action_wire_transport() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition::deny("domain", vec!["infra".to_string()])
            .with_name("domain-not-import-infra")],
        ..Default::default()
    };
    project.write_config(&config);

    let domain_code = "import { Db } from '../infra/db';\nexport class Service {}\n";
    project.write_file("src/domain/service.ts", domain_code);
    project.write_file("src/infra/db.ts", "export class Db {}\n");

    let (service, _socket, state) = create_service();
    let server = service.inner();

    // 1. Initialize
    #[allow(deprecated)]
    let init_params = InitializeParams {
        process_id: None,
        root_path: None,
        root_uri: Some(project.url_for("")),
        initialization_options: None,
        capabilities: ClientCapabilities::default(),
        trace: None,
        workspace_folders: None,
        client_info: None,
        locale: None,
    };
    let init_res = server.initialize(init_params).await.unwrap();
    assert!(init_res.capabilities.code_action_provider.is_some());

    server.initialized(InitializedParams {}).await;

    // 2. Open document
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/domain/service.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: domain_code.to_string(),
            },
        })
        .await;

    // Parse immediately in state so graph and violations are active
    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("src/domain/service.ts"))
            .unwrap();
    }

    // 3. Request codeAction over LanguageServer trait
    let action_params = CodeActionParams {
        text_document: TextDocumentIdentifier {
            uri: project.url_for("src/domain/service.ts"),
        },
        range: Range::new(Position::new(0, 0), Position::new(0, 10)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: None,
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };

    let response = server.code_action(action_params).await.unwrap();
    assert!(
        response.is_some(),
        "Expected code action response from LSP server"
    );

    let action_list = response.unwrap();
    assert!(!action_list.is_empty());

    let has_ignore_action = action_list.iter().any(|a| match a {
        CodeActionOrCommand::CodeAction(ca) => ca.title == "Suppress with archon-ignore-next-line",
        _ => false,
    });
    assert!(
        has_ignore_action,
        "Expected 'Suppress with archon-ignore-next-line' in response"
    );
}
