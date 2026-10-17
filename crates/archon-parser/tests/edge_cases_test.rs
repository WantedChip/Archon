//! Regression test suite for syntax error recovery, partial AST entities, and language edge cases (v0.9.1).
//!
//! Verifies:
//! - 0 panics or crashes when parsing 1,000+ malformed/incomplete syntax snippets.
//! - Tree-Sitter error nodes caught gracefully, yielding valid partial AST entities for intact code regions.
//! - TypeScript import/export edge cases:
//!   - `export { x as y } from './internal'`
//!   - `import type { A, B }`
//!   - `import Default, { type Spec } from './mod'` (splitting type-only vs runtime import edges)
//!   - Mixed named imports with inline `type` specifiers.
//! - Python import edge cases:
//!   - Conditional imports under `sys.version_info`
//!   - Conditional imports under `if TYPE_CHECKING`
//!   - Wildcard imports (`from module import *`)
//!   - Lazy imports inside function bodies and class methods
//! - Go import edge cases:
//!   - Blank imports (`_ "net/http/pprof"`)
//!   - Dot imports (`. "github.com/onsi/ginkgo"`)
//!   - Grouped imports with mixed aliased, blank, and dot packages

use archon_core::types::entity::Visibility;
use archon_core::types::relation::DependencyKind;
use archon_parser::error::{safe_byte_slice, ErrorRecoveryMode};
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};

// =============================================================================
// 1. 1,000+ Malformed & Incomplete Syntax Snippets (Zero Panics / Crashes)
// =============================================================================

