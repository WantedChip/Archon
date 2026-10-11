use std::path::Path;
use tree_sitter::InputEdit;

use archon_core::types::entity::{EntityKind, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_parser::{DiagnosticSeverity, LanguageParser, RustParser};

#[test]
fn test_supported_file_extensions() {
    let parser = RustParser::new();

    assert!(parser.can_parse(Path::new("src/main.rs")));
    assert!(parser.can_parse(Path::new("src/lib.RS")));
    assert!(parser.can_parse(Path::new("tests/integration_test.rs")));
    assert!(parser.can_parse(Path::new("benches/benchmark.rs")));

    assert!(!parser.can_parse(Path::new("src/index.ts")));
    assert!(!parser.can_parse(Path::new("app/main.py")));
    assert!(!parser.can_parse(Path::new("cmd/server.go")));
    assert!(!parser.can_parse(Path::new("README.md")));
    assert!(!parser.can_parse(Path::new("Cargo.toml")));
}

#[test]
fn test_single_and_reexport_use_declarations() {
    let parser = RustParser::new();
    let source = r#"
use std::collections::HashMap;
pub use std::sync::Arc;
pub(crate) use std::path::Path;
use ::std::vec::Vec;
extern crate alloc;
"#;

    let result = parser
        .parse("src/lib.rs", source)
        .expect("parsing succeeds");

    assert_eq!(result.dependencies.len(), 5);

    // Single use: `std::collections::HashMap`
    let hm_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::collections::HashMap")
        .expect("HashMap import found");
    assert_eq!(hm_dep.kind, DependencyKind::RuntimeImport);
    assert!(!hm_dep.is_reexport);
    assert!(hm_dep.symbols.contains(&"HashMap".to_string()));

    // Public re-export: `pub use std::sync::Arc`
    let arc_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::sync::Arc")
        .expect("Arc import found");
    assert_eq!(arc_dep.kind, DependencyKind::RuntimeImport);
    assert!(arc_dep.is_reexport);
    assert!(arc_dep.symbols.contains(&"Arc".to_string()));

    // Internal re-export: `pub(crate) use std::path::Path`
    let path_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::path::Path")
        .expect("Path import found");
    assert_eq!(path_dep.kind, DependencyKind::RuntimeImport);
    assert!(path_dep.is_reexport);
    assert!(path_dep.symbols.contains(&"Path".to_string()));

    // Leading `::` normalized: `use ::std::vec::Vec`
    let vec_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::vec::Vec")
        .expect("Vec import found");
    assert_eq!(vec_dep.kind, DependencyKind::RuntimeImport);
    assert!(vec_dep.symbols.contains(&"Vec".to_string()));

    // Extern crate: `extern crate alloc;`
    let alloc_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "alloc")
        .expect("alloc import found");
    assert_eq!(alloc_dep.kind, DependencyKind::RuntimeImport);
    assert!(alloc_dep.symbols.contains(&"alloc".to_string()));
}

#[test]
fn test_nested_tree_glob_alias_and_self_imports() {
    let parser = RustParser::new();
    let source = r#"
use std::io::*;
use std::path::{self, PathBuf as PB};
use crate::models::{User, auth::{Credentials, Session as UserSession}};
"#;

    let result = parser
        .parse("src/service.rs", source)
        .expect("parsing succeeds");

    assert_eq!(result.dependencies.len(), 6);

    // Glob import: `use std::io::*;`
    let glob_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::io")
        .expect("io wildcard import found");
    assert_eq!(glob_dep.kind, DependencyKind::RuntimeImport);
    assert!(glob_dep.symbols.contains(&"*".to_string()));

    // Self import: `self` in `std::path::{self, ...}`
    let self_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::path" && d.symbols.contains(&"self".to_string()))
        .expect("path self import found");
    assert_eq!(self_dep.kind, DependencyKind::RuntimeImport);

    // Aliased import: `PathBuf as PB` in `std::path::{..., PathBuf as PB}`
    let pb_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "std::path::PathBuf")
        .expect("PathBuf aliased import found");
    assert_eq!(pb_dep.kind, DependencyKind::RuntimeImport);
    assert!(pb_dep.symbols.contains(&"PB".to_string()));

    // Nested tree item 1: `crate::models::User`
    let user_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "crate::models::User")
        .expect("User import found");
    assert!(user_dep.symbols.contains(&"User".to_string()));

    // Nested tree item 2: `crate::models::auth::Credentials`
    let cred_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "crate::models::auth::Credentials")
        .expect("Credentials import found");
    assert!(cred_dep.symbols.contains(&"Credentials".to_string()));

    // Nested tree item 3: aliased `Session as UserSession` under `crate::models::auth`
    let sess_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "crate::models::auth::Session")
        .expect("Session aliased import found");
    assert!(sess_dep.symbols.contains(&"UserSession".to_string()));
}

