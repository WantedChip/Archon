//! Comprehensive integration tests for Archon polyglot path resolution adapters.
//!
//! Validates TypeScript path aliases and barrel files, Python dotted and relative imports,
//! Go module paths and replace directives, Rust crate/super/mod and multi-crate workspace
//! resolutions, and the ResolverFactory across synthetic fixture workspaces.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use archon_parser::resolver::{
    GoResolver, PathResolver, PythonResolver, ResolvedTarget, ResolverError, ResolverFactory,
    RustResolver, TypeScriptResolver,
};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(1);

/// RAII helper for creating isolated temporary fixture directories on disk.
struct TestFixture {
    path: PathBuf,
}

impl TestFixture {
    fn new(prefix: &str) -> Self {
        let counter = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir_name = format!("archon_test_{}_{}_{}", prefix, timestamp, counter);
        let path = std::env::temp_dir().join(dir_name);
        fs::create_dir_all(&path).expect("Failed to create temporary fixture directory");
        Self { path }
    }

    fn write_file(&self, rel_path: &str, content: &str) -> PathBuf {
        let file_path = self.path.join(rel_path);
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent).expect("Failed to create parent directory for file");
        }
        fs::write(&file_path, content).expect("Failed to write fixture file");
        file_path
    }

    fn root(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

// ============================================================================
// TypeScript Resolution Tests
// ============================================================================

#[test]
fn test_typescript_path_alias_and_barrel_resolution() {
    let fixture = TestFixture::new("ts_alias");

    // Write tsconfig.json with comments and aliases
    fixture.write_file(
        "tsconfig.json",
        r#"{
            // Compiler Options for testing
            "compilerOptions": {
                "baseUrl": ".",
                "paths": {
                    "@core/*": ["src/core/*"],
                    "@components/*": ["src/components/*"],
                    "@shared": ["src/shared/index.ts"],
                },
            },
        }"#,
    );

    // Create target source files
    let auth_file = fixture.write_file("src/core/auth/index.ts", "export const auth = true;");
    let token_file = fixture.write_file("src/core/auth/token.ts", "export const token = 'xyz';");
    let button_file = fixture.write_file(
        "src/components/Button/index.tsx",
        "export const Button = () => null;",
    );
    let modal_file = fixture.write_file(
        "src/components/Modal.tsx",
        "export const Modal = () => null;",
    );
    let shared_file = fixture.write_file("src/shared/index.ts", "export const shared = 1;");
    let app_file = fixture.write_file("src/app.ts", "import { auth } from '@core/auth';");

    let resolver = TypeScriptResolver::new(fixture.root());

    // 1. Wildcard alias to barrel file (@core/auth -> src/core/auth/index.ts)
    let res = resolver
        .resolve(&app_file, "@core/auth")
        .expect("Failed to resolve @core/auth");
    assert_eq!(res.as_file(), Some(auth_file.as_path()));
    assert!(!res.is_external());

    // 2. Wildcard alias to direct file (@core/auth/token -> src/core/auth/token.ts)
    let res = resolver
        .resolve(&app_file, "@core/auth/token")
        .expect("Failed to resolve token");
    assert_eq!(res.as_file(), Some(token_file.as_path()));

    // 3. Wildcard alias to TSX barrel (@components/Button -> src/components/Button/index.tsx)
    let res = resolver
        .resolve(&app_file, "@components/Button")
        .expect("Failed to resolve Button");
    assert_eq!(res.as_file(), Some(button_file.as_path()));

    // 4. Wildcard alias to direct TSX file (@components/Modal -> src/components/Modal.tsx)
    let res = resolver
        .resolve(&app_file, "@components/Modal")
        .expect("Failed to resolve Modal");
    assert_eq!(res.as_file(), Some(modal_file.as_path()));

    // 5. Exact path alias (@shared -> src/shared/index.ts)
    let res = resolver
        .resolve(&app_file, "@shared")
        .expect("Failed to resolve @shared");
    assert_eq!(res.as_file(), Some(shared_file.as_path()));
}