#[test]
fn test_1000_malformed_incomplete_syntax_snippets_zero_panics() {
    let ts_parser = TypeScriptParser::new();
    let py_parser = PythonParser::new();
    let go_parser = GoParser::new();
    let rs_parser = RustParser::new();

    let ts_base = r#"
        import React, { useState, useEffect } from 'react';
        export interface Config {
            id: string;
            retries: number;
        }
        export class EngineService {
            private active: boolean = false;
            public start(opts: Config): boolean {
                return true;
            }
        }
        export const VERSION = "1.0.0";
    "#;

    let py_base = r#"
        import os
        import sys
        from typing import List, Optional

        class DataWorker:
            """Worker processing dataset streams."""
            def __init__(self, name: str) -> None:
                self.name = name

            def process(self, items: List[str]) -> int:
                return len(items)

        def run_pipeline() -> bool:
            return True
    "#;

    let go_base = r#"
        package pipeline

        import (
            "context"
            "fmt"
            _ "net/http/pprof"
        )

        type PipelineConfig struct {
            Workers int
        }

        type Runner interface {
            Run(ctx context.Context) error
        }

        func Execute(cfg PipelineConfig) error {
            return nil
        }
    "#;

    let rs_base = r#"
        use std::collections::HashMap;
        use std::sync::Arc;

        pub trait TaskHandler {
            fn handle(&self, id: u64) -> Result<(), String>;
        }

        pub struct Dispatcher {
            workers: usize,
        }

        impl Dispatcher {
            pub fn new(workers: usize) -> Self {
                Self { workers }
            }
        }
    "#;

    let mut total_snippets_tested = 0;

    // Phase 1: Progressive character-by-character truncations (simulating typing mid-stream)
    // 300+ snippets per language
    for len in 1..=ts_base.len().min(350) {
        let snippet = &ts_base[..len];
        let res = ts_parser.parse("src/typing.ts", snippet);
        assert!(
            res.is_ok(),
            "TS parse should not panic on truncation at len {}",
            len
        );
        total_snippets_tested += 1;
    }

    for len in 1..=py_base.len().min(350) {
        let snippet = &py_base[..len];
        let res = py_parser.parse("src/typing.py", snippet);
        assert!(
            res.is_ok(),
            "Python parse should not panic on truncation at len {}",
            len
        );
        total_snippets_tested += 1;
    }

    for len in 1..=go_base.len().min(350) {
        let snippet = &go_base[..len];
        let res = go_parser.parse("src/typing.go", snippet);
        assert!(
            res.is_ok(),
            "Go parse should not panic on truncation at len {}",
            len
        );
        total_snippets_tested += 1;
    }

    for len in 1..=rs_base.len().min(350) {
        let snippet = &rs_base[..len];
        let res = rs_parser.parse("src/typing.rs", snippet);
        assert!(
            res.is_ok(),
            "Rust parse should not panic on truncation at len {}",
            len
        );
        total_snippets_tested += 1;
    }

    // Phase 2: Malformed syntax injections, unclosed delimiters, and dangling tokens
    let malformed_fragments = [
        "",
        "   \n\t  ",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        "({[<",
        "import",
        "import {",
        "import { a,",
        "import from",
        "import { a as }",
        "import type",
        "export",
        "export {",
        "export class",
        "export function",
        "export const",
        "class",
        "class {",
        "function",
        "function (",
        "function foo(",
        "function foo(a: , b",
        "const",
        "let x =",
        "type",
        "interface",
        "interface Foo extends",
        "enum",
        "/* unclosed comment",
        "/** unclosed doc comment",
        "'unclosed single quote",
        "\"unclosed double quote",
        "`unclosed template string ${",
        "def",
        "def (",
        "def foo(",
        "def foo(a, :",
        "from",
        "from . import",
        "from .. import * as",
        "import sys, os,",
        "\"\"\" unclosed python triple quote",
        "''' unclosed single triple quote",
        "package",
        "package 123",
        "func",
        "func (",
        "func (r *",
        "func (r *Receiver) (",
        "type Struct struct {",
        "type Iface interface {",
        "import ( \"fmt\"",
        "fn",
        "fn ()",
        "pub fn",
        "struct",
        "pub struct {",
        "impl",
        "impl for",
        "trait",
        "pub trait {",
        "use",
        "use std::",
        "use std::{",
        "use std::{collections::*,",
        "pub use crate::",
        // Multi-byte Unicode and emoji malformations
        "const 🦀 = ;",
        "let emoji = '🚀\n;",
        "// Unicode comment with unclosed string 'こんにちは",
        "fn test_unicode_🚀() { let x = \"hello; }",
        // Null bytes and escape sequences
        "const x = \"\0\0\0\"; function",
        "import { \0 } from './mod';",
    ];

    for fragment in &malformed_fragments {
        let _ = ts_parser.parse("src/malformed.ts", fragment);
        let _ = py_parser.parse("src/malformed.py", fragment);
        let _ = go_parser.parse("src/malformed.go", fragment);
        let _ = rs_parser.parse("src/malformed.rs", fragment);
        total_snippets_tested += 4;
    }

    // Phase 3: Injected mutations into valid base snippets
    let mutation_insertions = [
        " { {{{ ",
        " } }}} ",
        " function (broken { ",
        " def invalid( : ",
        " func (r *Broken ( ",
        " fn broken( <T ",
        " ,,, ;;; ::: ",
        " import { from \"\" ",
        " '\"` ",
    ];

    for mutation in &mutation_insertions {
        let mutated_ts = format!(
            "{}\n{}\n{}",
            &ts_base[..ts_base.len() / 2],
            mutation,
            &ts_base[ts_base.len() / 2..]
        );
        let mutated_py = format!(
            "{}\n{}\n{}",
            &py_base[..py_base.len() / 2],
            mutation,
            &py_base[py_base.len() / 2..]
        );
        let mutated_go = format!(
            "{}\n{}\n{}",
            &go_base[..go_base.len() / 2],
            mutation,
            &go_base[go_base.len() / 2..]
        );
        let mutated_rs = format!(
            "{}\n{}\n{}",
            &rs_base[..rs_base.len() / 2],
            mutation,
            &rs_base[rs_base.len() / 2..]
        );

        let _ = ts_parser.parse("src/mutated.ts", &mutated_ts);
        let _ = py_parser.parse("src/mutated.py", &mutated_py);
        let _ = go_parser.parse("src/mutated.go", &mutated_go);
        let _ = rs_parser.parse("src/mutated.rs", &mutated_rs);
        total_snippets_tested += 4;
    }

    assert!(
        total_snippets_tested >= 1000,
        "Expected at least 1,000 malformed/incomplete syntax snippets tested without panics, tested: {}",
        total_snippets_tested
    );
}

// =============================================================================
// 2. Syntax Error Recovery & Intact Partial AST Entity Extraction
// =============================================================================

