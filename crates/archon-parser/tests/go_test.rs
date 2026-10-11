use std::path::Path;
use tree_sitter::InputEdit;

use archon_core::types::entity::{EntityKind, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_parser::{DiagnosticSeverity, GoParser, LanguageParser};

#[test]
fn test_supported_file_extensions() {
    let parser = GoParser::new();

    assert!(parser.can_parse(Path::new("cmd/server/main.go")));
    assert!(parser.can_parse(Path::new("pkg/service/auth.GO")));
    assert!(parser.can_parse(Path::new("internal/db/store_test.go")));

    assert!(!parser.can_parse(Path::new("src/main.rs")));
    assert!(!parser.can_parse(Path::new("app/main.py")));
    assert!(!parser.can_parse(Path::new("src/index.ts")));
    assert!(!parser.can_parse(Path::new("README.md")));
    assert!(!parser.can_parse(Path::new("Makefile")));
}

#[test]
fn test_package_clause_and_doc_comments() {
    let parser = GoParser::new();
    let source = r#"
// Package service provides core authentication services.
// It handles tokens and identity management.
package service
"#;

    let result = parser
        .parse("pkg/service/auth.go", source)
        .expect("parsing succeeds");

    assert_eq!(result.entities.len(), 1);
    let pkg = &result.entities[0];

    assert_eq!(pkg.name, "service");
    assert_eq!(pkg.kind, EntityKind::Module);
    assert_eq!(pkg.visibility, Visibility::Internal);
    assert_eq!(pkg.id, "pkg/service/auth.go::service");
    assert_eq!(
        pkg.doc_comments,
        vec![
            "Package service provides core authentication services.",
            "It handles tokens and identity management."
        ]
    );
}

#[test]
fn test_single_and_grouped_imports() {
    let parser = GoParser::new();
    let source = r#"
package main

import "fmt"

import (
    "os"
    "io"
    m "math"
    . "config"
    _ "net/http/pprof"
)
"#;

    let result = parser
        .parse("cmd/main.go", source)
        .expect("parsing succeeds");

    // Package entity + 6 dependencies
    assert_eq!(result.entities.len(), 1);
    assert_eq!(result.dependencies.len(), 6);

    // Single import "fmt"
    let fmt_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "fmt")
        .expect("fmt import found");
    assert_eq!(fmt_dep.kind, DependencyKind::RuntimeImport);
    assert!(fmt_dep.symbols.contains(&"fmt".to_string()));

    // Grouped standard import "os"
    let os_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "os")
        .expect("os import found");
    assert_eq!(os_dep.kind, DependencyKind::RuntimeImport);
    assert!(os_dep.symbols.contains(&"os".to_string()));

    // Grouped standard import "io"
    let io_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "io")
        .expect("io import found");
    assert_eq!(io_dep.kind, DependencyKind::RuntimeImport);
    assert!(io_dep.symbols.contains(&"io".to_string()));

    // Aliased import `m "math"`
    let math_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math")
        .expect("math import found");
    assert_eq!(math_dep.kind, DependencyKind::RuntimeImport);
    assert!(math_dep.symbols.contains(&"m".to_string()));

    // Dot import `. "config"`
    let config_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "config")
        .expect("config import found");
    assert_eq!(config_dep.kind, DependencyKind::RuntimeImport);
    assert!(config_dep.symbols.contains(&".".to_string()));

    // Blank / side-effect import `_ "net/http/pprof"`
    let pprof_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "net/http/pprof")
        .expect("pprof import found");
    assert_eq!(pprof_dep.kind, DependencyKind::RuntimeImport);
    assert!(pprof_dep.symbols.contains(&"_".to_string()));
}