#[test]
fn test_mod_declarations_external_and_inline() {
    let parser = RustParser::new();
    let source = r#"
/// Module documentation for config.
pub mod config;

mod internal;

pub mod services {
    pub fn start_service() {}

    mod helpers {
        fn utility() {}
    }
}
"#;

    let result = parser
        .parse("src/lib.rs", source)
        .expect("parsing succeeds");

    // Modules: config, internal, services, helpers
    let config_mod = result
        .entities
        .iter()
        .find(|e| e.name == "config")
        .expect("config module found");
    assert_eq!(config_mod.kind, EntityKind::Module);
    assert_eq!(config_mod.visibility, Visibility::Public);
    assert_eq!(config_mod.id, "src/lib.rs::config");
    assert_eq!(
        config_mod.metadata.get("inline").map(String::as_str),
        Some("false")
    );
    assert_eq!(
        config_mod.doc_comments,
        vec!["Module documentation for config."]
    );

    let internal_mod = result
        .entities
        .iter()
        .find(|e| e.name == "internal")
        .expect("internal module found");
    assert_eq!(internal_mod.kind, EntityKind::Module);
    assert_eq!(internal_mod.visibility, Visibility::Private);
    assert_eq!(internal_mod.id, "src/lib.rs::internal");

    let services_mod = result
        .entities
        .iter()
        .find(|e| e.name == "services")
        .expect("services module found");
    assert_eq!(services_mod.kind, EntityKind::Module);
    assert_eq!(services_mod.visibility, Visibility::Public);
    assert_eq!(
        services_mod.metadata.get("inline").map(String::as_str),
        Some("true")
    );

    // Functions scoped inside inline modules
    let start_fn = result
        .entities
        .iter()
        .find(|e| e.name == "start_service")
        .expect("start_service fn found");
    assert_eq!(start_fn.kind, EntityKind::Function);
    assert_eq!(start_fn.visibility, Visibility::Public);
    assert_eq!(start_fn.id, "src/lib.rs::services::start_service");

    let helpers_mod = result
        .entities
        .iter()
        .find(|e| e.name == "helpers")
        .expect("helpers module found");
    assert_eq!(helpers_mod.id, "src/lib.rs::services::helpers");

    let utility_fn = result
        .entities
        .iter()
        .find(|e| e.name == "utility")
        .expect("utility fn found");
    assert_eq!(utility_fn.id, "src/lib.rs::services::helpers::utility");
    assert_eq!(utility_fn.visibility, Visibility::Private);
}

#[test]
fn test_structs_enums_and_traits() {
    let parser = RustParser::new();
    let source = r#"
/// A user account record in the persistence layer.
#[derive(Clone, Debug, PartialEq)]
pub struct User<T: Clone> {
    pub id: u64,
    pub payload: T,
    hash: String,
}

pub enum AuthStatus {
    Authenticated,
    Pending(u32),
    Failed { reason: String },
}

pub trait Authenticator {
    fn authenticate(&self, token: &str) -> bool;
    fn default_method(&self) -> u32 {
        42
    }
}
"#;

    let result = parser
        .parse("src/models.rs", source)
        .expect("parsing succeeds");

    // Struct: User
    let user_struct = result
        .entities
        .iter()
        .find(|e| e.name == "User")
        .expect("User struct found");
    assert_eq!(user_struct.kind, EntityKind::Struct);
    assert_eq!(user_struct.visibility, Visibility::Public);
    assert_eq!(user_struct.id, "src/models.rs::User");
    assert!(user_struct
        .doc_comments
        .contains(&"A user account record in the persistence layer.".to_string()));
    assert_eq!(
        user_struct
            .metadata
            .get("type_parameters")
            .map(String::as_str),
        Some("<T: Clone>")
    );
    assert!(user_struct
        .metadata
        .get("attributes")
        .unwrap()
        .contains("derive"));

    // Enum: AuthStatus
    let status_enum = result
        .entities
        .iter()
        .find(|e| e.name == "AuthStatus")
        .expect("AuthStatus enum found");
    assert_eq!(status_enum.kind, EntityKind::Enum);
    assert_eq!(status_enum.visibility, Visibility::Public);
    let variants = status_enum.metadata.get("variants").unwrap();
    assert!(variants.contains("Authenticated"));
    assert!(variants.contains("Pending"));
    assert!(variants.contains("Failed"));

    // Trait: Authenticator
    let auth_trait = result
        .entities
        .iter()
        .find(|e| e.name == "Authenticator")
        .expect("Authenticator trait found");
    assert_eq!(auth_trait.kind, EntityKind::Interface);
    assert_eq!(auth_trait.visibility, Visibility::Public);

    // Trait methods
    let auth_fn = result
        .entities
        .iter()
        .find(|e| e.name == "authenticate")
        .expect("authenticate method found");
    assert_eq!(auth_fn.kind, EntityKind::Method);
    assert_eq!(auth_fn.visibility, Visibility::Public);
    assert_eq!(auth_fn.id, "src/models.rs::Authenticator::authenticate");
    assert_eq!(
        auth_fn.metadata.get("trait").map(String::as_str),
        Some("Authenticator")
    );

    let def_fn = result
        .entities
        .iter()
        .find(|e| e.name == "default_method")
        .expect("default_method found");
    assert_eq!(def_fn.kind, EntityKind::Method);
    assert_eq!(def_fn.id, "src/models.rs::Authenticator::default_method");
}