#[test]
fn test_typescript_error_recovery_and_partial_entity_extraction() {
    let parser = TypeScriptParser::new();
    let source = r#"
        import { Config } from './config';

        export class UserProfile {
            public id: string = "user-1";
        }

        // Half-written broken function signature during typing
        export function brokenFunction(a: , b: number) {
            return;
        }

        export interface SessionToken {
            token: string;
            expiry: number;
        }

        // Dangling / incomplete statement
        const x = ;

        export const SYSTEM_FLAG = true;
    "#;

    let result = parser
        .parse("src/recovery.ts", source)
        .expect("Parsing should succeed with diagnostics");

    assert!(
        result.has_errors(),
        "Diagnostics must report syntax errors for broken nodes"
    );
    assert!(
        !result.diagnostics.is_empty(),
        "Must contain recorded parser diagnostics"
    );

    // Intact entities before, between, and after error nodes must be preserved
    let entity_names: Vec<&str> = result.entities.iter().map(|e| e.name.as_str()).collect();
    assert!(
        entity_names.contains(&"UserProfile"),
        "UserProfile class must be extracted despite syntax errors"
    );
    assert!(
        entity_names.contains(&"SessionToken"),
        "SessionToken interface must be extracted despite syntax errors"
    );
    assert!(
        entity_names.contains(&"SYSTEM_FLAG"),
        "SYSTEM_FLAG constant must be extracted despite syntax errors"
    );

    // Valid dependency before broken function must be retained
    assert!(result.dependencies.iter().any(|d| d.target == "./config"));
}

#[test]
fn test_python_error_recovery_and_partial_entity_extraction() {
    let parser = PythonParser::new();
    let source = r#"
        from models.account import Account

        class BaseManager:
            """Intact base manager."""
            def get_name(self) -> str:
                return "base"

        # Half-written function with syntax error
        def incomplete_routine(x, :
            return

        class SecurityPolicy:
            """Intact second class."""
            enabled: bool = True

        # Dangling broken statement
        for in range(10:

        def valid_fallback() -> bool:
            return True
    "#;

    let result = parser
        .parse("src/recovery.py", source)
        .expect("Parsing should succeed with diagnostics");

    assert!(
        result.has_errors(),
        "Must detect syntax errors in Python source"
    );
    let names: Vec<&str> = result.entities.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"BaseManager"),
        "BaseManager must be recovered"
    );
    assert!(
        names.contains(&"SecurityPolicy"),
        "SecurityPolicy must be recovered"
    );
    assert!(
        names.contains(&"valid_fallback"),
        "valid_fallback must be recovered"
    );
    assert!(result
        .dependencies
        .iter()
        .any(|d| d.target == "models.account"));
}

#[test]
fn test_go_error_recovery_and_partial_entity_extraction() {
    let parser = GoParser::new();
    let source = r#"
        package service

        import "context"

        type AuthService struct {
            Secret string
        }

        // Broken function syntax during typing with syntax error
        func (a *AuthService) Verify(x int,, y) {
            return
        }

        type TokenStore interface {
            Get(key string) string
        }

        func ValidRunner() bool {
            return true
        }
    "#;

    let result = parser
        .parse("src/recovery.go", source)
        .expect("Go parsing succeeds with diagnostics");
    assert!(result.has_errors(), "Must record Go syntax errors");
    let names: Vec<&str> = result.entities.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"AuthService"),
        "AuthService struct must be recovered"
    );
    assert!(
        names.contains(&"TokenStore"),
        "TokenStore interface must be recovered"
    );
    assert!(
        names.contains(&"ValidRunner"),
        "ValidRunner func must be recovered"
    );
    assert!(result.dependencies.iter().any(|d| d.target == "context"));
}

#[test]
fn test_rust_error_recovery_and_partial_entity_extraction() {
    let parser = RustParser::new();
    let source = r#"
        use std::sync::Arc;

        pub struct GoodStruct {
            pub id: u64,
        }

        // Broken function signature with syntax error
        pub fn broken_routine(a: usize, ) {
            let x = ;
        }

        pub trait ValidTrait {
            fn run(&self);
        }

        pub const MAX_RETRIES: u32 = 5;
    "#;

    let result = parser
        .parse("src/recovery.rs", source)
        .expect("Rust parsing succeeds with diagnostics");
    assert!(result.has_errors(), "Must record Rust syntax errors");
    let names: Vec<&str> = result.entities.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"GoodStruct"),
        "GoodStruct must be recovered"
    );
    assert!(
        names.contains(&"ValidTrait"),
        "ValidTrait must be recovered"
    );
    assert!(
        names.contains(&"MAX_RETRIES"),
        "MAX_RETRIES must be recovered"
    );
    assert!(result
        .dependencies
        .iter()
        .any(|d| d.target == "std::sync::Arc"));
}