#[test]
fn test_struct_definitions_and_embedding() {
    let parser = GoParser::new();
    let source = r#"
package models

// BaseEntity holds common identifiers and timestamps.
type BaseEntity struct {
    ID        string `json:"id"`
    CreatedAt int64  `json:"created_at"`
}

/* User represents an authenticated account in the system. */
type User struct {
    BaseEntity
    Username string
    Email    string
    Role     *Role
}

type Admin struct {
    *User
    SuperAdmin bool
}
"#;

    let result = parser
        .parse("models/user.go", source)
        .expect("parsing succeeds");

    // Entities: package models, BaseEntity, User, Admin
    let base_entity = result
        .entities
        .iter()
        .find(|e| e.name == "BaseEntity")
        .expect("BaseEntity struct found");
    assert_eq!(base_entity.kind, EntityKind::Struct);
    assert_eq!(base_entity.visibility, Visibility::Public);
    assert_eq!(
        base_entity.doc_comments,
        vec!["BaseEntity holds common identifiers and timestamps."]
    );

    let user_entity = result
        .entities
        .iter()
        .find(|e| e.name == "User")
        .expect("User struct found");
    assert_eq!(user_entity.kind, EntityKind::Struct);
    assert_eq!(user_entity.visibility, Visibility::Public);
    assert_eq!(
        user_entity.doc_comments,
        vec!["User represents an authenticated account in the system."]
    );
    assert!(user_entity
        .metadata
        .get("embeds")
        .unwrap()
        .contains("BaseEntity"));

    let admin_entity = result
        .entities
        .iter()
        .find(|e| e.name == "Admin")
        .expect("Admin struct found");
    assert_eq!(admin_entity.kind, EntityKind::Struct);
    assert_eq!(admin_entity.visibility, Visibility::Public);
    assert!(admin_entity
        .metadata
        .get("embeds")
        .unwrap()
        .contains("User"));

    // Check inheritance dependencies from embedded fields
    let user_embeds_base = result
        .dependencies
        .iter()
        .find(|d| d.source == "models/user.go::User" && d.target == "BaseEntity")
        .expect("User extends BaseEntity found");
    assert_eq!(user_embeds_base.kind, DependencyKind::Extends);

    let admin_embeds_user = result
        .dependencies
        .iter()
        .find(|d| d.source == "models/user.go::Admin" && d.target == "User")
        .expect("Admin extends User found");
    assert_eq!(admin_embeds_user.kind, DependencyKind::Extends);
}

#[test]
fn test_interface_definitions_and_embedding() {
    let parser = GoParser::new();
    let source = r#"
package io

// Reader represents stream reading capabilities.
type Reader interface {
    Read(p []byte) (n int, err error)
}

// Writer represents stream writing capabilities.
type Writer interface {
    Write(p []byte) (n int, err error)
}

// ReadWriter embeds Reader and Writer.
type ReadWriter interface {
    Reader
    Writer
    Close() error
}
"#;

    let result = parser
        .parse("pkg/io/streams.go", source)
        .expect("parsing succeeds");

    let reader_if = result
        .entities
        .iter()
        .find(|e| e.name == "Reader" && e.kind == EntityKind::Interface)
        .expect("Reader interface found");
    assert_eq!(reader_if.visibility, Visibility::Public);

    let read_method = result
        .entities
        .iter()
        .find(|e| e.name == "Read" && e.kind == EntityKind::Method)
        .expect("Read method found");
    assert_eq!(read_method.visibility, Visibility::Public);
    assert_eq!(read_method.id, "pkg/io/streams.go::Reader::Read");
    assert_eq!(
        read_method.metadata.get("interface").map(String::as_str),
        Some("Reader")
    );

    let rw_if = result
        .entities
        .iter()
        .find(|e| e.name == "ReadWriter" && e.kind == EntityKind::Interface)
        .expect("ReadWriter interface found");
    assert_eq!(rw_if.visibility, Visibility::Public);
    assert!(rw_if.metadata.get("embeds").unwrap().contains("Reader"));
    assert!(rw_if.metadata.get("embeds").unwrap().contains("Writer"));

    let close_method = result
        .entities
        .iter()
        .find(|e| e.name == "Close" && e.kind == EntityKind::Method)
        .expect("Close method found");
    assert_eq!(close_method.id, "pkg/io/streams.go::ReadWriter::Close");

    // Verify embedded interface dependencies
    let rw_embeds_reader = result
        .dependencies
        .iter()
        .find(|d| d.source == "pkg/io/streams.go::ReadWriter" && d.target == "Reader")
        .expect("ReadWriter extends Reader found");
    assert_eq!(rw_embeds_reader.kind, DependencyKind::Extends);

    let rw_embeds_writer = result
        .dependencies
        .iter()
        .find(|d| d.source == "pkg/io/streams.go::ReadWriter" && d.target == "Writer")
        .expect("ReadWriter extends Writer found");
    assert_eq!(rw_embeds_writer.kind, DependencyKind::Extends);
}

