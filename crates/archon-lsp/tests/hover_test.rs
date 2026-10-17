//! Comprehensive integration tests for LSP Hover Telemetry & Layer Dependency Inspection (v0.5.3).
//!
//! Verifies:
//! - Hovering over an import displays layer classification (source/target), permission status,
//!   a clean Markdown table of layer permissions, and target module incoming/outgoing dependency counts.
//! - Hovering over a forbidden import displays `❌ Forbidden` status with the violating rule name.
//! - Hovering over an exported symbol (function, class, struct, interface) computes real-time downstream
//!   blast-radius metrics (direct callers, transitive callers, impacted tests, affected files).
//! - Hovering on unknown cursor positions (whitespace, comments, numbers, blank lines) returns `None`.
//! - Tooltip Markdown conforms to GitHub Flavored Markdown (GFM) table and Kinetic Obsidian styling.
//! - Sub-5ms hover query performance from in-memory graph cache.
//! - Full JSON-RPC protocol wire transport over duplex streams via `LanguageServer::hover`.
//! - Polyglot support across TypeScript, Python, Rust, and Go.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use archon_core::config::{ArchonConfig, LayerDefinition, RuleDefinition, RuleMode, RuleSeverity};
use archon_lsp::hover::HoverProvider;
use archon_lsp::server::create_service;
use tempfile::tempdir;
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

// =============================================================================
// 1. Hover on Allowed Import
// =============================================================================

#[tokio::test]
async fn test_hover_on_allowed_import() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("services", vec!["src/services/**".to_string()])
                .with_allowed_dependencies(vec!["domain".to_string()]),
            LayerDefinition::new("controllers", vec!["src/controllers/**".to_string()])
                .with_allowed_dependencies(vec!["services".to_string()]),
        ],
        rules: vec![RuleDefinition {
            name: Some("no-controllers-from-services".to_string()),
            from: "services".to_string(),
            to: Some("controllers".to_string()),
            mode: Some(RuleMode::Deny),
            deny: vec!["controllers".to_string()],
            allow: Vec::new(),
            severity: RuleSeverity::Error,
            message: None,
        }],
        ..Default::default()
    };
    project.write_config(&config);

    let user_ts = "export class User {}\n";
    let service_ts = "import { User } from '../domain/user';\n\nexport class UserService {}\n";
    let controller_ts = "import { UserService } from '../services/user_service';\n";

    project.write_file("src/domain/user.ts", user_ts);
    project.write_file("src/services/user_service.ts", service_ts);
    project.write_file("src/controllers/user_controller.ts", controller_ts);

    let (service, _socket, state) = create_service();
    let server = service.inner();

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
    server.initialize(init_params).await.unwrap();
    server.initialized(InitializedParams {}).await;

    // Open and parse documents
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/domain/user.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: user_ts.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/services/user_service.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: service_ts.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/controllers/user_controller.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: controller_ts.to_string(),
            },
        })
        .await;

    // Immediately parse to populate graph
    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("src/domain/user.ts"))
            .unwrap();
        st.parse_document(&project.url_for("src/services/user_service.ts"))
            .unwrap();
        st.parse_document(&project.url_for("src/controllers/user_controller.ts"))
            .unwrap();
    }

    // Hover over import specifier '../domain/user' on line 0 (char 25)
    let hover_params = HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: project.url_for("src/services/user_service.ts"),
            },
            position: Position::new(0, 25),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
    };

    let hover_res = server.hover(hover_params).await.unwrap();
    assert!(
        hover_res.is_some(),
        "Expected hover tooltip on allowed import"
    );

    let hover = hover_res.unwrap();
    let markup = match hover.contents {
        HoverContents::Markup(m) => m.value,
        _ => panic!("Expected MarkupContent in HoverContents"),
    };

    // Assert layer classification
    assert!(markup.contains("### ⬡ Layer Dependency: `../domain/user`"));
    assert!(markup.contains("- **Source Layer:** `services`"));
    assert!(markup.contains("- **Target Layer:** `domain`"));
    assert!(markup.contains("- **Permission Status:** ✅ **Allowed**"));

    // Assert target module telemetry
    assert!(markup.contains("#### Target Module Telemetry"));
    assert!(markup.contains("- **Incoming Dependents:**"));
    assert!(markup.contains("- **Outgoing Dependencies:**"));

    // Assert layer permissions table
    assert!(markup.contains("#### Layer Permissions (`services`)"));
    assert!(markup.contains("| Target Layer | Permission | Rule / Condition |"));
    assert!(markup.contains("| `domain` ◄ | ✅ Allowed |"));
    assert!(markup.contains("| `controllers` | ❌ Forbidden |"));
}