// =============================================================================
// 3. TypeScript Import Edge Cases
// =============================================================================

#[test]
fn test_typescript_default_and_type_import_splitting() {
    let parser = TypeScriptParser::new();
    let source = r#"
        // Default import combined with inline type import
        import DefaultService, { type ServiceSpec, type Options } from './service';

        // Named runtime imports combined with inline type imports
        import { helperFn, type HelperType } from './helpers';

        // Pure type-only import
        import type { GlobalConfig, AppMode } from './config';

        // Pure runtime default and namespace imports
        import DefaultReact from 'react';
        import * as PathUtils from './path-utils';

        // Side-effect only import
        import './theme.css';
    "#;

    let result = parser
        .parse("src/imports.ts", source)
        .expect("TS parse succeeds");

    // 1. Check './service' dependency split:
    // Should have exactly TWO dependencies targeting './service':
    // - One RuntimeImport with symbols ["DefaultService"]
    // - One TypeOnlyImport with symbols ["ServiceSpec", "Options"]
    let service_deps: Vec<_> = result
        .dependencies
        .iter()
        .filter(|d| d.target == "./service")
        .collect();
    assert_eq!(
        service_deps.len(),
        2,
        "Expected './service' import to split into runtime and type-only edges"
    );

    let runtime_service = service_deps
        .iter()
        .find(|d| d.kind == DependencyKind::RuntimeImport)
        .expect("Runtime import found");
    assert_eq!(runtime_service.symbols, vec!["DefaultService"]);
    assert!(runtime_service.is_runtime());
    assert!(!runtime_service.is_type_only());

    let type_service = service_deps
        .iter()
        .find(|d| d.kind == DependencyKind::TypeOnlyImport)
        .expect("Type-only import found");
    assert_eq!(type_service.symbols, vec!["ServiceSpec", "Options"]);
    assert!(type_service.is_type_only());
    assert!(!type_service.is_runtime());

    // 2. Check './helpers' dependency split:
    let helper_deps: Vec<_> = result
        .dependencies
        .iter()
        .filter(|d| d.target == "./helpers")
        .collect();
    assert_eq!(
        helper_deps.len(),
        2,
        "Expected './helpers' to split into runtime and type-only edges"
    );

    let runtime_helper = helper_deps
        .iter()
        .find(|d| d.kind == DependencyKind::RuntimeImport)
        .expect("Runtime helper found");
    assert_eq!(runtime_helper.symbols, vec!["helperFn"]);

    let type_helper = helper_deps
        .iter()
        .find(|d| d.kind == DependencyKind::TypeOnlyImport)
        .expect("Type helper found");
    assert_eq!(type_helper.symbols, vec!["HelperType"]);

    // 3. Pure type-only import
    let config_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./config")
        .expect("Config import found");
    assert_eq!(config_dep.kind, DependencyKind::TypeOnlyImport);
    assert_eq!(config_dep.symbols, vec!["GlobalConfig", "AppMode"]);

    // 4. Pure runtime default & namespace
    let react_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "react")
        .expect("React found");
    assert_eq!(react_dep.kind, DependencyKind::RuntimeImport);
    assert_eq!(react_dep.symbols, vec!["DefaultReact"]);

    let path_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./path-utils")
        .expect("Path found");
    assert_eq!(path_dep.kind, DependencyKind::RuntimeImport);

    // 5. Side-effect import
    let theme_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./theme.css")
        .expect("Theme found");
    assert_eq!(theme_dep.kind, DependencyKind::RuntimeImport);
    assert!(theme_dep.symbols.is_empty());
}