#[test]
fn test_typescript_relative_imports_and_esm_extension_mapping() {
    let fixture = TestFixture::new("ts_relative");

    let helper_file = fixture.write_file("src/utils/helper.ts", "export const help = () => {};");
    let barrel_file = fixture.write_file("src/utils/index.ts", "export * from './helper';");
    let service_file = fixture.write_file("src/services/api.ts", "export const api = {};");
    let client_file = fixture.write_file("src/services/client.ts", "import './api';");

    let resolver = TypeScriptResolver::new(fixture.root());

    // 1. Same-directory relative import (./api -> src/services/api.ts)
    let res = resolver
        .resolve(&client_file, "./api")
        .expect("Failed to resolve ./api");
    assert_eq!(res.as_file(), Some(service_file.as_path()));

    // 2. Parent-directory relative import (../utils/helper -> src/utils/helper.ts)
    let res = resolver
        .resolve(&client_file, "../utils/helper")
        .expect("Failed to resolve helper");
    assert_eq!(res.as_file(), Some(helper_file.as_path()));

    // 3. Relative import resolving to barrel (../utils -> src/utils/index.ts)
    let res = resolver
        .resolve(&client_file, "../utils")
        .expect("Failed to resolve ../utils");
    assert_eq!(res.as_file(), Some(barrel_file.as_path()));

    // 4. ESM extension mapping (./api.js -> src/services/api.ts)
    let res = resolver
        .resolve(&client_file, "./api.js")
        .expect("Failed to resolve ./api.js");
    assert_eq!(res.as_file(), Some(service_file.as_path()));

    // 5. Missing relative import returns NotFound error
    let err = resolver.resolve(&client_file, "./nonexistent").unwrap_err();
    assert!(matches!(err, ResolverError::NotFound { .. }));
}

#[test]
fn test_typescript_external_dependencies_and_node_modules() {
    let fixture = TestFixture::new("ts_external");

    let app_file = fixture.write_file("src/index.ts", "import react from 'react';");
    let resolver = TypeScriptResolver::new(fixture.root());

    // 1. Standard npm package ('react')
    let res = resolver
        .resolve(&app_file, "react")
        .expect("Failed to resolve react");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("react".to_string()));

    // 2. Scoped npm package ('@types/node')
    let res = resolver
        .resolve(&app_file, "@types/node")
        .expect("Failed to resolve @types/node");
    assert!(res.is_external());
    assert_eq!(
        res.target,
        ResolvedTarget::External("@types/node".to_string())
    );
}

// ============================================================================
// Python Resolution Tests
// ============================================================================

#[test]
fn test_python_src_layout_and_dotted_module_resolution() {
    let fixture = TestFixture::new("py_src");

    // Create pyproject.toml
    fixture.write_file(
        "pyproject.toml",
        r#"[tool.setuptools.packages.find]
where = ["src"]
"#,
    );

    // Create src/ layout files
    let user_file = fixture.write_file("src/app/services/user.py", "def get_user(): pass");
    let service_init = fixture.write_file("src/app/services/__init__.py", "# services package");
    let models_init = fixture.write_file("src/app/models/__init__.py", "# models package");
    let account_file = fixture.write_file("src/app/models/account.py", "class Account: pass");
    let entry_file = fixture.write_file("src/main.py", "from app.services.user import get_user");

    let resolver = PythonResolver::new(fixture.root());

    // 1. Dotted import to exact .py file (app.services.user -> src/app/services/user.py)
    let res = resolver
        .resolve(&entry_file, "app.services.user")
        .expect("Failed to resolve app.services.user");
    assert_eq!(res.as_file(), Some(user_file.as_path()));
    assert!(!res.is_external());

    // 2. Dotted import with symbol suffix fallback (app.services.user.get_user -> src/app/services/user.py)
    let res = resolver
        .resolve(&entry_file, "app.services.user.get_user")
        .expect("Failed to resolve get_user");
    assert_eq!(res.as_file(), Some(user_file.as_path()));

    // 3. Dotted import to package __init__.py (app.models -> src/app/models/__init__.py)
    let res = resolver
        .resolve(&entry_file, "app.models")
        .expect("Failed to resolve app.models");
    assert_eq!(res.as_file(), Some(models_init.as_path()));

    // 4. Dotted import to submodule (app.models.account -> src/app/models/account.py)
    let res = resolver
        .resolve(&entry_file, "app.models.account")
        .expect("Failed to resolve account");
    assert_eq!(res.as_file(), Some(account_file.as_path()));

    // 5. Package services __init__.py
    let res = resolver
        .resolve(&entry_file, "app.services")
        .expect("Failed to resolve services");
    assert_eq!(res.as_file(), Some(service_init.as_path()));
}