// =============================================================================
// 2. Hover on Forbidden Import
// =============================================================================

#[tokio::test]
async fn test_hover_on_forbidden_import() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("infra", vec!["src/infra/**".to_string()]),
        ],
        rules: vec![RuleDefinition {
            name: Some("no-domain-to-infra".to_string()),
            from: "domain".to_string(),
            to: Some("infra".to_string()),
            mode: Some(RuleMode::Deny),
            deny: vec!["infra".to_string()],
            allow: Vec::new(),
            severity: RuleSeverity::Error,
            message: Some("Domain layer must not depend directly on infrastructure".to_string()),
        }],
        ..Default::default()
    };
    project.write_config(&config);

    let infra_ts = "export class Database {}\n";
    let domain_ts = "import { Database } from '../infra/db';\n\nexport class User {}\n";

    project.write_file("src/infra/db.ts", infra_ts);
    project.write_file("src/domain/user.ts", domain_ts);

    let (service, _socket, state) = create_service();
    let server = service.inner();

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
    server.initialize(init_params).await.unwrap();
    server.initialized(InitializedParams {}).await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/infra/db.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: infra_ts.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/domain/user.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: domain_ts.to_string(),
            },
        })
        .await;

    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("src/infra/db.ts"))
            .unwrap();
        st.parse_document(&project.url_for("src/domain/user.ts"))
            .unwrap();
    }

    // Hover over '../infra/db' in domain/user.ts (line 0, col 28)
    let hover_params = HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: project.url_for("src/domain/user.ts"),
            },
            position: Position::new(0, 28),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
    };

    let hover_res = server.hover(hover_params).await.unwrap();
    assert!(hover_res.is_some());

    let hover = hover_res.unwrap();
    let markup = match hover.contents {
        HoverContents::Markup(m) => m.value,
        _ => panic!("Expected MarkupContent"),
    };

    assert!(markup.contains("### ⬡ Layer Dependency: `../infra/db`"));
    assert!(markup.contains("- **Source Layer:** `domain`"));
    assert!(markup.contains("- **Target Layer:** `infra`"));
    assert!(markup.contains(
        "- **Permission Status:** ❌ **Forbidden** (violates rule `no-domain-to-infra`)"
    ));
    assert!(markup.contains("| `infra` ◄ | ❌ Forbidden | `no-domain-to-infra` |"));
}

// =============================================================================
// 3. Hover on Exported Symbol with Blast-Radius Telemetry
// =============================================================================

#[tokio::test]
async fn test_hover_on_exported_symbol_blast_radius() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("services", vec!["src/services/**".to_string()]),
            LayerDefinition::new("tests", vec!["tests/**".to_string()]),
        ],
        ..Default::default()
    };
    project.write_config(&config);

    let user_code = r#"/**
 * Core User domain entity representing registered accounts.
 */
export class User {
    id: string = "";
}
"#;
    let service_code =
        "import { User } from '../domain/user';\nexport class UserService { user = new User(); }\n";
    let test_code = "import { User } from '../src/domain/user';\nexport function testUser() {}\n";

    project.write_file("src/domain/user.ts", user_code);
    project.write_file("src/services/user_service.ts", service_code);
    project.write_file("tests/user_test.ts", test_code);

    let (service, _socket, state) = create_service();
    let server = service.inner();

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
    server.initialize(init_params).await.unwrap();
    server.initialized(InitializedParams {}).await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/domain/user.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: user_code.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/services/user_service.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: service_code.to_string(),
            },
        })
        .await;

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("tests/user_test.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: test_code.to_string(),
            },
        })
        .await;

    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("src/domain/user.ts"))
            .unwrap();
        st.parse_document(&project.url_for("src/services/user_service.ts"))
            .unwrap();
        st.parse_document(&project.url_for("tests/user_test.ts"))
            .unwrap();
    }

    // Hover on 'User' declaration in src/domain/user.ts (line 3, char 14)
    let hover_params = HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: project.url_for("src/domain/user.ts"),
            },
            position: Position::new(3, 14),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
    };

    let hover_res = server.hover(hover_params).await.unwrap();
    assert!(
        hover_res.is_some(),
        "Expected hover tooltip on exported class User"
    );

    let hover = hover_res.unwrap();
    let markup = match hover.contents {
        HoverContents::Markup(m) => m.value,
        _ => panic!("Expected MarkupContent"),
    };

    // Assert symbol metadata and doc comment
    assert!(markup.contains("### ⬡ Symbol Blast Radius: `User` (`Class`)"));
    assert!(markup.contains("- **Layer:** `domain`"));
    assert!(markup.contains("- **Visibility:** `public (exported)`"));
    assert!(markup.contains("> Core User domain entity representing registered accounts."));

    // Assert blast radius metrics
    assert!(markup.contains("#### Downstream Blast Radius Telemetry"));
    assert!(markup.contains("- **Direct Callers:** `2`"));
    assert!(markup.contains("- **Impacted Test Suites:** `1`"));
    assert!(markup.contains("- **Total Affected Files:** `2`"));
}