#[test]
fn test_typescript_aliased_reexports_and_barrel_edges() {
    let parser = TypeScriptParser::new();
    let source = r#"
        // Aliased re-export: export { x as y } from './internal'
        export { internalMethod as publicMethod, CoreEngine as Engine } from './internal';

        // Re-export mixed runtime and type
        export { executeAction, type ActionPayload } from './actions';

        // Type-only re-export
        export type { UserSession, UserRole } from './session';

        // Wildcard barrel re-exports
        export * from './sub-module';
        export * as subNamespace from './sub-namespace';

        // Local aliased export (no 'from')
        function localHelper() {}
        export { localHelper as helperApi };
    "#;

    let result = parser
        .parse("src/index.ts", source)
        .expect("TS barrel parse succeeds");

    // 1. Aliased re-export from './internal'
    let internal_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./internal")
        .expect("Internal re-export found");
    assert!(internal_dep.is_reexport);
    assert_eq!(internal_dep.kind, DependencyKind::RuntimeImport);
    assert!(internal_dep.symbols.contains(&"internalMethod".to_string()));
    assert!(internal_dep.symbols.contains(&"CoreEngine".to_string()));

    // 2. Mixed re-export from './actions' split into runtime and type
    let action_deps: Vec<_> = result
        .dependencies
        .iter()
        .filter(|d| d.target == "./actions")
        .collect();
    assert_eq!(
        action_deps.len(),
        2,
        "Expected './actions' re-export to split into runtime and type-only"
    );

    let action_runtime = action_deps
        .iter()
        .find(|d| d.kind == DependencyKind::RuntimeImport)
        .expect("Action runtime found");
    assert!(action_runtime.is_reexport);
    assert_eq!(action_runtime.symbols, vec!["executeAction"]);

    let action_type = action_deps
        .iter()
        .find(|d| d.kind == DependencyKind::TypeOnlyImport)
        .expect("Action type found");
    assert!(action_type.is_reexport);
    assert_eq!(action_type.symbols, vec!["ActionPayload"]);

    // 3. Type-only re-export from './session'
    let session_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./session")
        .expect("Session re-export found");
    assert!(session_dep.is_reexport);
    assert_eq!(session_dep.kind, DependencyKind::TypeOnlyImport);
    assert_eq!(session_dep.symbols, vec!["UserSession", "UserRole"]);

    // 4. Wildcard re-exports
    let sub_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./sub-module")
        .expect("Sub-module found");
    assert!(sub_dep.is_reexport);
    assert_eq!(sub_dep.symbols, vec!["*"]);

    // 5. Local aliased export visibility reconciliation
    let helper_func = result
        .entities
        .iter()
        .find(|e| e.name == "localHelper")
        .expect("localHelper found");
    assert_eq!(helper_func.visibility, Visibility::Public);
}

// =============================================================================
// 4. Python Import Edge Cases
// =============================================================================

#[test]
fn test_python_conditional_wildcard_and_lazy_imports() {
    let parser = PythonParser::new();
    let source = r#"
        import sys
        from typing import TYPE_CHECKING

        # Conditional import under sys.version_info
        if sys.version_info >= (3, 10):
            from typing import TypeAlias
            import standard_mod
        else:
            from typing_extensions import TypeAlias
            import backport_mod

        # Conditional import under if TYPE_CHECKING
        if TYPE_CHECKING:
            import heavy_service
            from internal.protocol import ProtocolSpec
        else:
            import stub_service

        # Wildcard import
        from math_kernel import *

        # Lazy imports inside function bodies
        def lazy_loader() -> int:
            import json
            from storage.database import ConnectionPool
            pool = ConnectionPool()
            return 42

        class WorkerNode:
            """Worker node with lazy method imports."""
            def execute(self) -> None:
                import requests
                from network.client import HttpClient
                client = HttpClient()
    "#;

    let result = parser
        .parse("src/edge_cases.py", source)
        .expect("Python parse succeeds");

    // 1. sys.version_info branches (both branches should be extracted as RuntimeImport)
    let version_deps: Vec<_> = result
        .dependencies
        .iter()
        .filter(|d| {
            matches!(
                d.target.as_str(),
                "typing" | "standard_mod" | "typing_extensions" | "backport_mod"
            )
        })
        .collect();
    assert_eq!(
        version_deps.len(),
        5,
        "All branches under sys.version_info and top-level typing must be extracted"
    );
    for dep in &version_deps {
        assert_eq!(dep.kind, DependencyKind::RuntimeImport);
    }

    // 2. if TYPE_CHECKING branches
    let heavy_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "heavy_service")
        .expect("heavy_service found");
    assert_eq!(heavy_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(heavy_dep.is_type_only());

    let proto_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "internal.protocol")
        .expect("protocol found");
    assert_eq!(proto_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(proto_dep.is_type_only());

    let stub_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "stub_service")
        .expect("stub_service found");
    assert_eq!(stub_dep.kind, DependencyKind::RuntimeImport);
    assert!(stub_dep.is_runtime());

    // 3. Wildcard import
    let wildcard_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math_kernel")
        .expect("wildcard found");
    assert_eq!(wildcard_dep.symbols, vec!["*"]);

    // 4. Lazy imports in function body
    let json_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "json")
        .expect("lazy json found");
    assert_eq!(json_dep.kind, DependencyKind::RuntimeImport);

    let pool_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "storage.database")
        .expect("lazy pool found");
    assert_eq!(pool_dep.kind, DependencyKind::RuntimeImport);
    assert!(pool_dep.symbols.contains(&"ConnectionPool".to_string()));

    // 5. Lazy imports in class method
    let requests_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "requests")
        .expect("lazy requests found");
    assert_eq!(requests_dep.kind, DependencyKind::RuntimeImport);

    let client_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "network.client")
        .expect("lazy client found");
    assert_eq!(client_dep.kind, DependencyKind::RuntimeImport);
    assert!(client_dep.symbols.contains(&"HttpClient".to_string()));
}