#[test]
fn test_python_relative_imports_and_typing_stubs() {
    let fixture = TestFixture::new("py_rel");

    let base_file = fixture.write_file("src/app/services/base.py", "# base service");
    let user_file = fixture.write_file("src/app/services/user.py", "from .base import Base");
    let models_init = fixture.write_file("src/app/models/__init__.py", "# models package");
    let account_stub = fixture.write_file("src/app/models/account.pyi", "class Account: ...");

    let resolver = PythonResolver::new(fixture.root());

    // 1. Sibling relative import (.base from user.py -> src/app/services/base.py)
    let res = resolver
        .resolve(&user_file, ".base")
        .expect("Failed to resolve .base");
    assert_eq!(res.as_file(), Some(base_file.as_path()));

    // 2. Parent relative import to package (__init__.py) (..models from user.py -> src/app/models/__init__.py)
    let res = resolver
        .resolve(&user_file, "..models")
        .expect("Failed to resolve ..models");
    assert_eq!(res.as_file(), Some(models_init.as_path()));

    // 3. Parent relative import to typing stub (.pyi) (..models.account -> src/app/models/account.pyi)
    let res = resolver
        .resolve(&user_file, "..models.account")
        .expect("Failed to resolve account.pyi");
    assert_eq!(res.as_file(), Some(account_stub.as_path()));

    // 4. Non-existent relative import returns NotFound
    let err = resolver.resolve(&user_file, "..nonexistent").unwrap_err();
    assert!(matches!(err, ResolverError::NotFound { .. }));
}

#[test]
fn test_python_stdlib_and_external_packages() {
    let fixture = TestFixture::new("py_ext");
    let entry_file = fixture.write_file("main.py", "import sys, requests");

    let resolver = PythonResolver::new(fixture.root());

    // 1. Standard library module ('sys')
    let res = resolver
        .resolve(&entry_file, "sys")
        .expect("Failed to resolve sys");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("sys".to_string()));

    // 2. Sub-module in standard library ('os.path')
    let res = resolver
        .resolve(&entry_file, "os.path")
        .expect("Failed to resolve os.path");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("os".to_string()));

    // 3. External third-party package ('requests')
    let res = resolver
        .resolve(&entry_file, "requests")
        .expect("Failed to resolve requests");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("requests".to_string()));
}

// ============================================================================
// Go Resolution Tests
// ============================================================================

#[test]
fn test_go_module_and_package_path_resolution() {
    let fixture = TestFixture::new("go_mod");

    // Write go.mod
    fixture.write_file(
        "go.mod",
        r#"module github.com/my-org/service

go 1.22
"#,
    );

    // Create package directories and files
    let auth_file = fixture.write_file("pkg/auth/auth.go", "package auth\nfunc Login() {}");
    let db_file = fixture.write_file("internal/db/db.go", "package db\nfunc Connect() {}");
    let main_file = fixture.write_file(
        "cmd/server/main.go",
        "package main\nimport \"github.com/my-org/service/pkg/auth\"",
    );

    let resolver = GoResolver::new(fixture.root());

    // 1. Internal package import (github.com/my-org/service/pkg/auth -> pkg/auth)
    let res = resolver
        .resolve(&main_file, "github.com/my-org/service/pkg/auth")
        .expect("Failed to resolve auth package");
    let expected_auth_dir = auth_file.parent().unwrap();
    assert_eq!(res.as_directory(), Some(expected_auth_dir));
    assert!(!res.is_external());

    // 2. Internal package import (github.com/my-org/service/internal/db -> internal/db)
    let res = resolver
        .resolve(&main_file, "github.com/my-org/service/internal/db")
        .expect("Failed to resolve db package");
    let expected_db_dir = db_file.parent().unwrap();
    assert_eq!(res.as_directory(), Some(expected_db_dir));

    // 3. Module root package (github.com/my-org/service)
    let res = resolver
        .resolve(&main_file, "github.com/my-org/service")
        .expect("Failed to resolve root package");
    assert_eq!(res.as_directory(), Some(fixture.root()));
}

