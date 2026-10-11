use std::path::Path;

use archon_core::types::entity::{EntityKind, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_parser::{LanguageParser, TypeScriptParser};

#[test]
fn test_supported_file_extensions() {
    let parser = TypeScriptParser::new();

    assert!(parser.can_parse(Path::new("src/index.ts")));
    assert!(parser.can_parse(Path::new("src/components/App.tsx")));
    assert!(parser.can_parse(Path::new("scripts/build.js")));
    assert!(parser.can_parse(Path::new("scripts/widget.jsx")));
    assert!(parser.can_parse(Path::new("package/index.mjs")));
    assert!(parser.can_parse(Path::new("config/webpack.cjs")));

    assert!(!parser.can_parse(Path::new("src/main.rs")));
    assert!(!parser.can_parse(Path::new("app/main.py")));
    assert!(!parser.can_parse(Path::new("cmd/server.go")));
    assert!(!parser.can_parse(Path::new("README.md")));
}

#[test]
fn test_es_module_imports_and_exports() {
    let parser = TypeScriptParser::new();
    let source = r#"
        import React, { useState, useEffect as useEff } from 'react';
        import * as utils from './utils';
        import './side-effect.css';

        /** Service providing auth logic. */
        export class AuthService {
            public login(): boolean {
                return true;
            }
        }

        export interface UserSession {
            id: string;
            token: string;
        }

        export function createSession(userId: string): UserSession {
            return { id: userId, token: "jwt-123" };
        }

        export const API_VERSION = "2.0.0";
    "#;

    let result = parser
        .parse("src/auth.ts", source)
        .expect("parsing succeeds");

    // Check imports
    assert_eq!(result.dependencies.len(), 3);

    let react_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "react")
        .expect("react import found");
    assert_eq!(react_dep.kind, DependencyKind::RuntimeImport);
    assert!(react_dep.symbols.contains(&"React".to_string()));
    assert!(react_dep.symbols.contains(&"useState".to_string()));

    let utils_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./utils")
        .expect("utils import found");
    assert_eq!(utils_dep.kind, DependencyKind::RuntimeImport);
    assert!(!utils_dep.is_type_only());

    let side_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./side-effect.css")
        .expect("side effect import found");
    assert_eq!(side_dep.kind, DependencyKind::RuntimeImport);

    // Check exported entities
    let auth_class = result
        .entities
        .iter()
        .find(|e| e.name == "AuthService")
        .expect("AuthService entity found");
    assert_eq!(auth_class.kind, EntityKind::Class);
    assert_eq!(auth_class.visibility, Visibility::Public);
    assert_eq!(auth_class.id, "src/auth.ts::AuthService");
    assert!(!auth_class.doc_comments.is_empty());

    let session_iface = result
        .entities
        .iter()
        .find(|e| e.name == "UserSession")
        .expect("UserSession entity found");
    assert_eq!(session_iface.kind, EntityKind::Interface);
    assert_eq!(session_iface.visibility, Visibility::Public);

    let func = result
        .entities
        .iter()
        .find(|e| e.name == "createSession")
        .expect("createSession entity found");
    assert_eq!(func.kind, EntityKind::Function);
    assert_eq!(func.visibility, Visibility::Public);

    let const_var = result
        .entities
        .iter()
        .find(|e| e.name == "API_VERSION")
        .expect("API_VERSION entity found");
    assert_eq!(const_var.kind, EntityKind::Variable);
    assert_eq!(const_var.visibility, Visibility::Public);
}