#[test]
fn test_inherent_impl_and_trait_impl_blocks() {
    let parser = RustParser::new();
    let source = r#"
pub struct Service<T> {
    data: T,
}

pub trait Runner {
    fn run(&self);
}

// Inherent impl block
impl<T> Service<T> {
    pub fn new(data: T) -> Self {
        Self { data }
    }

    pub(crate) fn internal_helper(&self) {}

    fn private_worker(&self) {}
}

// Trait impl block
impl<T> Runner for Service<T> {
    fn run(&self) {
        println!("running");
    }
}
"#;

    let result = parser
        .parse("src/service.rs", source)
        .expect("parsing succeeds");

    // Trait implementation relation: Service -> Runner
    let impl_dep = result
        .dependencies
        .iter()
        .find(|d| d.kind == DependencyKind::Implements)
        .expect("Implements relation found");
    assert_eq!(impl_dep.source, "src/service.rs::Service");
    assert_eq!(impl_dep.target, "Runner");
    assert!(impl_dep.symbols.contains(&"Runner".to_string()));

    // Inherent methods
    let new_method = result
        .entities
        .iter()
        .find(|e| e.name == "new")
        .expect("new method found");
    assert_eq!(new_method.kind, EntityKind::Method);
    assert_eq!(new_method.visibility, Visibility::Public);
    assert_eq!(new_method.id, "src/service.rs::Service::new");
    assert_eq!(
        new_method
            .metadata
            .get("associated_type")
            .map(String::as_str),
        Some("Service")
    );

    let helper_method = result
        .entities
        .iter()
        .find(|e| e.name == "internal_helper")
        .expect("internal_helper found");
    assert_eq!(helper_method.kind, EntityKind::Method);
    assert_eq!(helper_method.visibility, Visibility::Internal);

    let worker_method = result
        .entities
        .iter()
        .find(|e| e.name == "private_worker")
        .expect("private_worker found");
    assert_eq!(worker_method.kind, EntityKind::Method);
    assert_eq!(worker_method.visibility, Visibility::Private);

    // Trait definition method: `Runner::run`
    let trait_run = result
        .entities
        .iter()
        .find(|e| e.id == "src/service.rs::Runner::run")
        .expect("Runner::run trait method found");
    assert_eq!(trait_run.kind, EntityKind::Method);
    assert_eq!(trait_run.visibility, Visibility::Public);

    // Trait impl method: `Service::run`
    let impl_run = result
        .entities
        .iter()
        .find(|e| e.id == "src/service.rs::Service::run")
        .expect("Service::run impl method found");
    assert_eq!(impl_run.kind, EntityKind::Method);
    assert_eq!(impl_run.visibility, Visibility::Public);
    assert_eq!(
        impl_run.metadata.get("trait").map(String::as_str),
        Some("Runner")
    );
    assert_eq!(
        impl_run.metadata.get("associated_type").map(String::as_str),
        Some("Service")
    );
}