// =============================================================================
// 4. Hover on Unknown Position Returns None
// =============================================================================

#[tokio::test]
async fn test_hover_unknown_cursor_position_returns_none() {
    let project = TestProject::new();
    let sample_code = "export class Foo {}\n\n// comment\n\nconst x = 42;\n";
    project.write_file("src/foo.ts", sample_code);

    let (service, _socket, state) = create_service();
    let server = service.inner();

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
    server.initialize(init_params).await.unwrap();

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/foo.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: sample_code.to_string(),
            },
        })
        .await;

    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("src/foo.ts")).unwrap();
    }

    // 1. Hover on blank line (line 1, col 0)
    let hover_blank = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: project.url_for("src/foo.ts"),
                },
                position: Position::new(1, 0),
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(hover_blank.is_none(), "Expected None for blank line");

    // 2. Hover on pure comment (line 2, col 5)
    let hover_comment = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: project.url_for("src/foo.ts"),
                },
                position: Position::new(2, 5),
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(hover_comment.is_none(), "Expected None for comment");

    // 3. Hover on number literal '42' (line 4, col 11)
    let hover_number = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: project.url_for("src/foo.ts"),
                },
                position: Position::new(4, 11),
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(hover_number.is_none(), "Expected None for number literal");
}

// =============================================================================
// 5. Sub-5ms Performance Verification
// =============================================================================

#[tokio::test]
async fn test_hover_sub_5ms_performance() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("services", vec!["src/services/**".to_string()]),
        ],
        ..Default::default()
    };
    project.write_config(&config);

    let doc_content = r#"import { User } from '../domain/user';

export class OrderService {
    processOrder(): void {}
}
"#;
    project.write_file("src/domain/user.ts", "export class User {}\n");
    project.write_file("src/services/order_service.ts", doc_content);

    let (service, _socket, state) = create_service();
    let server = service.inner();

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
    server.initialize(init_params).await.unwrap();

    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("src/services/order_service.ts"),
                language_id: "typescript".to_string(),
                version: 1,
                text: doc_content.to_string(),
            },
        })
        .await;

    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("src/services/order_service.ts"))
            .unwrap();
    }

    let iterations = 100;
    let hover_params = HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: project.url_for("src/services/order_service.ts"),
            },
            position: Position::new(0, 24), // On '../domain/user'
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
    };

    // Warm-up query
    let _ = server.hover(hover_params.clone()).await.unwrap();

    let start = Instant::now();
    for _ in 0..iterations {
        let res = server.hover(hover_params.clone()).await.unwrap();
        assert!(res.is_some());
    }
    let total_elapsed = start.elapsed();
    let avg_per_query = total_elapsed / iterations as u32;

    println!(
        "Hover sub-5ms performance test: total={:?}, avg={:?} across {} queries",
        total_elapsed, avg_per_query, iterations
    );

    // Definition of Done: Hover queries respond in sub-5ms
    assert!(
        avg_per_query.as_millis() < 5,
        "Hover query took too long: {:?} (must be < 5ms)",
        avg_per_query
    );
}

// =============================================================================
// 6. Polyglot Hover Tests: Python, Rust, Go
// =============================================================================