#[test]
fn test_barrel_re_exports() {
    let parser = TypeScriptParser::new();
    let source = r#"
        export * from './barrel-all';
        export * as helpers from './barrel-ns';
        export { FeatureA, FeatureB } from './features';
        export type { ConfigType } from './config';
        export { type SharedType } from './shared';
    "#;

    let result = parser
        .parse("src/index.ts", source)
        .expect("parsing barrel succeeds");

    assert_eq!(result.dependencies.len(), 5);

    let all_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./barrel-all")
        .expect("barrel-all found");
    assert_eq!(all_dep.kind, DependencyKind::RuntimeImport);
    assert!(all_dep.is_reexport);
    assert_eq!(all_dep.symbols, vec!["*"]);

    let ns_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./barrel-ns")
        .expect("barrel-ns found");
    assert_eq!(ns_dep.kind, DependencyKind::RuntimeImport);
    assert!(ns_dep.is_reexport);

    let feat_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./features")
        .expect("features found");
    assert_eq!(feat_dep.kind, DependencyKind::RuntimeImport);
    assert!(feat_dep.is_reexport);
    assert!(feat_dep.symbols.contains(&"FeatureA".to_string()));
    assert!(feat_dep.symbols.contains(&"FeatureB".to_string()));

    let config_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./config")
        .expect("config found");
    assert_eq!(config_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(config_dep.is_reexport);
    assert!(config_dep.symbols.contains(&"ConfigType".to_string()));

    let shared_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./shared")
        .expect("shared found");
    assert_eq!(shared_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(shared_dep.is_reexport);
}

#[test]
fn test_type_only_vs_runtime_imports() {
    let parser = TypeScriptParser::new();
    let source = r#"
        import type { UserDto, RoleDto } from './dtos';
        import type GlobalConfig from './config';
        import { type InlineA, type InlineB } from './inline-types';
        import { runtimeValue, type InlinedType } from './mixed';
        import { standardValue } from './standard';
    "#;

    let result = parser
        .parse("src/consumer.ts", source)
        .expect("parsing succeeds");

    let dtos_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./dtos")
        .expect("dtos import found");
    assert_eq!(dtos_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(dtos_dep.is_type_only());

    let config_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./config")
        .expect("config import found");
    assert_eq!(config_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(config_dep.is_type_only());

    let inline_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./inline-types")
        .expect("inline types found");
    assert_eq!(inline_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(inline_dep.is_type_only());

    let mixed_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./mixed")
        .expect("mixed import found");
    assert_eq!(mixed_dep.kind, DependencyKind::RuntimeImport);
    assert!(mixed_dep.is_runtime());

    let standard_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./standard")
        .expect("standard import found");
    assert_eq!(standard_dep.kind, DependencyKind::RuntimeImport);
    assert!(standard_dep.is_runtime());
}

#[test]
fn test_commonjs_require_and_exports() {
    let parser = TypeScriptParser::new();
    let source = r#"
        const express = require('express');
        const { json, urlencoded } = require('body-parser');
        require('./env-setup');

        function startServer(port) {
            return port;
        }

        const defaultPort = 8080;

        module.exports = { startServer, defaultPort };
        exports.version = '1.0.0';
    "#;

    let result = parser
        .parse("server.js", source)
        .expect("parsing commonjs succeeds");

    // CommonJS require dependencies
    let exp_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "express")
        .expect("express require found");
    assert_eq!(exp_dep.kind, DependencyKind::RuntimeImport);
    assert_eq!(exp_dep.symbols, vec!["express"]);

    let bp_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "body-parser")
        .expect("body-parser require found");
    assert_eq!(bp_dep.kind, DependencyKind::RuntimeImport);
    assert!(bp_dep.symbols.contains(&"json".to_string()));
    assert!(bp_dep.symbols.contains(&"urlencoded".to_string()));

    let env_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./env-setup")
        .expect("env-setup require found");
    assert_eq!(env_dep.kind, DependencyKind::RuntimeImport);

    // Visibility reconciliation for module.exports
    let server_fn = result
        .entities
        .iter()
        .find(|e| e.name == "startServer")
        .expect("startServer found");
    assert_eq!(server_fn.visibility, Visibility::Public);

    let port_var = result
        .entities
        .iter()
        .find(|e| e.name == "defaultPort")
        .expect("defaultPort found");
    assert_eq!(port_var.visibility, Visibility::Public);
}

#[test]
fn test_dynamic_imports() {
    let parser = TypeScriptParser::new();
    let source = r#"
        async function loadPlugin() {
            const plugin = await import('./plugins/analytics');
            const dynamicModule = import('./plugins/logger');
            return plugin;
        }
    "#;

    let result = parser
        .parse("src/loader.ts", source)
        .expect("parsing dynamic imports succeeds");

    let analytics_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./plugins/analytics")
        .expect("analytics import found");
    assert_eq!(analytics_dep.kind, DependencyKind::DynamicImport);
    assert!(analytics_dep.is_dynamic());

    let logger_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./plugins/logger")
        .expect("logger import found");
    assert_eq!(logger_dep.kind, DependencyKind::DynamicImport);
    assert!(logger_dep.is_dynamic());
}

#[test]
fn test_tsx_jsx_react_component() {
    let parser = TypeScriptParser::new();
    let source = r#"
        import React, { useState, useEffect } from 'react';
        import type { ButtonProps } from './types';
        import { sendTelemetry } from '../telemetry';

        export interface ButtonProps {
            label: string;
            onClick: () => void;
        }

        export const ActionButton: React.FC<ButtonProps> = ({ label, onClick }) => {
            const [clicked, setClicked] = useState(false);

            const handleClick = () => {
                setClicked(true);
                sendTelemetry('click');
                onClick();
            };

            return (
                <button className={`btn ${clicked ? 'clicked' : ''}`} onClick={handleClick}>
                    <span>{label}</span>
                </button>
            );
        };
    "#;

    let result = parser
        .parse("src/components/ActionButton.tsx", source)
        .expect("parsing TSX component succeeds");

    // Verified TSX parsed without syntax errors
    assert!(!result.has_errors());

    let button_iface = result
        .entities
        .iter()
        .find(|e| e.name == "ButtonProps")
        .expect("ButtonProps interface found");
    assert_eq!(button_iface.kind, EntityKind::Interface);
    assert_eq!(button_iface.visibility, Visibility::Public);

    let btn_comp = result
        .entities
        .iter()
        .find(|e| e.name == "ActionButton")
        .expect("ActionButton component found");
    assert_eq!(btn_comp.visibility, Visibility::Public);

    let types_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "./types")
        .expect("types dependency found");
    assert_eq!(types_dep.kind, DependencyKind::TypeOnlyImport);

    let telem_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "../telemetry")
        .expect("telemetry dependency found");
    assert_eq!(telem_dep.kind, DependencyKind::RuntimeImport);
}

#[test]
fn test_nestjs_service_with_decorators_and_heritage() {
    let parser = TypeScriptParser::new();
    let source = r#"
        import { Injectable, Logger } from '@nestjs/common';
        import { BaseService } from './base.service';
        import { IUserService } from './user-service.interface';
        import { UserRepository } from './user.repository';

        @Injectable()
        @ApiTag('users')
        export class UserService extends BaseService implements IUserService {
            private readonly logger = new Logger(UserService.name);

            constructor(private readonly userRepo: UserRepository) {
                super();
            }

            @LogDuration()
            public async findById(id: string): Promise<User> {
                return this.userRepo.findById(id);
            }

            private validate(id: string): boolean {
                return id.length > 0;
            }
        }
    "#;

    let result = parser
        .parse("src/users/user.service.ts", source)
        .expect("parsing NestJS service succeeds");

    let svc = result
        .entities
        .iter()
        .find(|e| e.name == "UserService")
        .expect("UserService found");
    assert_eq!(svc.kind, EntityKind::Class);
    assert_eq!(svc.visibility, Visibility::Public);

    // Decorators in metadata
    assert!(
        svc.metadata
            .get("decorators")
            .unwrap()
            .contains("@Injectable()"),
        "Injectable decorator captured"
    );
    assert!(
        svc.metadata.contains_key("decorator:Injectable"),
        "decorator:Injectable key present"
    );

    // Heritage metadata and dependency relations
    assert_eq!(
        svc.metadata.get("extends").map(String::as_str),
        Some("BaseService")
    );
    assert_eq!(
        svc.metadata.get("implements").map(String::as_str),
        Some("IUserService")
    );

    let extends_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "BaseService")
        .expect("extends dependency found");
    assert_eq!(extends_dep.kind, DependencyKind::Extends);

    let implements_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "IUserService")
        .expect("implements dependency found");
    assert_eq!(implements_dep.kind, DependencyKind::Implements);

    // Methods
    let find_method = result
        .entities
        .iter()
        .find(|e| e.name == "findById")
        .expect("findById method found");
    assert_eq!(find_method.kind, EntityKind::Method);
    assert_eq!(find_method.visibility, Visibility::Public);
    assert!(
        find_method
            .metadata
            .get("decorators")
            .unwrap()
            .contains("@LogDuration()"),
        "method decorator captured"
    );

    let val_method = result
        .entities
        .iter()
        .find(|e| e.name == "validate")
        .expect("validate method found");
    assert_eq!(val_method.kind, EntityKind::Method);
    assert_eq!(val_method.visibility, Visibility::Private);
}