#[test]
fn test_functions_and_methods_with_pointer_and_value_receivers() {
    let parser = GoParser::new();
    let source = r#"
package auth

// HashPassword generates a secure hash.
func HashPassword(raw string) (string, error) {
    return "hashed", nil
}

func verifyPassword(hash, raw string) bool {
    return true
}

type Account struct {
    Username string
    Locked   bool
}

// GetUsername returns the username with value receiver.
func (a Account) GetUsername() string {
    return a.Username
}

// LockAccount locks the account with pointer receiver.
func (a *Account) LockAccount() error {
    a.Locked = true
    return nil
}

func (a *Account) unlock() {
    a.Locked = false
}
"#;

    let result = parser
        .parse("services/auth.go", source)
        .expect("parsing succeeds");

    // Public function HashPassword
    let hash_fn = result
        .entities
        .iter()
        .find(|e| e.name == "HashPassword")
        .expect("HashPassword found");
    assert_eq!(hash_fn.kind, EntityKind::Function);
    assert_eq!(hash_fn.visibility, Visibility::Public);
    assert_eq!(
        hash_fn.doc_comments,
        vec!["HashPassword generates a secure hash."]
    );

    // Unexported function verifyPassword
    let verify_fn = result
        .entities
        .iter()
        .find(|e| e.name == "verifyPassword")
        .expect("verifyPassword found");
    assert_eq!(verify_fn.kind, EntityKind::Function);
    assert_eq!(verify_fn.visibility, Visibility::Internal);

    // Value receiver method GetUsername
    let get_user_m = result
        .entities
        .iter()
        .find(|e| e.name == "GetUsername")
        .expect("GetUsername method found");
    assert_eq!(get_user_m.kind, EntityKind::Method);
    assert_eq!(get_user_m.visibility, Visibility::Public);
    assert_eq!(get_user_m.id, "services/auth.go::Account::GetUsername");
    assert_eq!(
        get_user_m.metadata.get("receiver_type").map(String::as_str),
        Some("Account")
    );
    assert_eq!(
        get_user_m
            .metadata
            .get("receiver_pointer")
            .map(String::as_str),
        Some("false")
    );
    assert_eq!(
        get_user_m
            .metadata
            .get("receiver_semantics")
            .map(String::as_str),
        Some("value")
    );
    assert_eq!(
        get_user_m
            .metadata
            .get("receiver_param")
            .map(String::as_str),
        Some("a")
    );

    // Pointer receiver method LockAccount
    let lock_m = result
        .entities
        .iter()
        .find(|e| e.name == "LockAccount")
        .expect("LockAccount method found");
    assert_eq!(lock_m.kind, EntityKind::Method);
    assert_eq!(lock_m.visibility, Visibility::Public);
    assert_eq!(lock_m.id, "services/auth.go::Account::LockAccount");
    assert_eq!(
        lock_m.metadata.get("receiver_type").map(String::as_str),
        Some("Account")
    );
    assert_eq!(
        lock_m.metadata.get("receiver_pointer").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        lock_m
            .metadata
            .get("receiver_semantics")
            .map(String::as_str),
        Some("pointer")
    );

    // Unexported pointer receiver method unlock
    let unlock_m = result
        .entities
        .iter()
        .find(|e| e.name == "unlock")
        .expect("unlock method found");
    assert_eq!(unlock_m.kind, EntityKind::Method);
    assert_eq!(unlock_m.visibility, Visibility::Internal);
    assert_eq!(unlock_m.id, "services/auth.go::Account::unlock");
    assert_eq!(
        unlock_m
            .metadata
            .get("receiver_pointer")
            .map(String::as_str),
        Some("true")
    );
}

#[test]
fn test_constants_variables_and_type_aliases() {
    let parser = GoParser::new();
    let source = r#"
package config

// Version represents the release semantic version.
const Version = "1.0.0"

const (
    DefaultTimeout = 30
    defaultRetries = 3
)

var (
    GlobalRegistry = make(map[string]string)
    internalCache  = make(map[string]interface{})
)

// Milliseconds is a custom integer type.
type Milliseconds int

// HandlerFunc is a type alias.
type HandlerFunc = func(string) error
"#;

    let result = parser
        .parse("config/constants.go", source)
        .expect("parsing succeeds");

    // Public constant Version
    let ver_const = result
        .entities
        .iter()
        .find(|e| e.name == "Version")
        .expect("Version constant found");
    assert_eq!(ver_const.kind, EntityKind::Variable);
    assert_eq!(ver_const.visibility, Visibility::Public);
    assert_eq!(
        ver_const.metadata.get("constant").map(String::as_str),
        Some("true")
    );

    // Unexported constant defaultRetries
    let retries_const = result
        .entities
        .iter()
        .find(|e| e.name == "defaultRetries")
        .expect("defaultRetries constant found");
    assert_eq!(retries_const.kind, EntityKind::Variable);
    assert_eq!(retries_const.visibility, Visibility::Internal);

    // Public variable GlobalRegistry
    let reg_var = result
        .entities
        .iter()
        .find(|e| e.name == "GlobalRegistry")
        .expect("GlobalRegistry variable found");
    assert_eq!(reg_var.kind, EntityKind::Variable);
    assert_eq!(reg_var.visibility, Visibility::Public);
    assert_eq!(
        reg_var.metadata.get("variable").map(String::as_str),
        Some("true")
    );

    // Unexported variable internalCache
    let cache_var = result
        .entities
        .iter()
        .find(|e| e.name == "internalCache")
        .expect("internalCache variable found");
    assert_eq!(cache_var.kind, EntityKind::Variable);
    assert_eq!(cache_var.visibility, Visibility::Internal);

    // Type definition Milliseconds
    let ms_type = result
        .entities
        .iter()
        .find(|e| e.name == "Milliseconds")
        .expect("Milliseconds type found");
    assert_eq!(ms_type.visibility, Visibility::Public);
    assert_eq!(
        ms_type.metadata.get("type_definition").map(String::as_str),
        Some("true")
    );

    // Type alias HandlerFunc
    let h_alias = result
        .entities
        .iter()
        .find(|e| e.name == "HandlerFunc")
        .expect("HandlerFunc alias found");
    assert_eq!(h_alias.visibility, Visibility::Public);
    assert_eq!(
        h_alias.metadata.get("type_alias").map(String::as_str),
        Some("true")
    );
}