// =============================================================================
// 5. Go Import Edge Cases: Blank, Dot & Grouped Imports
// =============================================================================

#[test]
fn test_go_blank_dot_and_aliased_imports() {
    let parser = GoParser::new();
    let source = r#"
        package main

        // Single blank import
        import _ "net/http/pprof"

        // Single dot import
        import . "github.com/onsi/ginkgo"

        // Grouped imports with mixed blank, dot, aliased, and standard paths
        import (
            _ "image/png"
            . "github.com/onsi/gomega"
            rand "math/rand"
            "fmt"
        )

        func main() {
            fmt.Println("Running")
        }
    "#;

    let result = parser
        .parse("src/main.go", source)
        .expect("Go parse succeeds");

    // 1. Single blank import
    let pprof_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "net/http/pprof")
        .expect("pprof found");
    assert_eq!(pprof_dep.kind, DependencyKind::RuntimeImport);
    assert_eq!(pprof_dep.symbols, vec!["_"]);

    // 2. Single dot import
    let ginkgo_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "github.com/onsi/ginkgo")
        .expect("ginkgo found");
    assert_eq!(ginkgo_dep.kind, DependencyKind::RuntimeImport);
    assert_eq!(ginkgo_dep.symbols, vec!["."]);

    // 3. Grouped blank import
    let png_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "image/png")
        .expect("png found");
    assert_eq!(png_dep.symbols, vec!["_"]);

    // 4. Grouped dot import
    let gomega_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "github.com/onsi/gomega")
        .expect("gomega found");
    assert_eq!(gomega_dep.symbols, vec!["."]);

    // 5. Aliased import
    let rand_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math/rand")
        .expect("rand found");
    assert_eq!(rand_dep.symbols, vec!["rand"]);

    // 6. Standard import
    let fmt_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "fmt")
        .expect("fmt found");
    assert_eq!(fmt_dep.symbols, vec!["fmt"]);
}

// =============================================================================
// 6. Error Recovery Utilities Unit Tests
// =============================================================================

#[test]
fn test_safe_byte_slice_and_error_recovery_mode() {
    let source = "Hello, 世界! 🦀 Rocket";

    // Valid slice
    assert_eq!(safe_byte_slice(source, 0, 5), "Hello");

    // Slice ending inside multi-byte character (世 is 3 bytes)
    // Byte offset 7 is start of 世 (bytes 7..10)
    // Slicing 7..8 would normally panic on &source[7..8], but safe_byte_slice rounds to char boundaries!
    let sliced = safe_byte_slice(source, 7, 8);
    assert_eq!(sliced, "世");

    // Slicing out of bounds
    assert_eq!(safe_byte_slice(source, 0, 1000), source);
    assert_eq!(safe_byte_slice("", 0, 5), "");

    // Inverted bounds
    assert_eq!(safe_byte_slice(source, 5, 0), "Hello");

    // Default error recovery mode
    assert_eq!(ErrorRecoveryMode::default(), ErrorRecoveryMode::Permissive);
}