#[test]
fn test_go_replace_directives_and_stdlib() {
    let fixture = TestFixture::new("go_replace");

    fixture.write_file(
        "go.mod",
        r#"module github.com/my-org/service

go 1.22

replace (
    example.com/legacy => ./legacy/lib
)
"#,
    );

    let legacy_file = fixture.write_file("legacy/lib/api/api.go", "package api");
    let main_file = fixture.write_file("main.go", "package main");

    let resolver = GoResolver::new(fixture.root());

    // 1. Replace directive mapping to local directory (example.com/legacy/api -> legacy/lib/api)
    let res = resolver
        .resolve(&main_file, "example.com/legacy/api")
        .expect("Failed to resolve replaced package");
    let expected_dir = legacy_file.parent().unwrap();
    assert_eq!(res.as_directory(), Some(expected_dir));

    // 2. Go standard library package ('fmt')
    let res = resolver
        .resolve(&main_file, "fmt")
        .expect("Failed to resolve fmt");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("fmt".to_string()));

    // 3. Nested Go standard library package ('net/http')
    let res = resolver
        .resolve(&main_file, "net/http")
        .expect("Failed to resolve net/http");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("net/http".to_string()));

    // 4. External third-party package ('github.com/gin-gonic/gin')
    let res = resolver
        .resolve(&main_file, "github.com/gin-gonic/gin")
        .expect("Failed to resolve gin");
    assert!(res.is_external());
    assert_eq!(
        res.target,
        ResolvedTarget::External("github.com/gin-gonic/gin".to_string())
    );
}

// ============================================================================
// Rust Resolution Tests
// ============================================================================

#[test]
fn test_rust_multi_crate_workspace_and_crate_path_resolution() {
    let fixture = TestFixture::new("rust_workspace");

    // Root virtual Cargo.toml
    fixture.write_file(
        "Cargo.toml",
        r#"[workspace]
resolver = "2"
members = [
    "crates/core",
    "crates/api",
]
"#,
    );

    // crates/core
    fixture.write_file(
        "crates/core/Cargo.toml",
        r#"[package]
name = "my-core"
version = "0.1.0"
edition = "2021"
"#,
    );
    let core_lib = fixture.write_file("crates/core/src/lib.rs", "pub mod graph;\npub mod types;");
    let core_graph = fixture.write_file("crates/core/src/graph.rs", "pub struct CodeGraph;");
    let core_span = fixture.write_file("crates/core/src/types/span.rs", "pub struct Span;");
    let _core_types_mod = fixture.write_file("crates/core/src/types/mod.rs", "pub mod span;");

    // crates/api
    fixture.write_file(
        "crates/api/Cargo.toml",
        r#"[package]
name = "my-api"
version = "0.1.0"
edition = "2021"
"#,
    );
    let api_main = fixture.write_file("crates/api/src/main.rs", "mod routes;\nmod services;");
    let api_routes = fixture.write_file("crates/api/src/routes.rs", "pub fn routes() {}");
    let api_auth = fixture.write_file("crates/api/src/services/auth.rs", "pub fn login() {}");
    let _api_services_mod = fixture.write_file("crates/api/src/services/mod.rs", "pub mod auth;");

    let resolver = RustResolver::new(fixture.root());

    // 1. Crate-relative import (crate::routes from crates/api/src/main.rs -> crates/api/src/routes.rs)
    let res = resolver
        .resolve(&api_main, "crate::routes")
        .expect("Failed to resolve crate::routes");
    assert_eq!(res.as_file(), Some(api_routes.as_path()));
    assert!(!res.is_external());

    // 2. Deep crate-relative import (crate::services::auth from crates/api/src/routes.rs -> crates/api/src/services/auth.rs)
    let res = resolver
        .resolve(&api_routes, "crate::services::auth")
        .expect("Failed to resolve crate::services::auth");
    assert_eq!(res.as_file(), Some(api_auth.as_path()));

    // 3. Inter-crate workspace member import (my_core::graph from crates/api -> crates/core/src/graph.rs)
    let res = resolver
        .resolve(&api_main, "my_core::graph::CodeGraph")
        .expect("Failed to resolve my_core::graph");
    assert_eq!(res.as_file(), Some(core_graph.as_path()));

    // 4. Inter-crate submodule member import (my_core::types::span from crates/api -> crates/core/src/types/span.rs)
    let res = resolver
        .resolve(&api_main, "my_core::types::span::Span")
        .expect("Failed to resolve my_core::types::span");
    assert_eq!(res.as_file(), Some(core_span.as_path()));

    // 5. Inter-crate root entry point (my_core -> crates/core/src/lib.rs)
    let res = resolver
        .resolve(&api_main, "my_core")
        .expect("Failed to resolve my_core root");
    assert_eq!(res.as_file(), Some(core_lib.as_path()));
}