#[tokio::test]
async fn test_hover_polyglot_python_rust_go() {
    let project = TestProject::new();

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["**/domain/**".to_string()]),
            LayerDefinition::new("services", vec!["**/services/**".to_string()]),
        ],
        ..Default::default()
    };
    project.write_config(&config);

    // 1. Python test
    let py_code = "from domain.user import User\n\nclass DataProcessor:\n    pass\n";
    project.write_file("domain/user.py", "class User:\n    pass\n");
    project.write_file("services/processor.py", py_code);

    // 2. Rust test
    let rs_code = "use domain::user::User;\n\npub struct OrderEngine;\n";
    project.write_file("domain/user.rs", "pub struct User;\n");
    project.write_file("services/engine.rs", rs_code);

    // 3. Go test
    let go_code = "package services\n\nimport \"domain/user\"\n\ntype OrderManager struct {}\n";
    project.write_file("domain/user/user.go", "package user\ntype User struct {}\n");
    project.write_file("services/manager.go", go_code);

    let (service, _socket, state) = create_service();
    let server = service.inner();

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
    server.initialize(init_params).await.unwrap();

    // Open Python file
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("services/processor.py"),
                language_id: "python".to_string(),
                version: 1,
                text: py_code.to_string(),
            },
        })
        .await;

    // Open Rust file
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("services/engine.rs"),
                language_id: "rust".to_string(),
                version: 1,
                text: rs_code.to_string(),
            },
        })
        .await;

    // Open Go file
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: project.url_for("services/manager.go"),
                language_id: "go".to_string(),
                version: 1,
                text: go_code.to_string(),
            },
        })
        .await;

    {
        let mut st = state.write().await;
        st.parse_document(&project.url_for("services/processor.py"))
            .unwrap();
        st.parse_document(&project.url_for("services/engine.rs"))
            .unwrap();
        st.parse_document(&project.url_for("services/manager.go"))
            .unwrap();
    }

    // Python hover on import
    let py_hover = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: project.url_for("services/processor.py"),
                },
                position: Position::new(0, 8), // on domain.user
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(py_hover.is_some(), "Expected hover on Python import");
    let py_markup = match py_hover.unwrap().contents {
        HoverContents::Markup(m) => m.value,
        _ => panic!(),
    };
    assert!(py_markup.contains("### ⬡ Layer Dependency: `domain.user`"));

    // Rust hover on symbol
    let rs_hover = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: project.url_for("services/engine.rs"),
                },
                position: Position::new(2, 12), // on OrderEngine
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(
        rs_hover.is_some(),
        "Expected hover on Rust struct OrderEngine"
    );
    let rs_markup = match rs_hover.unwrap().contents {
        HoverContents::Markup(m) => m.value,
        _ => panic!(),
    };
    assert!(rs_markup.contains("### ⬡ Symbol Blast Radius: `OrderEngine` (`Struct`)"));

    // Go hover on struct
    let go_hover = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: project.url_for("services/manager.go"),
                },
                position: Position::new(4, 6), // on OrderManager
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(
        go_hover.is_some(),
        "Expected hover on Go struct OrderManager"
    );
    let go_markup = match go_hover.unwrap().contents {
        HoverContents::Markup(m) => m.value,
        _ => panic!(),
    };
    assert!(go_markup.contains("### ⬡ Symbol Blast Radius: `OrderManager` (`Struct`)"));
}

// =============================================================================
// 7. Direct HoverProvider::provide_for_buffer API Test
// =============================================================================

#[test]
fn test_hover_provider_direct_buffer() {
    use archon_core::graph::CodeGraph;
    use archon_core::rules::RuleEngine;
    use std::path::Path;

    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("services", vec!["src/services/**".to_string()]),
        ],
        ..Default::default()
    };
    let engine = RuleEngine::new(config.clone()).unwrap();
    let graph = CodeGraph::new();

    let doc = "import { User } from '../domain/user';\n\nexport class Service {}\n";

    // Hover on import line
    let hover_import = HoverProvider::provide_for_buffer(
        Position::new(0, 24),
        doc,
        "src/services/service.ts",
        Path::new("src/services/service.ts"),
        "typescript",
        &graph,
        Some(&config),
        Some(&engine),
        None,
    );
    assert!(hover_import.is_some());

    // Hover on symbol line
    let hover_symbol = HoverProvider::provide_for_buffer(
        Position::new(2, 14),
        doc,
        "src/services/service.ts",
        Path::new("src/services/service.ts"),
        "typescript",
        &graph,
        Some(&config),
        Some(&engine),
        None,
    );
    assert!(hover_symbol.is_some());
}