#[test]
fn test_visibility_classification_matrix() {
    let parser = RustParser::new();
    let source = r#"
pub fn public_fn() {}
pub(crate) fn crate_fn() {}
pub(super) fn super_fn() {}
pub(in crate::sub::module) fn in_path_fn() {}
pub(self) fn self_fn() {}
fn private_fn() {}
"#;

    let result = parser
        .parse("src/visibility.rs", source)
        .expect("parsing succeeds");

    let pub_fn = result
        .entities
        .iter()
        .find(|e| e.name == "public_fn")
        .unwrap();
    assert_eq!(pub_fn.visibility, Visibility::Public);
    assert!(pub_fn.visibility.is_public());

    let crate_fn = result
        .entities
        .iter()
        .find(|e| e.name == "crate_fn")
        .unwrap();
    assert_eq!(crate_fn.visibility, Visibility::Internal);
    assert!(crate_fn.visibility.is_internal());

    let super_fn = result
        .entities
        .iter()
        .find(|e| e.name == "super_fn")
        .unwrap();
    assert_eq!(super_fn.visibility, Visibility::Internal);

    let in_fn = result
        .entities
        .iter()
        .find(|e| e.name == "in_path_fn")
        .unwrap();
    assert_eq!(in_fn.visibility, Visibility::Internal);

    let self_fn = result
        .entities
        .iter()
        .find(|e| e.name == "self_fn")
        .unwrap();
    assert_eq!(self_fn.visibility, Visibility::Internal);

    let priv_fn = result
        .entities
        .iter()
        .find(|e| e.name == "private_fn")
        .unwrap();
    assert_eq!(priv_fn.visibility, Visibility::Private);
    assert!(priv_fn.visibility.is_private());

    // Unit test direct classifier methods
    assert_eq!(RustParser::classify_visibility("pub"), Visibility::Public);
    assert_eq!(
        RustParser::classify_visibility("pub(crate)"),
        Visibility::Internal
    );
    assert_eq!(
        RustParser::classify_visibility("pub(super)"),
        Visibility::Internal
    );
    assert_eq!(
        RustParser::classify_visibility("pub(in crate::a)"),
        Visibility::Internal
    );
    assert_eq!(RustParser::classify_visibility(""), Visibility::Private);
}

#[test]
fn test_doc_comments_outer_and_inner() {
    let parser = RustParser::new();
    let source = r#"
//! Inner file level doc comment line 1.
//! Inner file level doc comment line 2.
/*! Inner block comment description. */

/// Outer doc comment line 1.
/// Outer doc comment line 2.
/** Outer block doc comment. */
pub fn documented_function() {}
"#;

    let result = parser
        .parse("src/docs.rs", source)
        .expect("parsing succeeds");

    let doc_fn = result
        .entities
        .iter()
        .find(|e| e.name == "documented_function")
        .expect("documented_function found");

    assert!(doc_fn
        .doc_comments
        .contains(&"Outer doc comment line 1.".to_string()));
    assert!(doc_fn
        .doc_comments
        .contains(&"Outer doc comment line 2.".to_string()));
    assert!(doc_fn
        .doc_comments
        .contains(&"Outer block doc comment.".to_string()));

    // Verify comment cleaning helper
    assert_eq!(RustParser::clean_comment("/// Hello world"), "Hello world");
    assert_eq!(
        RustParser::clean_comment("//! Inner comment"),
        "Inner comment"
    );
    assert_eq!(RustParser::clean_comment("/** Block doc */"), "Block doc");
    assert_eq!(
        RustParser::clean_comment("/*! Inner block */"),
        "Inner block"
    );
    assert_eq!(RustParser::clean_comment("// Regular line"), "Regular line");
    assert_eq!(
        RustParser::clean_comment("/* Regular block */"),
        "Regular block"
    );
}