#[test]
fn test_rust_mod_declarations_and_relative_super_navigation() {
    let fixture = TestFixture::new("rust_mod");

    fixture.write_file(
        "Cargo.toml",
        r#"[package]
name = "standalone"
version = "0.1.0"
edition = "2021"
"#,
    );

    let lib_file = fixture.write_file("src/lib.rs", "pub mod config;\npub mod auth;");
    let config_file = fixture.write_file("src/config.rs", "pub struct Config;");
    let auth_mod = fixture.write_file("src/auth/mod.rs", "pub mod jwt;\npub mod password;");
    let jwt_file = fixture.write_file("src/auth/jwt.rs", "pub fn verify() {}");
    let password_file =
        fixture.write_file("src/auth/password.rs", "use super::jwt;\npub fn hash() {}");

    let resolver = RustResolver::new(fixture.root());

    // 1. External mod declaration (mod config; from src/lib.rs -> src/config.rs)
    let res = resolver
        .resolve(&lib_file, "mod config;")
        .expect("Failed to resolve mod config");
    assert_eq!(res.as_file(), Some(config_file.as_path()));

    // 2. External mod declaration resolving to mod.rs (pub mod auth; from src/lib.rs -> src/auth/mod.rs)
    let res = resolver
        .resolve(&lib_file, "pub mod auth;")
        .expect("Failed to resolve pub mod auth");
    assert_eq!(res.as_file(), Some(auth_mod.as_path()));

    // 3. Submodule mod declaration inside directory (pub mod jwt; from src/auth/mod.rs -> src/auth/jwt.rs)
    let res = resolver
        .resolve(&auth_mod, "pub mod jwt;")
        .expect("Failed to resolve pub mod jwt");
    assert_eq!(res.as_file(), Some(jwt_file.as_path()));

    // 4. `super::...` navigation from submodule (super::jwt from src/auth/password.rs -> src/auth/jwt.rs)
    let res = resolver
        .resolve(&password_file, "super::jwt")
        .expect("Failed to resolve super::jwt");
    assert_eq!(res.as_file(), Some(jwt_file.as_path()));

    // 5. Standard library crate (std::collections::HashMap)
    let res = resolver
        .resolve(&lib_file, "std::collections::HashMap")
        .expect("Failed to resolve std");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("std".to_string()));

    // 6. External third-party crate (serde::Serialize)
    let res = resolver
        .resolve(&lib_file, "serde::Serialize")
        .expect("Failed to resolve serde");
    assert!(res.is_external());
    assert_eq!(res.target, ResolvedTarget::External("serde".to_string()));
}

// ============================================================================
// ResolverFactory Tests
// ============================================================================

#[test]
fn test_resolver_factory_creation_and_file_inference() {
    let fixture = TestFixture::new("factory");

    let ts_file = fixture.write_file("src/index.ts", "console.log(1);");
    let py_file = fixture.write_file("app.py", "print(1)");
    let go_file = fixture.write_file("main.go", "package main");
    let rs_file = fixture.write_file("src/lib.rs", "pub fn f() {}");
    let unknown_file = fixture.write_file("doc.txt", "text");

    // 1. Create resolvers explicitly by language ID
    let ts_res = ResolverFactory::create_resolver("typescript", fixture.root()).unwrap();
    assert_eq!(ts_res.language_id(), "typescript");

    let py_res = ResolverFactory::create_resolver("python", fixture.root()).unwrap();
    assert_eq!(py_res.language_id(), "python");

    let go_res = ResolverFactory::create_resolver("go", fixture.root()).unwrap();
    assert_eq!(go_res.language_id(), "go");

    let rs_res = ResolverFactory::create_resolver("rust", fixture.root()).unwrap();
    assert_eq!(rs_res.language_id(), "rust");

    // 2. Unsupported language ID
    let err = ResolverFactory::create_resolver("ruby", fixture.root()).unwrap_err();
    assert!(matches!(err, ResolverError::InvalidSpecifier(_)));

    // 3. Automatically select resolver by source file extension
    let inferred_ts = ResolverFactory::for_file(&ts_file, fixture.root()).unwrap();
    assert_eq!(inferred_ts.language_id(), "typescript");

    let inferred_py = ResolverFactory::for_file(&py_file, fixture.root()).unwrap();
    assert_eq!(inferred_py.language_id(), "python");

    let inferred_go = ResolverFactory::for_file(&go_file, fixture.root()).unwrap();
    assert_eq!(inferred_go.language_id(), "go");

    let inferred_rs = ResolverFactory::for_file(&rs_file, fixture.root()).unwrap();
    assert_eq!(inferred_rs.language_id(), "rust");

    // 4. Unsupported file extension
    let err = ResolverFactory::for_file(&unknown_file, fixture.root()).unwrap_err();
    assert!(matches!(err, ResolverError::InvalidSpecifier(_)));
}