// =============================================================================
// 8. End-to-End JSON-RPC Wire Transport Test
// =============================================================================

fn format_lsp_message(content: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{}", content.len(), content).into_bytes()
}

async fn read_lsp_response<R: tokio::io::AsyncReadExt + Unpin>(
    reader: &mut R,
    expected_id: i64,
) -> anyhow::Result<serde_json::Value> {
    loop {
        let mut header_buf = Vec::new();
        let mut byte = [0u8; 1];

        while !header_buf.ends_with(b"\r\n\r\n") {
            reader.read_exact(&mut byte).await?;
            header_buf.push(byte[0]);
        }

        let header_str = String::from_utf8_lossy(&header_buf);
        let mut content_length = 0;
        for line in header_str.lines() {
            if let Some(len_str) = line.strip_prefix("Content-Length: ") {
                content_length = len_str.trim().parse::<usize>()?;
            }
        }

        let mut body_buf = vec![0u8; content_length];
        reader.read_exact(&mut body_buf).await?;

        let val: serde_json::Value = serde_json::from_slice(&body_buf)?;
        if val.get("id").and_then(|id| id.as_i64()) == Some(expected_id) {
            return Ok(val);
        }
    }
}

#[tokio::test]
async fn test_hover_json_rpc_wire_transport() {
    use std::time::Duration;
    use tokio::io::AsyncWriteExt;

    let project = TestProject::new();
    let config = ArchonConfig {
        layers: vec![
            LayerDefinition::new("domain", vec!["src/domain/**".to_string()]),
            LayerDefinition::new("services", vec!["src/services/**".to_string()]),
        ],
        ..Default::default()
    };
    project.write_config(&config);

    let doc = "import { User } from '../domain/user';\n\nexport class Service {}\n";
    project.write_file("src/domain/user.ts", "export class User {}\n");
    project.write_file("src/services/service.ts", doc);

    let (client_read, server_write) = tokio::io::duplex(64 * 1024);
    let (server_read, client_write) = tokio::io::duplex(64 * 1024);

    let (service, socket, state) = create_service();
    let server_task = tokio::spawn(async move {
        tower_lsp::Server::new(server_read, server_write, socket)
            .serve(service)
            .await;
    });

    let mut client_read = client_read;
    let mut client_write = client_write;

    // 1. Send initialize request
    let init_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "rootUri": project.url_for(""),
            "capabilities": {}
        }
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&init_req))
        .await
        .unwrap();

    let init_resp = read_lsp_response(&mut client_read, 1).await.unwrap();
    assert_eq!(init_resp["id"], 1);
    assert!(
        init_resp["result"]["capabilities"]["hoverProvider"].is_boolean()
            || init_resp["result"]["capabilities"]["hoverProvider"].is_object()
    );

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
    let doc_uri = project.url_for("src/services/service.ts").to_string();
    let did_open = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": doc_uri,
                "languageId": "typescript",
                "version": 1,
                "text": doc
            }
        }
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&did_open))
        .await
        .unwrap();

    // Give server moment to ingest didOpen and parse
    tokio::time::sleep(Duration::from_millis(30)).await;

    // Parse immediately so graph is indexed
    {
        let mut st = state.write().await;
        let u = project.url_for("src/services/service.ts");
        let _ = st.parse_document(&u);
    }

    // 4. Send textDocument/hover request
    let hover_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "textDocument/hover",
        "params": {
            "textDocument": {
                "uri": doc_uri
            },
            "position": {
                "line": 0,
                "character": 24
            }
        }
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&hover_req))
        .await
        .unwrap();

    let hover_resp = read_lsp_response(&mut client_read, 2).await.unwrap();
    assert_eq!(hover_resp["id"], 2);
    let hover_result = &hover_resp["result"];
    assert!(!hover_result.is_null());
    let contents = &hover_result["contents"];
    let val_str = contents["value"].as_str().unwrap();
    assert!(val_str.contains("Layer Dependency: `../domain/user`"));

    // 5. Send shutdown and exit
    let shutdown_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "shutdown",
        "params": null
    })
    .to_string();
    client_write
        .write_all(&format_lsp_message(&shutdown_req))
        .await
        .unwrap();
    let _ = read_lsp_response(&mut client_read, 3).await.unwrap();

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

    drop(client_write);
    let _ = tokio::time::timeout(Duration::from_millis(500), server_task).await;
}