#[test]
fn test_type_aliases_constants_statics_and_macros() {
    let parser = RustParser::new();
    let source = r#"
pub type Result<T> = std::result::Result<T, MyError>;

pub const MAX_BUFFER_SIZE: usize = 1024 * 64;

static INSTANCE_ID: &str = "node-alpha-1";

#[macro_export]
macro_rules! my_log {
    ($msg:expr) => {
        println!("{}", $msg);
    };
}

my_log!("initializing");
"#;

    let result = parser
        .parse("src/definitions.rs", source)
        .expect("parsing succeeds");

    // Type alias
    let type_alias = result
        .entities
        .iter()
        .find(|e| e.name == "Result")
        .expect("Result type alias found");
    assert_eq!(type_alias.kind, EntityKind::Interface);
    assert_eq!(type_alias.visibility, Visibility::Public);
    assert_eq!(
        type_alias.metadata.get("type_alias").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        type_alias
            .metadata
            .get("type_parameters")
            .map(String::as_str),
        Some("<T>")
    );

    // Constant
    let const_entity = result
        .entities
        .iter()
        .find(|e| e.name == "MAX_BUFFER_SIZE")
        .expect("MAX_BUFFER_SIZE found");
    assert_eq!(const_entity.kind, EntityKind::Variable);
    assert_eq!(const_entity.visibility, Visibility::Public);
    assert_eq!(
        const_entity.metadata.get("const").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        const_entity.metadata.get("type").map(String::as_str),
        Some("usize")
    );

    // Static
    let static_entity = result
        .entities
        .iter()
        .find(|e| e.name == "INSTANCE_ID")
        .expect("INSTANCE_ID found");
    assert_eq!(static_entity.kind, EntityKind::Variable);
    assert_eq!(static_entity.visibility, Visibility::Private);
    assert_eq!(
        static_entity.metadata.get("static").map(String::as_str),
        Some("true")
    );

    // Macro definition
    let macro_entity = result
        .entities
        .iter()
        .find(|e| e.name == "my_log")
        .expect("my_log macro found");
    assert_eq!(macro_entity.kind, EntityKind::Function);
    assert_eq!(macro_entity.visibility, Visibility::Public);
    assert_eq!(
        macro_entity.metadata.get("macro_rules").map(String::as_str),
        Some("true")
    );

    // Macro invocation dependency
    let macro_call = result
        .dependencies
        .iter()
        .find(|d| d.target == "my_log")
        .expect("my_log invocation found");
    assert_eq!(macro_call.kind, DependencyKind::Call);
}

#[test]
fn test_syntax_error_resilience() {
    let parser = RustParser::new();
    // Source containing syntax errors (missing braces, incomplete tokens) alongside valid items
    let source = r#"
pub fn valid_first() -> bool {
    true
}

pub struct BrokenStruct {
    incomplete_field:
;;;
@#$ invalid tokens here

pub fn valid_second() -> u32 {
    100
}
"#;

    let result = parser
        .parse("src/broken.rs", source)
        .expect("parser should not panic or fail on malformed source");

    // Syntax diagnostics must be recorded
    assert!(result.has_errors());
    assert!(!result.diagnostics.is_empty());
    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error));

    // Valid entities before and after the syntax error are successfully recovered
    let first = result
        .entities
        .iter()
        .find(|e| e.name == "valid_first")
        .expect("valid_first recovered");
    assert_eq!(first.kind, EntityKind::Function);
    assert_eq!(first.visibility, Visibility::Public);

    let second = result
        .entities
        .iter()
        .find(|e| e.name == "valid_second")
        .expect("valid_second recovered");
    assert_eq!(second.kind, EntityKind::Function);
    assert_eq!(second.visibility, Visibility::Public);
}

#[test]
fn test_incremental_reparsing() {
    let parser = RustParser::new();
    let initial_source = "pub fn calculate() -> u32 { 10 }\n";

    let initial_result = parser
        .parse("src/calc.rs", initial_source)
        .expect("initial parse succeeds");

    assert_eq!(initial_result.entities.len(), 1);
    assert_eq!(initial_result.entities[0].name, "calculate");
    let mut tree = initial_result.tree.expect("CST tree retained");

    // Simulate an edit: replace `calculate` with `compute_result`
    let modified_source = "pub fn compute_result() -> u32 { 20 }\n";
    tree.edit(&InputEdit {
        start_byte: 7,
        old_end_byte: 16,
        new_end_byte: 21,
        start_position: tree_sitter::Point { row: 0, column: 7 },
        old_end_position: tree_sitter::Point { row: 0, column: 16 },
        new_end_position: tree_sitter::Point { row: 0, column: 21 },
    });

    let incremental_result = parser
        .parse_source("src/calc.rs", modified_source, Some(&tree))
        .expect("incremental re-parsing succeeds");

    assert_eq!(incremental_result.entities.len(), 1);
    assert_eq!(incremental_result.entities[0].name, "compute_result");
    assert_eq!(incremental_result.entities[0].kind, EntityKind::Function);
    assert_eq!(
        incremental_result.entities[0].visibility,
        Visibility::Public
    );
}
