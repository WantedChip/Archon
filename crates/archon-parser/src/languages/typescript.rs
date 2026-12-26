//! TypeScript and JavaScript Tree-Sitter parser implementation.
//!
//! Extracts AST declarations ([`EntityNode`]), import/export dependencies ([`ParsedDependency`]),
//! decorators, and inheritance relations across `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, and `.cjs` files.
//! Supports ES Modules, CommonJS, dynamic imports, and incremental CST re-parsing.

use std::collections::HashSet;
use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

use super::{LanguageParser, ParseResult, ParsedDependency, ParserDiagnostic};
use crate::error::ParserError;

/// Multi-dialect parser for TypeScript, TSX, JavaScript, and JSX files.
#[derive(Debug, Default, Clone)]
pub struct TypeScriptParser;

impl TypeScriptParser {
    /// Creates a new `TypeScriptParser`.
    pub fn new() -> Self {
        Self
    }

    /// Selects the appropriate Tree-Sitter language grammar based on file path or extension.
    ///
    /// Uses TSX grammar for `.tsx` and `.jsx` to correctly parse JSX tags and expressions;
    /// uses TypeScript grammar for `.ts`, `.js`, `.mjs`, `.cjs`.
    pub fn select_language(&self, file_id: &str) -> tree_sitter::Language {
        let lower = file_id.to_ascii_lowercase();
        if lower.ends_with(".tsx") || lower.ends_with(".jsx") {
            tree_sitter_typescript::LANGUAGE_TSX.into()
        } else {
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
        }
    }

    /// Helper to convert a Tree-Sitter AST node to an `archon-core` `Span`.
    pub fn node_to_span(node: &Node<'_>) -> Span {
        let start = node.start_position();
        let end = node.end_position();
        Span::new(
            Position::new(start.row + 1, start.column + 1, node.start_byte()),
            Position::new(end.row + 1, end.column + 1, node.end_byte()),
        )
    }

    /// Strips surrounding single, double, or template quotes from a string literal.
    pub fn unquote(s: &str) -> String {
        let trimmed = s.trim();
        if ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('`') && trimmed.ends_with('`')))
            && trimmed.len() >= 2
        {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
        trimmed.to_string()
    }
}

impl LanguageParser for TypeScriptParser {
    fn language_id(&self) -> &'static str {
        "typescript"
    }

    fn can_parse(&self, path: &Path) -> bool {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) => matches!(
                ext.to_ascii_lowercase().as_str(),
                "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts"
            ),
            None => false,
        }
    }

    fn parse_source(
        &self,
        file_id: &str,
        source: &str,
        old_tree: Option<&Tree>,
    ) -> Result<ParseResult, ParserError> {
        let mut parser = Parser::new();
        let language = self.select_language(file_id);
        parser
            .set_language(&language)
            .map_err(|err| ParserError::TreeSitterError(err.to_string()))?;

        let tree = parser
            .parse(source, old_tree)
            .ok_or_else(|| ParserError::SyntaxError {
                file: file_id.to_string(),
                message: "Tree-sitter parser returned empty tree".to_string(),
            })?;

        let mut extractor = TypeScriptExtractor::new(file_id, source);
        extractor.extract(tree.root_node());

        let result = ParseResult::new(file_id)
            .with_entities(extractor.entities)
            .with_dependencies(extractor.dependencies)
            .with_diagnostics(extractor.diagnostics)
            .with_tree(tree);

        Ok(result)
    }
}

/// Internal visitor extracting entities, dependencies, and diagnostics from TypeScript CST.
struct TypeScriptExtractor<'a> {
    file_id: &'a str,
    source: &'a str,
    entities: Vec<EntityNode>,
    dependencies: Vec<ParsedDependency>,
    diagnostics: Vec<ParserDiagnostic>,
    exported_names: HashSet<String>,
    pending_comments: Vec<String>,
    pending_decorators: Vec<(String, String)>, // (name, full_text)
}

impl<'a> TypeScriptExtractor<'a> {
    fn new(file_id: &'a str, source: &'a str) -> Self {
        Self {
            file_id,
            source,
            entities: Vec::new(),
            dependencies: Vec::new(),
            diagnostics: Vec::new(),
            exported_names: HashSet::new(),
            pending_comments: Vec::new(),
            pending_decorators: Vec::new(),
        }
    }