#[test]
fn test_syntax_error_resilience() {
    let parser = TypeScriptParser::new();
    let malformed_source = r#"
        import { validImport } from './valid-module';

        export class WorkingClass {
            public works(): void {}
        }

        // Malformed statements with syntax errors
        const broken = ;
        function ();
        class { };

        export interface ValidInterface {
            id: string;
        }

        export function recoveredFunction(): boolean {
            return true;
        }
    "#;

    let result = parser
        .parse("src/broken.ts", malformed_source)
        .expect("parser does not crash on malformed code");

    // Syntax error diagnostics recorded
    assert!(result.has_errors(), "Diagnostics captured error nodes");

    // Still successfully recovered surrounding AST entities
    let working = result
        .entities
        .iter()
        .find(|e| e.name == "WorkingClass")
        .expect("WorkingClass extracted despite syntax error");
    assert_eq!(working.visibility, Visibility::Public);

    let iface = result
        .entities
        .iter()
        .find(|e| e.name == "ValidInterface")
        .expect("ValidInterface extracted despite syntax error");
    assert_eq!(iface.kind, EntityKind::Interface);

    let func = result
        .entities
        .iter()
        .find(|e| e.name == "recoveredFunction")
        .expect("recoveredFunction extracted despite syntax error");
    assert_eq!(func.kind, EntityKind::Function);

    // Import extracted
    assert!(
        result
            .dependencies
            .iter()
            .any(|d| d.target == "./valid-module"),
        "Valid import extracted despite syntax error"
    );
}