#[test]
fn test_syntax_error_resilience() {
    let parser = GoParser::new();
    let malformed_source = r#"
package broken

import "fmt"

func Incomplete(a int) {
    if a > 0 {
        fmt.Println("missing closing braces"
"#;

    let result = parser
        .parse("broken/broken.go", malformed_source)
        .expect("parser does not crash or panic on malformed Go source");

    // Non-fatal diagnostics collected
    assert!(result.has_errors());
    assert!(!result.diagnostics.is_empty());
    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error));

    // Valid package and import entities are still recovered
    assert!(result.entities.iter().any(|e| e.name == "broken"));
    assert!(result.dependencies.iter().any(|d| d.target == "fmt"));
}

#[test]
fn test_incremental_reparsing() {
    let parser = GoParser::new();
    let initial_source = "package main\n\nfunc Hello() {}\n";

    let initial_result = parser
        .parse("main.go", initial_source)
        .expect("initial parse succeeds");
    assert_eq!(initial_result.entities.len(), 2);
    let initial_tree = initial_result.tree.as_ref().expect("tree present");

    // Update source by adding a new function Goodbye()
    let mut edited_tree = initial_tree.clone();
    let new_source = "package main\n\nfunc Hello() {}\n\nfunc Goodbye() {}\n";

    let edit = InputEdit {
        start_byte: initial_source.len(),
        old_end_byte: initial_source.len(),
        new_end_byte: new_source.len(),
        start_position: tree_sitter::Point { row: 3, column: 0 },
        old_end_position: tree_sitter::Point { row: 3, column: 0 },
        new_end_position: tree_sitter::Point { row: 5, column: 0 },
    };
    edited_tree.edit(&edit);

    let re_result = parser
        .parse_source("main.go", new_source, Some(&edited_tree))
        .expect("incremental re-parse succeeds");

    assert_eq!(re_result.entities.len(), 3);
    assert!(re_result.entities.iter().any(|e| e.name == "Hello"));
    assert!(re_result.entities.iter().any(|e| e.name == "Goodbye"));
}

#[test]
fn test_grouped_type_declarations_and_generics() {
    let parser = GoParser::new();
    let source = r#"
package generics

type (
    // Stack is a generic LIFO data structure.
    Stack[T any] struct {
        items []T
    }

    // Queue represents a generic FIFO queue.
    Queue[T any] interface {
        Push(val T)
        Pop() (T, bool)
    }

    // StringStack alias
    StringStack = Stack[string]
)

func (s *Stack[T]) Push(val T) {
    s.items = append(s.items, val)
}
"#;

    let result = parser
        .parse("pkg/generics/stack.go", source)
        .expect("parsing succeeds");

    let stack_struct = result
        .entities
        .iter()
        .find(|e| e.name == "Stack")
        .expect("Stack struct found");
    assert_eq!(stack_struct.kind, EntityKind::Struct);
    assert_eq!(stack_struct.visibility, Visibility::Public);
    assert_eq!(
        stack_struct.doc_comments,
        vec!["Stack is a generic LIFO data structure."]
    );

    let queue_if = result
        .entities
        .iter()
        .find(|e| e.name == "Queue" && e.kind == EntityKind::Interface)
        .expect("Queue interface found");
    assert_eq!(queue_if.visibility, Visibility::Public);

    let push_m = result
        .entities
        .iter()
        .find(|e| e.name == "Push" && e.kind == EntityKind::Method && e.id.contains("Stack"))
        .expect("Stack.Push method found");
    assert_eq!(push_m.visibility, Visibility::Public);
    assert_eq!(
        push_m.metadata.get("receiver_pointer").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        push_m.metadata.get("receiver_type").map(String::as_str),
        Some("Stack")
    );
}

#[test]
fn test_anonymous_receiver_and_value_pointer_semantics() {
    let parser = GoParser::new();
    let source = r#"
package service

type HealthService struct{}

// Anonymous pointer receiver
func (*HealthService) Ping() string {
    return "pong"
}

// Anonymous value receiver
func (HealthService) Status() string {
    return "ok"
}
"#;

    let result = parser
        .parse("pkg/service/health.go", source)
        .expect("parsing succeeds");

    let ping_m = result
        .entities
        .iter()
        .find(|e| e.name == "Ping")
        .expect("Ping method found");
    assert_eq!(ping_m.kind, EntityKind::Method);
    assert_eq!(
        ping_m.metadata.get("receiver_type").map(String::as_str),
        Some("HealthService")
    );
    assert_eq!(
        ping_m.metadata.get("receiver_pointer").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        ping_m
            .metadata
            .get("receiver_semantics")
            .map(String::as_str),
        Some("pointer")
    );

    let status_m = result
        .entities
        .iter()
        .find(|e| e.name == "Status")
        .expect("Status method found");
    assert_eq!(status_m.kind, EntityKind::Method);
    assert_eq!(
        status_m.metadata.get("receiver_type").map(String::as_str),
        Some("HealthService")
    );
    assert_eq!(
        status_m
            .metadata
            .get("receiver_pointer")
            .map(String::as_str),
        Some("false")
    );
    assert_eq!(
        status_m
            .metadata
            .get("receiver_semantics")
            .map(String::as_str),
        Some("value")
    );
}

#[test]
fn test_visibility_classification_matrix() {
    assert_eq!(
        GoParser::classify_visibility("PublicStruct"),
        Visibility::Public
    );
    assert_eq!(
        GoParser::classify_visibility("ExportedFunction"),
        Visibility::Public
    );
    assert_eq!(
        GoParser::classify_visibility("APIEndpoint"),
        Visibility::Public
    );
    assert_eq!(GoParser::classify_visibility("ID"), Visibility::Public);

    assert_eq!(
        GoParser::classify_visibility("internalHelper"),
        Visibility::Internal
    );
    assert_eq!(
        GoParser::classify_visibility("unexportedField"),
        Visibility::Internal
    );
    assert_eq!(
        GoParser::classify_visibility("_privateVariable"),
        Visibility::Internal
    );
    assert_eq!(GoParser::classify_visibility(""), Visibility::Internal);
}

#[test]
fn test_multi_variable_and_raw_string_imports() {
    let parser = GoParser::new();
    let source = r#"
package main

import `math`

var A, B = 10, 20
const X, Y = "foo", "bar"

type Point struct {
    X, Y float64
}
"#;

    let result = parser.parse("main.go", source).expect("parsing succeeds");

    let math_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math")
        .expect("math import found");
    assert_eq!(math_dep.kind, DependencyKind::RuntimeImport);

    let var_a = result
        .entities
        .iter()
        .find(|e| e.name == "A")
        .expect("var A found");
    let var_b = result
        .entities
        .iter()
        .find(|e| e.name == "B")
        .expect("var B found");
    assert_eq!(var_a.kind, EntityKind::Variable);
    assert_eq!(var_b.kind, EntityKind::Variable);

    let const_x = result
        .entities
        .iter()
        .find(|e| e.name == "X" && e.metadata.get("constant") == Some(&"true".to_string()))
        .expect("const X found");
    let const_y = result
        .entities
        .iter()
        .find(|e| e.name == "Y" && e.metadata.get("constant") == Some(&"true".to_string()))
        .expect("const Y found");
    assert_eq!(const_x.kind, EntityKind::Variable);
    assert_eq!(const_y.kind, EntityKind::Variable);

    let pt = result
        .entities
        .iter()
        .find(|e| e.name == "Point")
        .expect("Point struct found");
    assert_eq!(pt.kind, EntityKind::Struct);
    assert!(pt.metadata.get("fields").unwrap().contains("X"));
    assert!(pt.metadata.get("fields").unwrap().contains("Y"));
}