    fn node_text(&self, node: &Node<'_>) -> &'a str {
        crate::error::safe_node_text(self.source, node)
    }

    fn find_child_by_kind(&self, node: &Node<'a>, kind: &str) -> Option<Node<'a>> {
        let mut cursor = node.walk();
        let res = node
            .children(&mut cursor)
            .find(|child| child.kind() == kind);
        res
    }

    fn extract(&mut self, root: Node<'a>) {
        // Collect syntax error diagnostics if tree has errors
        if root.has_error() {
            self.collect_diagnostics(root);
            if self.diagnostics.is_empty() {
                self.diagnostics.push(ParserDiagnostic::error(
                    "Syntax error in parsed source",
                    Some(TypeScriptParser::node_to_span(&root)),
                ));
            }
        }

        // First pass: inspect top-level items and collect declarations/exports/imports
        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            self.visit_top_level_node(child);
        }

        // Second pass: recursively scan for CommonJS `require(...)` and dynamic `import(...)`
        self.scan_calls_recursively(root);

        // Third pass: reconcile visibility for symbols exported via `export { ... }` or `module.exports`
        if !self.exported_names.is_empty() {
            for entity in &mut self.entities {
                if self.exported_names.contains(&entity.name) {
                    entity.visibility = Visibility::Public;
                }
            }
        }

        // Deduplicate collected diagnostics across error nodes
        crate::error::deduplicate_diagnostics(&mut self.diagnostics);
    }

    fn collect_diagnostics(&mut self, node: Node<'a>) {
        if node.is_error() || node.is_missing() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error near: {:?}", self.node_text(&node).trim()),
                Some(TypeScriptParser::node_to_span(&node)),
            ));
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() {
                self.collect_diagnostics(child);
            }
        }
    }

    fn visit_top_level_node(&mut self, node: Node<'a>) {
        if node.is_error() || node.is_missing() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error near: {:?}", self.node_text(&node)),
                Some(TypeScriptParser::node_to_span(&node)),
            ));
            // Attempt to visit children of error nodes for partial entity recovery
            let mut cursor = node.walk();
            for inner in node.children(&mut cursor) {
                self.visit_top_level_node(inner);
            }
            return;
        }

        match node.kind() {
            "comment" => {
                let cleaned = self.clean_comment(self.node_text(&node));
                if !cleaned.is_empty() {
                    self.pending_comments.push(cleaned);
                }
            }
            "decorator" => {
                let text = self.node_text(&node).trim().to_string();
                let name = self.extract_decorator_name(&node);
                self.pending_decorators.push((name, text));
            }
            "import_statement" => {
                self.extract_es_import(&node);
                self.clear_pending();
            }
            "export_statement" => {
                self.extract_export_statement(&node);
                self.clear_pending();
            }
            "class_declaration" => {
                self.extract_class(&node, Visibility::Private);
                self.clear_pending();
            }
            "interface_declaration" => {
                self.extract_interface(&node, Visibility::Private);
                self.clear_pending();
            }
            "function_declaration" => {
                self.extract_function(&node, Visibility::Private);
                self.clear_pending();
            }
            "lexical_declaration" | "variable_declaration" => {
                self.extract_variables(&node, Visibility::Private);
                self.clear_pending();
            }
            "enum_declaration" => {
                self.extract_enum(&node, Visibility::Private);
                self.clear_pending();
            }
            "type_alias_declaration" => {
                self.extract_type_alias(&node, Visibility::Private);
                self.clear_pending();
            }
            "expression_statement" => {
                self.check_commonjs_assignment(&node);
                self.clear_pending();
            }
            _ => {
                // For other statement types, clear pending comments if not decorators
                if self.pending_decorators.is_empty() {
                    self.pending_comments.clear();
                }
            }
        }
    }

    fn clear_pending(&mut self) {
        self.pending_comments.clear();
        self.pending_decorators.clear();
    }

    fn clean_comment(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        let stripped = if trimmed.starts_with("/**") {
            trimmed
                .trim_start_matches("/**")
                .trim_end_matches("*/")
                .trim()
        } else if trimmed.starts_with("/*") {
            trimmed
                .trim_start_matches("/*")
                .trim_end_matches("*/")
                .trim()
        } else if trimmed.starts_with("//") {
            trimmed.trim_start_matches("//").trim()
        } else {
            trimmed
        };
        stripped.to_string()
    }

    fn extract_decorator_name(&self, node: &Node<'a>) -> String {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "identifier" => return self.node_text(&child).to_string(),
                "call_expression" => {
                    if let Some(func) = child.child_by_field_name("function") {
                        return self.node_text(&func).to_string();
                    }
                }
                _ => {}
            }
        }
        "Decorator".to_string()
    }

    // -------------------------------------------------------------------------
    // ES Modules: Import & Export Extraction
    // -------------------------------------------------------------------------

    fn extract_es_import(&mut self, node: &Node<'a>) {
        let span = TypeScriptParser::node_to_span(node);
        let mut is_statement_type_only = false;
        let mut source_module = String::new();
        let mut runtime_symbols = Vec::new();
        let mut type_symbols = Vec::new();

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "type" => {
                    // e.g. `import type { ... }` or `import type Foo from '...'`
                    is_statement_type_only = true;
                }
                "string" => {
                    source_module = TypeScriptParser::unquote(self.node_text(&child));
                }
                "import_clause" => {
                    let mut clause_cursor = child.walk();
                    for clause_child in child.children(&mut clause_cursor) {
                        match clause_child.kind() {
                            "type" => {
                                is_statement_type_only = true;
                            }
                            "identifier" => {
                                // Default import: `import React from 'react'`
                                let name = self.node_text(&clause_child).to_string();
                                if is_statement_type_only {
                                    type_symbols.push(name);
                                } else {
                                    runtime_symbols.push(name);
                                }
                            }
                            "namespace_import" => {
                                // `import * as React from 'react'`
                                let name = self.node_text(&clause_child).to_string();
                                if is_statement_type_only {
                                    type_symbols.push(name);
                                } else {
                                    runtime_symbols.push(name);
                                }
                            }
                            "named_imports" => {
                                let mut spec_cursor = clause_child.walk();
                                for spec in clause_child.children(&mut spec_cursor) {
                                    if spec.kind() == "import_specifier" {
                                        let mut is_spec_type = is_statement_type_only;
                                        let mut spec_name = String::new();

                                        let mut inner_cursor = spec.walk();
                                        for spec_part in spec.children(&mut inner_cursor) {
                                            if spec_part.kind() == "type" {
                                                is_spec_type = true;
                                            } else if (spec_part.kind() == "identifier"
                                                || spec_part.kind() == "type_identifier")
                                                && spec_name.is_empty()
                                            {
                                                spec_name = self.node_text(&spec_part).to_string();
                                            }
                                        }

                                        if !spec_name.is_empty() {
                                            if is_spec_type {
                                                type_symbols.push(spec_name);
                                            } else {
                                                runtime_symbols.push(spec_name);
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        if !source_module.is_empty() {
            if is_statement_type_only {
                let mut symbols = type_symbols;
                symbols.extend(runtime_symbols);
                let dep = ParsedDependency::new(
                    self.file_id,
                    source_module,
                    DependencyKind::TypeOnlyImport,
                    span,
                )
                .with_symbols(symbols);
                self.dependencies.push(dep);
            } else {
                let has_runtime = !runtime_symbols.is_empty();
                let has_type = !type_symbols.is_empty();

                if has_runtime {
                    let dep = ParsedDependency::new(
                        self.file_id,
                        source_module.clone(),
                        DependencyKind::RuntimeImport,
                        span,
                    )
                    .with_symbols(runtime_symbols);
                    self.dependencies.push(dep);
                }

                if has_type {
                    let dep = ParsedDependency::new(
                        self.file_id,
                        source_module.clone(),
                        DependencyKind::TypeOnlyImport,
                        span,
                    )
                    .with_symbols(type_symbols);
                    self.dependencies.push(dep);
                }

                if !has_runtime && !has_type {
                    let dep = ParsedDependency::new(
                        self.file_id,
                        source_module,
                        DependencyKind::RuntimeImport,
                        span,
                    );
                    self.dependencies.push(dep);
                }
            }
        }
    }

    fn extract_export_statement(&mut self, node: &Node<'a>) {
        let span = TypeScriptParser::node_to_span(node);
        let mut is_statement_type_export = false;
        let mut source_module = String::new();
        let mut runtime_symbols = Vec::new();
        let mut type_symbols = Vec::new();
        let mut is_barrel = false;
        let mut has_from = false;

        // Check for decorators directly on export statement
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "decorator" {
                let text = self.node_text(&child).trim().to_string();
                let name = self.extract_decorator_name(&child);
                self.pending_decorators.push((name, text));
            } else if child.kind() == "type" {
                is_statement_type_export = true;
            } else if child.kind() == "from" {
                has_from = true;
            } else if child.kind() == "string" {
                source_module = TypeScriptParser::unquote(self.node_text(&child));
            } else if child.kind() == "*" {
                is_barrel = true;
                runtime_symbols.push("*".to_string());
            } else if child.kind() == "namespace_export" {
                is_barrel = true;
                runtime_symbols.push(self.node_text(&child).to_string());
            } else if child.kind() == "export_clause" {
                let mut clause_cursor = child.walk();
                for spec in child.children(&mut clause_cursor) {
                    if spec.kind() == "export_specifier" {
                        let mut spec_name = String::new();
                        let mut alias_name = String::new();
                        let mut is_spec_type = is_statement_type_export;
                        let mut seen_as = false;

                        let mut inner_cursor = spec.walk();
                        for part in spec.children(&mut inner_cursor) {
                            if part.kind() == "type" {
                                is_spec_type = true;
                            } else if part.kind() == "as" {
                                seen_as = true;
                            } else if part.kind() == "identifier"
                                || part.kind() == "type_identifier"
                            {
                                if !seen_as && spec_name.is_empty() {
                                    spec_name = self.node_text(&part).to_string();
                                } else if seen_as && alias_name.is_empty() {
                                    alias_name = self.node_text(&part).to_string();
                                }
                            }
                        }

                        if !spec_name.is_empty() {
                            let exported_name = if !alias_name.is_empty() {
                                alias_name.clone()
                            } else {
                                spec_name.clone()
                            };

                            if is_spec_type {
                                type_symbols.push(spec_name.clone());
                            } else {
                                runtime_symbols.push(spec_name.clone());
                            }

                            if !has_from {
                                self.exported_names.insert(spec_name);
                                if !alias_name.is_empty() {
                                    self.exported_names.insert(alias_name);
                                }
                            } else {
                                self.exported_names.insert(exported_name);
                            }
                        }
                    }
                }
            } else {
                // Exported declaration nodes
                match child.kind() {
                    "class_declaration" => {
                        self.extract_class(&child, Visibility::Public);
                    }
                    "interface_declaration" => {
                        self.extract_interface(&child, Visibility::Public);
                    }
                    "function_declaration" => {
                        self.extract_function(&child, Visibility::Public);
                    }
                    "lexical_declaration" | "variable_declaration" => {
                        self.extract_variables(&child, Visibility::Public);
                    }
                    "enum_declaration" => {
                        self.extract_enum(&child, Visibility::Public);
                    }
                    "type_alias_declaration" => {
                        self.extract_type_alias(&child, Visibility::Public);
                    }
                    _ => {}
                }
            }
        }

        // If this export has a source module, it's a re-export dependency!
        if !source_module.is_empty() {
            if is_statement_type_export {
                let mut symbols = type_symbols;
                symbols.extend(runtime_symbols);
                let dep = ParsedDependency::new(
                    self.file_id,
                    source_module,
                    DependencyKind::TypeOnlyImport,
                    span,
                )
                .with_symbols(symbols)
                .with_reexport(true);
                self.dependencies.push(dep);
            } else {
                let has_runtime = !runtime_symbols.is_empty();
                let has_type = !type_symbols.is_empty();

                if has_runtime {
                    let dep = ParsedDependency::new(
                        self.file_id,
                        source_module.clone(),
                        DependencyKind::RuntimeImport,
                        span,
                    )
                    .with_symbols(runtime_symbols)
                    .with_reexport(true);
                    self.dependencies.push(dep);
                }

                if has_type {
                    let dep = ParsedDependency::new(
                        self.file_id,
                        source_module.clone(),
                        DependencyKind::TypeOnlyImport,
                        span,
                    )
                    .with_symbols(type_symbols)
                    .with_reexport(true);
                    self.dependencies.push(dep);
                }

                if !has_runtime && !has_type && is_barrel {
                    let dep = ParsedDependency::new(
                        self.file_id,
                        source_module,
                        DependencyKind::RuntimeImport,
                        span,
                    )
                    .with_symbols(vec!["*".to_string()])
                    .with_reexport(true);
                    self.dependencies.push(dep);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Declaration Extractions: Classes, Interfaces, Functions, Variables
    // -------------------------------------------------------------------------

    fn extract_class(&mut self, node: &Node<'a>, visibility: Visibility) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or_else(|| {
                // Fallback search for type_identifier or identifier
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "type_identifier" || child.kind() == "identifier" {
                        return self.node_text(&child);
                    }
                }
                "AnonymousClass"
            })
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = TypeScriptParser::node_to_span(node);

        let mut entity = EntityNode::new(
            id.clone(),
            name.clone(),
            EntityKind::Class,
            span,
            visibility,
        )
        .with_doc_comments(self.pending_comments.clone());

        // Process decorators attached to class
        let mut class_decorators = Vec::new();
        // Check decorators within class_declaration
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "decorator" {
                let text = self.node_text(&child).trim().to_string();
                let dec_name = self.extract_decorator_name(&child);
                class_decorators.push((dec_name, text));
            }
        }
        // Also combine with pending decorators from preceding lines or export statement
        class_decorators.append(&mut self.pending_decorators);

        if !class_decorators.is_empty() {
            let full_texts: Vec<String> = class_decorators.iter().map(|(_, t)| t.clone()).collect();
            entity = entity.with_metadata("decorators", full_texts.join(", "));
            for (dec_name, dec_text) in &class_decorators {
                entity = entity.with_metadata(format!("decorator:{}", dec_name), dec_text.clone());
            }
        }

        // Process class heritage (extends and implements)
        let heritage = node
            .child_by_field_name("heritage")
            .or_else(|| self.find_child_by_kind(node, "class_heritage"));

        if let Some(heritage) = heritage {
            let mut heritage_cursor = heritage.walk();
            for clause in heritage.children(&mut heritage_cursor) {
                match clause.kind() {
                    "extends_clause" => {
                        let mut extends_names = Vec::new();
                        let mut ext_cursor = clause.walk();
                        for item in clause.children(&mut ext_cursor) {
                            if item.kind() == "identifier" || item.kind() == "type_identifier" {
                                extends_names.push(self.node_text(&item).to_string());
                            }
                        }
                        if let Some(base_class) = extends_names.first() {
                            entity = entity.with_metadata("extends", base_class.clone());
                            let dep = ParsedDependency::new(
                                id.clone(),
                                base_class.clone(),
                                DependencyKind::Extends,
                                TypeScriptParser::node_to_span(&clause),
                            );
                            self.dependencies.push(dep);
                        }
                    }
                    "implements_clause" => {
                        let mut iface_names = Vec::new();
                        let mut imp_cursor = clause.walk();
                        for item in clause.children(&mut imp_cursor) {
                            if item.kind() == "type_identifier" || item.kind() == "identifier" {
                                iface_names.push(self.node_text(&item).to_string());
                            }
                        }
                        if !iface_names.is_empty() {
                            entity = entity.with_metadata("implements", iface_names.join(", "));
                            for iface in &iface_names {
                                let dep = ParsedDependency::new(
                                    id.clone(),
                                    iface.clone(),
                                    DependencyKind::Implements,
                                    TypeScriptParser::node_to_span(&clause),
                                );
                                self.dependencies.push(dep);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        self.entities.push(entity);

        // Process class body methods and fields
        let body = node
            .child_by_field_name("body")
            .or_else(|| self.find_child_by_kind(node, "class_body"));

        if let Some(body) = body {
            self.extract_class_members(&name, &body);
        }
    }

    fn extract_class_members(&mut self, class_name: &str, body: &Node<'a>) {
        let mut pending_member_decorators = Vec::new();
        let mut pending_member_comments = Vec::new();

        let mut cursor = body.walk();
        for child in body.children(&mut cursor) {
            match child.kind() {
                "comment" => {
                    let cleaned = self.clean_comment(self.node_text(&child));
                    if !cleaned.is_empty() {
                        pending_member_comments.push(cleaned);
                    }
                }
                "decorator" => {
                    let text = self.node_text(&child).trim().to_string();
                    let dec_name = self.extract_decorator_name(&child);
                    pending_member_decorators.push((dec_name, text));
                }
                "method_definition" => {
                    let method_name = child
                        .child_by_field_name("name")
                        .map(|n| self.node_text(&n))
                        .unwrap_or("method");

                    let method_id = format!("{}::{}::{}", self.file_id, class_name, method_name);
                    let span = TypeScriptParser::node_to_span(&child);
                    let visibility = self.extract_accessibility(&child);

                    let mut method_entity = EntityNode::new(
                        method_id,
                        method_name.to_string(),
                        EntityKind::Method,
                        span,
                        visibility,
                    )
                    .with_doc_comments(pending_member_comments.clone());

                    // Check decorators directly on method definition
                    let mut inner_cursor = child.walk();
                    for inner in child.children(&mut inner_cursor) {
                        if inner.kind() == "decorator" {
                            let text = self.node_text(&inner).trim().to_string();
                            let dec_name = self.extract_decorator_name(&inner);
                            pending_member_decorators.push((dec_name, text));
                        }
                    }

                    if !pending_member_decorators.is_empty() {
                        let full_texts: Vec<String> = pending_member_decorators
                            .iter()
                            .map(|(_, t)| t.clone())
                            .collect();
                        method_entity =
                            method_entity.with_metadata("decorators", full_texts.join(", "));
                        for (dec_name, dec_text) in &pending_member_decorators {
                            method_entity = method_entity
                                .with_metadata(format!("decorator:{}", dec_name), dec_text.clone());
                        }
                    }

                    if let Some(params) = child.child_by_field_name("parameters") {
                        method_entity = method_entity
                            .with_metadata("parameters", self.node_text(&params).to_string());
                    }
                    if let Some(ret) = child.child_by_field_name("return_type") {
                        method_entity = method_entity
                            .with_metadata("return_type", self.node_text(&ret).to_string());
                    }

                    self.entities.push(method_entity);
                    pending_member_decorators.clear();
                    pending_member_comments.clear();
                }
                "public_field_definition" | "field_definition" => {
                    let field_name = child
                        .child_by_field_name("name")
                        .map(|n| self.node_text(&n))
                        .unwrap_or("field");

                    let field_id = format!("{}::{}::{}", self.file_id, class_name, field_name);
                    let span = TypeScriptParser::node_to_span(&child);
                    let visibility = self.extract_accessibility(&child);

                    let field_entity = EntityNode::new(
                        field_id,
                        field_name.to_string(),
                        EntityKind::Variable,
                        span,
                        visibility,
                    )
                    .with_doc_comments(pending_member_comments.clone());

                    self.entities.push(field_entity);
                    pending_member_decorators.clear();
                    pending_member_comments.clear();
                }
                _ => {
                    if pending_member_decorators.is_empty() {
                        pending_member_comments.clear();
                    }
                }
            }
        }
    }

    fn extract_accessibility(&self, node: &Node<'a>) -> Visibility {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "accessibility_modifier" {
                let text = self.node_text(&child).trim();
                return match text {
                    "private" => Visibility::Private,
                    "protected" => Visibility::Internal,
                    _ => Visibility::Public,
                };
            }
        }

        // Check if name starts with private identifier '#'
        if let Some(name_node) = node.child_by_field_name("name") {
            if self.node_text(&name_node).starts_with('#') {
                return Visibility::Private;
            }
        }

        Visibility::Public
    }

    fn extract_interface(&mut self, node: &Node<'a>, visibility: Visibility) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("AnonymousInterface")
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = TypeScriptParser::node_to_span(node);

        let mut entity = EntityNode::new(
            id.clone(),
            name.clone(),
            EntityKind::Interface,
            span,
            visibility,
        )
        .with_doc_comments(self.pending_comments.clone());

        // Interface extends clauses
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "extends_clause" {
                let mut extended = Vec::new();
                let mut ext_cursor = child.walk();
                for ext in child.children(&mut ext_cursor) {
                    if ext.kind() == "type_identifier" || ext.kind() == "identifier" {
                        extended.push(self.node_text(&ext).to_string());
                    }
                }
                if !extended.is_empty() {
                    entity = entity.with_metadata("extends", extended.join(", "));
                    for ext in &extended {
                        let dep = ParsedDependency::new(
                            id.clone(),
                            ext.clone(),
                            DependencyKind::Extends,
                            TypeScriptParser::node_to_span(&child),
                        );
                        self.dependencies.push(dep);
                    }
                }
            }
        }

        self.entities.push(entity);
    }

    fn extract_function(&mut self, node: &Node<'a>, visibility: Visibility) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("AnonymousFunction")
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = TypeScriptParser::node_to_span(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Function, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        if let Some(params) = node.child_by_field_name("parameters") {
            entity = entity.with_metadata("parameters", self.node_text(&params).to_string());
        }
        if let Some(ret) = node.child_by_field_name("return_type") {
            entity = entity.with_metadata("return_type", self.node_text(&ret).to_string());
        }

        self.entities.push(entity);
    }

    fn extract_enum(&mut self, node: &Node<'a>, visibility: Visibility) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("AnonymousEnum")
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = TypeScriptParser::node_to_span(node);

        let entity = EntityNode::new(id, name, EntityKind::Enum, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        self.entities.push(entity);
    }

    fn extract_type_alias(&mut self, node: &Node<'a>, visibility: Visibility) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("AnonymousType")
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = TypeScriptParser::node_to_span(node);

        let entity = EntityNode::new(id, name, EntityKind::Interface, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("type_alias", "true");

        self.entities.push(entity);
    }

    fn extract_variables(&mut self, node: &Node<'a>, visibility: Visibility) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "variable_declarator" {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let name = self.node_text(&name_node).to_string();
                    let id = format!("{}::{}", self.file_id, name);
                    let span = TypeScriptParser::node_to_span(&child);

                    let kind = if let Some(val) = child.child_by_field_name("value") {
                        if val.kind() == "arrow_function" || val.kind() == "function_expression" {
                            EntityKind::Function
                        } else {
                            EntityKind::Variable
                        }
                    } else {
                        EntityKind::Variable
                    };

                    let entity = EntityNode::new(id, name, kind, span, visibility)
                        .with_doc_comments(self.pending_comments.clone());

                    self.entities.push(entity);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // CommonJS & Dynamic Imports: Deep Call Scanning
    // -------------------------------------------------------------------------

    fn scan_calls_recursively(&mut self, node: Node<'a>) {
        if node.kind() == "call_expression" {
            self.inspect_call_expression(&node);
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.scan_calls_recursively(child);
        }
    }

    fn inspect_call_expression(&mut self, node: &Node<'a>) {
        let Some(func_node) = node.child_by_field_name("function") else {
            return;
        };

        let func_text = self.node_text(&func_node);
        let span = TypeScriptParser::node_to_span(node);

        // 1. CommonJS require: `require('./module')`
        if func_text == "require" {
            if let Some(args) = node.child_by_field_name("arguments") {
                let mut args_cursor = args.walk();
                for arg in args.children(&mut args_cursor) {
                    if arg.kind() == "string" {
                        let target = TypeScriptParser::unquote(self.node_text(&arg));
                        if !target.is_empty() {
                            let symbols = self.infer_require_symbols(node);
                            let dep = ParsedDependency::new(
                                self.file_id,
                                target,
                                DependencyKind::RuntimeImport,
                                span,
                            )
                            .with_symbols(symbols);
                            self.dependencies.push(dep);
                            break;
                        }
                    }
                }
            }
        }

        // 2. Dynamic import: `import('./module')`
        if func_text == "import" || func_node.kind() == "import" {
            if let Some(args) = node.child_by_field_name("arguments") {
                let mut args_cursor = args.walk();
                for arg in args.children(&mut args_cursor) {
                    if arg.kind() == "string" {
                        let target = TypeScriptParser::unquote(self.node_text(&arg));
                        if !target.is_empty() {
                            let dep = ParsedDependency::new(
                                self.file_id,
                                target,
                                DependencyKind::DynamicImport,
                                span,
                            );
                            self.dependencies.push(dep);
                            break;
                        }
                    } else if !arg.kind().starts_with('(') && !arg.kind().starts_with(')') {
                        // Dynamic expression inside import(specifier)
                        let target = self.node_text(&arg).to_string();
                        let dep = ParsedDependency::new(
                            self.file_id,
                            target,
                            DependencyKind::DynamicImport,
                            span,
                        );
                        self.dependencies.push(dep);
                        break;
                    }
                }
            }
        }
    }

    fn infer_require_symbols(&self, call_node: &Node<'a>) -> Vec<String> {
        let mut symbols = Vec::new();
        if let Some(parent) = call_node.parent() {
            if parent.kind() == "variable_declarator" {
                if let Some(name_node) = parent.child_by_field_name("name") {
                    match name_node.kind() {
                        "identifier" => {
                            symbols.push(self.node_text(&name_node).to_string());
                        }
                        "object_pattern" => {
                            let mut pat_cursor = name_node.walk();
                            for pat in name_node.children(&mut pat_cursor) {
                                if pat.kind() == "shorthand_property_identifier_pattern"
                                    || pat.kind() == "identifier"
                                {
                                    symbols.push(self.node_text(&pat).to_string());
                                } else if pat.kind() == "pair_pattern" {
                                    if let Some(key) = pat.child_by_field_name("key") {
                                        symbols.push(self.node_text(&key).to_string());
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        symbols
    }

    fn check_commonjs_assignment(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "assignment_expression" {
                if let Some(left) = child.child_by_field_name("left") {
                    let left_text = self.node_text(&left);
                    if left_text == "module.exports" || left_text.starts_with("module.exports.") {
                        if left_text.starts_with("module.exports.") {
                            let sym = left_text.trim_start_matches("module.exports.").to_string();
                            self.exported_names.insert(sym);
                        } else if let Some(right) = child.child_by_field_name("right") {
                            if right.kind() == "object" {
                                let mut obj_cursor = right.walk();
                                for prop in right.children(&mut obj_cursor) {
                                    if prop.kind() == "shorthand_property_identifier" {
                                        self.exported_names
                                            .insert(self.node_text(&prop).to_string());
                                    } else if prop.kind() == "pair" {
                                        if let Some(key) = prop.child_by_field_name("key") {
                                            self.exported_names
                                                .insert(self.node_text(&key).to_string());
                                        }
                                    }
                                }
                            }
                        }
                    } else if left_text.starts_with("exports.") {
                        let sym = left_text.trim_start_matches("exports.").to_string();
                        self.exported_names.insert(sym);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_select_language_case_insensitive_and_mts_cts() {
        let parser = TypeScriptParser::new();
        assert!(parser.can_parse(Path::new("mod.mts")));
        assert!(parser.can_parse(Path::new("mod.cts")));
        assert!(parser.can_parse(Path::new("Component.TSX")));
        assert!(parser.can_parse(Path::new("Component.JSX")));

        let tsx_lang: tree_sitter::Language = tree_sitter_typescript::LANGUAGE_TSX.into();
        let ts_lang: tree_sitter::Language = tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into();
        assert_eq!(parser.select_language("App.TSX"), tsx_lang);
        assert_eq!(parser.select_language("App.JSX"), tsx_lang);
        assert_eq!(parser.select_language("mod.mts"), ts_lang);
        assert_eq!(parser.select_language("mod.cts"), ts_lang);
    }
}