#[test]
fn test_incremental_reparsing() {
    let parser = TypeScriptParser::new();
    let initial_source = r#"
        export class Calculator {
            public add(a: number, b: number): number {
                return a + b;
            }
        }
    "#;

    let result1 = parser
        .parse("src/calc.ts", initial_source)
        .expect("initial parse succeeds");
    assert!(result1.tree.is_some());
    assert_eq!(
        result1
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Method)
            .count(),
        1
    );

    let mut tree1 = result1.tree.expect("initial parse produces CST");
    let insert_offset = initial_source.rfind('}').expect("closing brace exists");
    let addition = r#"
            public subtract(a: number, b: number): number {
                return a - b;
            }
        "#;
    let updated_source = format!(
        "{}{}{}",
        &initial_source[..insert_offset],
        addition,
        &initial_source[insert_offset..]
    );

    let edit = tree_sitter::InputEdit {
        start_byte: insert_offset,
        old_end_byte: insert_offset,
        new_end_byte: insert_offset + addition.len(),
        start_position: tree_sitter::Point { row: 5, column: 9 },
        old_end_position: tree_sitter::Point { row: 5, column: 9 },
        new_end_position: tree_sitter::Point { row: 9, column: 9 },
    };
    tree1.edit(&edit);

    // Incremental parse passing the edited previous CST
    let result2 = parser
        .parse_source("src/calc.ts", &updated_source, Some(&tree1))
        .expect("incremental re-parse succeeds");

    assert!(result2.tree.is_some());
    let methods: Vec<&str> = result2
        .entities
        .iter()
        .filter(|e| e.kind == EntityKind::Method)
        .map(|e| e.name.as_str())
        .collect();

    assert_eq!(methods.len(), 2);
    assert!(methods.contains(&"add"));
    assert!(methods.contains(&"subtract"));
}
