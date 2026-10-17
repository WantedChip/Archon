//! Go Tree-Sitter parser implementation.
//!
//! Extracts AST declarations ([`EntityNode`]), import dependencies ([`ParsedDependency`]),
//! structs, interfaces, functions, methods with receivers, type aliases, constants, and variables.
//! Supports single, grouped, aliased, dot, and blank imports, visibility classification based on
//! Go identifier casing, doc comments, embedded fields/interfaces, incremental CST re-parsing,
//! and non-fatal syntax error resilience.

use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

use super::{LanguageParser, ParseResult, ParsedDependency, ParserDiagnostic};
use crate::error::ParserError;

/// Parser for Go source files (`.go`).
#[derive(Debug, Default, Clone)]
pub struct GoParser;

impl GoParser {
    /// Creates a new `GoParser`.
    pub fn new() -> Self {
        Self
    }

    /// Converts a Tree-Sitter AST node to an `archon-core` [`Span`].
    pub fn node_to_span(node: &Node<'_>) -> Span {
        let start = node.start_position();
        let end = node.end_position();
        Span::new(
            Position::new(start.row + 1, start.column + 1, node.start_byte()),
            Position::new(end.row + 1, end.column + 1, node.end_byte()),
        )
    }

    /// Strips surrounding double quotes (`"..."`) or backticks (`` `...` ``) from a Go string literal.
    pub fn clean_string_literal(raw: &str) -> String {
        let trimmed = raw.trim();
        if ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('`') && trimmed.ends_with('`')))
            && trimmed.len() >= 2
        {
            trimmed[1..trimmed.len() - 1].to_string()
        } else {
            trimmed.to_string()
        }
    }

    /// Classifies symbol visibility based on Go casing conventions:
    /// Starting with an uppercase letter -> [`Visibility::Public`];
    /// otherwise (lowercase or non-alphabetic) -> [`Visibility::Internal`].
    pub fn classify_visibility(name: &str) -> Visibility {
        if name.chars().next().is_some_and(|c| c.is_uppercase()) {
            Visibility::Public
        } else {
            Visibility::Internal
        }
    }
}

impl LanguageParser for GoParser {
    fn language_id(&self) -> &'static str {
        "go"
    }

    fn can_parse(&self, path: &Path) -> bool {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) => ext.eq_ignore_ascii_case("go"),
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
        let language: tree_sitter::Language = tree_sitter_go::LANGUAGE.into();
        parser
            .set_language(&language)
            .map_err(|err| ParserError::TreeSitterError(err.to_string()))?;

        let tree = parser
            .parse(source, old_tree)
            .ok_or_else(|| ParserError::SyntaxError {
                file: file_id.to_string(),
                message: "Tree-sitter parser returned empty tree".to_string(),
            })?;

        let mut extractor = GoExtractor::new(file_id, source);
        extractor.extract(tree.root_node());

        let result = ParseResult::new(file_id)
            .with_entities(extractor.entities)
            .with_dependencies(extractor.dependencies)
            .with_diagnostics(extractor.diagnostics)
            .with_tree(tree);

        Ok(result)
    }
}

/// Internal visitor extracting entities, dependencies, and diagnostics from Go CST.
struct GoExtractor<'a> {
    file_id: &'a str,
    source: &'a str,
    entities: Vec<EntityNode>,
    dependencies: Vec<ParsedDependency>,
    diagnostics: Vec<ParserDiagnostic>,
    pending_comments: Vec<String>,
}

impl<'a> GoExtractor<'a> {
    fn new(file_id: &'a str, source: &'a str) -> Self {
        Self {
            file_id,
            source,
            entities: Vec::new(),
            dependencies: Vec::new(),
            diagnostics: Vec::new(),
            pending_comments: Vec::new(),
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

    fn find_child_matching<F>(&self, node: &Node<'a>, predicate: F) -> Option<Node<'a>>
    where
        F: Fn(&Node<'a>) -> bool,
    {
        let mut cursor = node.walk();
        let res = node.children(&mut cursor).find(|child| predicate(child));
        res
    }

    fn clean_comment(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.starts_with("//") {
            trimmed.trim_start_matches("//").trim().to_string()
        } else if trimmed.starts_with("/*") && trimmed.ends_with("*/") && trimmed.len() >= 4 {
            trimmed[2..trimmed.len() - 2].trim().to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn clear_pending(&mut self) {
        self.pending_comments.clear();
    }

    fn extract(&mut self, root: Node<'a>) {
        if root.has_error() {
            self.collect_diagnostics(root);
            if self.diagnostics.is_empty() {
                self.diagnostics.push(ParserDiagnostic::error(
                    "Syntax error in parsed source",
                    Some(GoParser::node_to_span(&root)),
                ));
            }
        }

        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            self.visit_top_level_node(child);
        }

        crate::error::deduplicate_diagnostics(&mut self.diagnostics);
    }

    fn collect_diagnostics(&mut self, node: Node<'a>) {
        if node.is_error() || node.is_missing() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error near: {:?}", self.node_text(&node).trim()),
                Some(GoParser::node_to_span(&node)),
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
        if node.is_error() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error in node: {:?}", self.node_text(&node).trim()),
                Some(GoParser::node_to_span(&node)),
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
            "package_clause" => {
                self.extract_package_clause(&node);
                self.clear_pending();
            }
            "import_declaration" => {
                self.extract_import_declaration(&node);
                self.clear_pending();
            }
            "function_declaration" => {
                self.extract_function_declaration(&node);
                self.clear_pending();
            }
            "method_declaration" => {
                self.extract_method_declaration(&node);
                self.clear_pending();
            }
            "type_declaration" => {
                self.extract_type_declaration(&node);
                self.clear_pending();
            }
            "const_declaration" => {
                self.extract_const_declaration(&node);
                self.clear_pending();
            }
            "var_declaration" => {
                self.extract_var_declaration(&node);
                self.clear_pending();
            }
            _ => {
                self.clear_pending();
            }
        }
    }

    // -------------------------------------------------------------------------
    // Package Clause
    // -------------------------------------------------------------------------
    fn extract_package_clause(&mut self, node: &Node<'a>) {
        let pkg_name = node
            .child_by_field_name("name")
            .or_else(|| self.find_child_by_kind(node, "package_identifier"))
            .map(|n| self.node_text(&n))
            .unwrap_or("main");

        let id = format!("{}::{}", self.file_id, pkg_name);
        let span = GoParser::node_to_span(node);
        let visibility = GoParser::classify_visibility(pkg_name);

        let entity = EntityNode::new(
            id,
            pkg_name.to_string(),
            EntityKind::Module,
            span,
            visibility,
        )
        .with_doc_comments(self.pending_comments.clone());

        self.entities.push(entity);
    }

    // -------------------------------------------------------------------------
    // Import Declarations
    // -------------------------------------------------------------------------
    fn extract_import_declaration(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "import_spec" => {
                    self.extract_import_spec(&child);
                }
                "import_spec_list" => {
                    let mut list_cursor = child.walk();
                    for spec in child.children(&mut list_cursor) {
                        if spec.kind() == "import_spec" {
                            self.extract_import_spec(&spec);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_import_spec(&mut self, node: &Node<'a>) {
        let span = GoParser::node_to_span(node);

        // Find path
        let path_node = node.child_by_field_name("path").or_else(|| {
            self.find_child_matching(node, |c| {
                c.kind() == "interpreted_string_literal" || c.kind() == "raw_string_literal"
            })
        });

        let target = match path_node {
            Some(p) => GoParser::clean_string_literal(self.node_text(&p)),
            None => return,
        };

        if target.is_empty() {
            return;
        }

        // Find alias / name (e.g. `m "math"`, `. "config"`, `_ "net/http/pprof"`)
        let name_node = node.child_by_field_name("name").or_else(|| {
            self.find_child_matching(node, |c| {
                c.kind() == "package_identifier"
                    || c.kind() == "blank_identifier"
                    || c.kind() == "dot"
                    || (c.kind() != "interpreted_string_literal"
                        && c.kind() != "raw_string_literal"
                        && c.kind() != "comment"
                        && self.node_text(c).trim() == ".")
            })
        });

        let mut symbols = Vec::new();
        if let Some(n) = name_node {
            let alias = self.node_text(&n).trim().to_string();
            if !alias.is_empty() {
                symbols.push(alias);
            }
        } else {
            // Default package symbol is the last segment of the import path
            let default_name = target
                .split('/')
                .next_back()
                .unwrap_or(&target)
                .trim()
                .to_string();
            if !default_name.is_empty() {
                symbols.push(default_name);
            }
        }

        let dep = ParsedDependency::new(self.file_id, target, DependencyKind::RuntimeImport, span)
            .with_symbols(symbols);

        self.dependencies.push(dep);
    }

    // -------------------------------------------------------------------------
    // Function Declarations
    // -------------------------------------------------------------------------
    fn extract_function_declaration(&mut self, node: &Node<'a>) {
        let name_node = node
            .child_by_field_name("name")
            .or_else(|| self.find_child_by_kind(node, "identifier"));

        let name = match name_node {
            Some(n) => self.node_text(&n).to_string(),
            None => "AnonymousFunction".to_string(),
        };

        let id = format!("{}::{}", self.file_id, name);
        let span = GoParser::node_to_span(node);
        let visibility = GoParser::classify_visibility(&name);

        let mut entity = EntityNode::new(id, name, EntityKind::Function, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        if let Some(params) = node.child_by_field_name("parameters") {
            entity = entity.with_metadata("parameters", self.node_text(&params).to_string());
        }
        if let Some(result) = node.child_by_field_name("result") {
            entity = entity.with_metadata("result", self.node_text(&result).to_string());
        }

        self.entities.push(entity);
    }

    // -------------------------------------------------------------------------
    // Method Declarations (with receivers)
    // -------------------------------------------------------------------------
    fn extract_method_declaration(&mut self, node: &Node<'a>) {
        let name_node = node.child_by_field_name("name").or_else(|| {
            self.find_child_matching(node, |c| {
                c.kind() == "field_identifier" || c.kind() == "identifier"
            })
        });

        let name = match name_node {
            Some(n) => self.node_text(&n).to_string(),
            None => "AnonymousMethod".to_string(),
        };

        // Extract receiver details: (u *User) or (u User)
        let (receiver_type, is_pointer, receiver_param, raw_receiver) =
            match node.child_by_field_name("receiver") {
                Some(rec_node) => self.parse_receiver(&rec_node),
                None => (
                    "Unknown".to_string(),
                    false,
                    String::new(),
                    "Unknown".to_string(),
                ),
            };

        let id = format!("{}::{}::{}", self.file_id, receiver_type, name);
        let span = GoParser::node_to_span(node);
        let visibility = GoParser::classify_visibility(&name);

        let mut entity = EntityNode::new(id, name, EntityKind::Method, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("receiver_type", receiver_type.clone())
            .with_metadata(
                "receiver_pointer",
                if is_pointer { "true" } else { "false" },
            )
            .with_metadata(
                "receiver_kind",
                if is_pointer { "pointer" } else { "value" },
            )
            .with_metadata(
                "receiver_semantics",
                if is_pointer { "pointer" } else { "value" },
            )
            .with_metadata("receiver_raw", raw_receiver);

        if !receiver_param.is_empty() {
            entity = entity.with_metadata("receiver_param", receiver_param);
        }
        if let Some(params) = node.child_by_field_name("parameters") {
            entity = entity.with_metadata("parameters", self.node_text(&params).to_string());
        }
        if let Some(result) = node.child_by_field_name("result") {
            entity = entity.with_metadata("result", self.node_text(&result).to_string());
        }

        self.entities.push(entity);
    }

    fn parse_receiver(&self, rec_node: &Node<'a>) -> (String, bool, String, String) {
        let raw_receiver = self.node_text(rec_node).trim().to_string();
        let mut receiver_type = "Unknown".to_string();
        let mut is_pointer = false;
        let mut receiver_param = String::new();

        let mut cursor = rec_node.walk();
        for child in rec_node.children(&mut cursor) {
            if child.kind() == "parameter_declaration" {
                let mut param_cursor = child.walk();
                for part in child.children(&mut param_cursor) {
                    match part.kind() {
                        "identifier" => {
                            if receiver_param.is_empty() {
                                receiver_param = self.node_text(&part).to_string();
                            }
                        }
                        "pointer_type" => {
                            is_pointer = true;
                            let mut ptr_cursor = part.walk();
                            for ptr_child in part.children(&mut ptr_cursor) {
                                if ptr_child.kind() == "type_identifier" {
                                    receiver_type = self.node_text(&ptr_child).to_string();
                                } else if ptr_child.kind() == "generic_type" {
                                    if let Some(t_id) = ptr_child.child_by_field_name("type") {
                                        receiver_type = self.node_text(&t_id).to_string();
                                    } else {
                                        receiver_type = self.node_text(&ptr_child).to_string();
                                    }
                                }
                            }
                        }
                        "type_identifier" => {
                            receiver_type = self.node_text(&part).to_string();
                        }
                        "generic_type" => {
                            if let Some(t_id) = part.child_by_field_name("type") {
                                receiver_type = self.node_text(&t_id).to_string();
                            } else {
                                receiver_type = self.node_text(&part).to_string();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // Fallback extraction from raw string if AST traversal didn't pinpoint type
        if receiver_type == "Unknown" {
            let inner = raw_receiver.trim_matches(|c| c == '(' || c == ')' || c == ' ');
            if inner.contains('*') {
                is_pointer = true;
            }
            let tokens: Vec<&str> = inner.split_whitespace().collect();
            if let Some(last) = tokens.last() {
                receiver_type = last.trim_start_matches('*').to_string();
            }
            if tokens.len() >= 2 {
                receiver_param = tokens[0].to_string();
            }
        }

        (receiver_type, is_pointer, receiver_param, raw_receiver)
    }

    // -------------------------------------------------------------------------
    // Type Declarations (Structs, Interfaces, Type Aliases)
    // -------------------------------------------------------------------------
    fn extract_type_declaration(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "comment" => {
                    let cleaned = self.clean_comment(self.node_text(&child));
                    if !cleaned.is_empty() {
                        self.pending_comments.push(cleaned);
                    }
                }
                "type_spec" => {
                    self.extract_type_spec(&child);
                    self.clear_pending();
                }
                "type_alias" => {
                    self.extract_type_alias(&child);
                    self.clear_pending();
                }
                "type_spec_list" => {
                    let mut list_cursor = child.walk();
                    for inner in child.children(&mut list_cursor) {
                        if inner.kind() == "comment" {
                            let cleaned = self.clean_comment(self.node_text(&inner));
                            if !cleaned.is_empty() {
                                self.pending_comments.push(cleaned);
                            }
                        } else if inner.kind() == "type_spec" {
                            self.extract_type_spec(&inner);
                            self.clear_pending();
                        } else if inner.kind() == "type_alias" {
                            self.extract_type_alias(&inner);
                            self.clear_pending();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_type_spec(&mut self, node: &Node<'a>) {
        let name_node = node
            .child_by_field_name("name")
            .or_else(|| self.find_child_by_kind(node, "type_identifier"));

        let name = match name_node {
            Some(n) => self.node_text(&n).to_string(),
            None => "AnonymousType".to_string(),
        };

        let type_node = node.child_by_field_name("type").or_else(|| {
            self.find_child_matching(node, |c| {
                c.kind() == "struct_type"
                    || c.kind() == "interface_type"
                    || c.kind().ends_with("_type")
                    || c.kind() == "type_identifier"
            })
        });

        match type_node.map(|n| n.kind()) {
            Some("struct_type") => {
                let st_node = type_node.unwrap();
                self.extract_struct(&name, node, &st_node);
            }
            Some("interface_type") => {
                let if_node = type_node.unwrap();
                self.extract_interface(&name, node, &if_node);
            }
            _ => {
                // Custom type definition (e.g. `type UserID int`)
                let id = format!("{}::{}", self.file_id, name);
                let span = GoParser::node_to_span(node);
                let visibility = GoParser::classify_visibility(&name);
                let underlying = type_node
                    .map(|n| self.node_text(&n).trim().to_string())
                    .unwrap_or_default();

                let mut entity = EntityNode::new(id, name, EntityKind::Interface, span, visibility)
                    .with_doc_comments(self.pending_comments.clone())
                    .with_metadata("type_definition", "true");

                if !underlying.is_empty() {
                    entity = entity.with_metadata("underlying_type", underlying);
                }

                self.entities.push(entity);
            }
        }
    }

    fn extract_type_alias(&mut self, node: &Node<'a>) {
        let name_node = node
            .child_by_field_name("name")
            .or_else(|| self.find_child_by_kind(node, "type_identifier"));

        let name = match name_node {
            Some(n) => self.node_text(&n).to_string(),
            None => "AnonymousAlias".to_string(),
        };

        let id = format!("{}::{}", self.file_id, name);
        let span = GoParser::node_to_span(node);
        let visibility = GoParser::classify_visibility(&name);

        let type_node = node.child_by_field_name("type");
        let underlying = type_node
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_default();

        let mut entity = EntityNode::new(id, name, EntityKind::Interface, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("type_alias", "true");

        if !underlying.is_empty() {
            entity = entity.with_metadata("underlying_type", underlying);
        }

        self.entities.push(entity);
    }

    fn extract_struct(&mut self, name: &str, spec_node: &Node<'a>, struct_node: &Node<'a>) {
        let id = format!("{}::{}", self.file_id, name);
        let span = GoParser::node_to_span(spec_node);
        let visibility = GoParser::classify_visibility(name);

        let mut embedded_fields = Vec::new();
        let mut field_names = Vec::new();

        if let Some(field_list) = struct_node
            .child_by_field_name("fields")
            .or_else(|| self.find_child_by_kind(struct_node, "field_declaration_list"))
        {
            let mut cursor = field_list.walk();
            for field in field_list.children(&mut cursor) {
                if field.kind() == "field_declaration" {
                    // Check if this field declaration is embedded or named
                    let mut has_named_field = false;
                    let mut f_cursor = field.walk();
                    for f_child in field.children(&mut f_cursor) {
                        if f_child.kind() == "field_identifier" {
                            field_names.push(self.node_text(&f_child).to_string());
                            has_named_field = true;
                        }
                    }

                    if !has_named_field {
                        // Embedded field (anonymous field)
                        // It may have `type` field or direct type child (type_identifier or pointer_type)
                        let mut embedded_name = String::new();
                        let type_child = field.child_by_field_name("type");
                        let target_node = type_child.as_ref().unwrap_or(&field);

                        let mut type_cursor = target_node.walk();
                        for sub in target_node.children(&mut type_cursor) {
                            match sub.kind() {
                                "type_identifier" => {
                                    embedded_name = self.node_text(&sub).to_string();
                                }
                                "qualified_type" => {
                                    embedded_name = self.node_text(&sub).to_string();
                                }
                                "pointer_type" => {
                                    let mut p_cursor = sub.walk();
                                    for p_sub in sub.children(&mut p_cursor) {
                                        if p_sub.kind() == "type_identifier"
                                            || p_sub.kind() == "qualified_type"
                                        {
                                            embedded_name = self.node_text(&p_sub).to_string();
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }

                        if embedded_name.is_empty() {
                            let text = self.node_text(&field).trim();
                            // Fallback: strip leading '*' or package prefixes
                            let clean = text.trim_start_matches('*');
                            if !clean.is_empty() && !clean.contains(' ') {
                                embedded_name = clean.to_string();
                            }
                        }

                        if !embedded_name.is_empty() {
                            let field_span = GoParser::node_to_span(&field);
                            embedded_fields.push(embedded_name.clone());

                            let dep = ParsedDependency::new(
                                id.clone(),
                                embedded_name,
                                DependencyKind::Extends,
                                field_span,
                            );
                            self.dependencies.push(dep);
                        }
                    }
                }
            }
        }

        let mut entity =
            EntityNode::new(id, name.to_string(), EntityKind::Struct, span, visibility)
                .with_doc_comments(self.pending_comments.clone());

        if !embedded_fields.is_empty() {
            entity = entity.with_metadata("embedded_fields", embedded_fields.join(", "));
            entity = entity.with_metadata("embeds", embedded_fields.join(", "));
        }
        if !field_names.is_empty() {
            entity = entity.with_metadata("fields", field_names.join(", "));
        }

        self.entities.push(entity);
    }

    fn extract_interface(&mut self, name: &str, spec_node: &Node<'a>, if_node: &Node<'a>) {
        let id = format!("{}::{}", self.file_id, name);
        let span = GoParser::node_to_span(spec_node);
        let visibility = GoParser::classify_visibility(name);

        let mut embedded_interfaces = Vec::new();

        // In interface_type, children can be method_elem / method_spec or embedded interfaces
        let mut cursor = if_node.walk();
        for child in if_node.children(&mut cursor) {
            match child.kind() {
                "method_elem" | "method_spec" => {
                    let method_name = child
                        .child_by_field_name("name")
                        .or_else(|| self.find_child_by_kind(&child, "field_identifier"))
                        .map(|n| self.node_text(&n))
                        .unwrap_or("method");

                    let method_id = format!("{}::{}::{}", self.file_id, name, method_name);
                    let m_span = GoParser::node_to_span(&child);
                    let m_visibility = GoParser::classify_visibility(method_name);

                    let mut m_entity = EntityNode::new(
                        method_id,
                        method_name.to_string(),
                        EntityKind::Method,
                        m_span,
                        m_visibility,
                    )
                    .with_metadata("interface", name.to_string());

                    if let Some(params) = child.child_by_field_name("parameters") {
                        m_entity = m_entity
                            .with_metadata("parameters", self.node_text(&params).to_string());
                    }
                    if let Some(result) = child.child_by_field_name("result") {
                        m_entity =
                            m_entity.with_metadata("result", self.node_text(&result).to_string());
                    }

                    self.entities.push(m_entity);
                }
                "type_elem" | "interface_elem" => {
                    let mut embedded_name = String::new();
                    let mut elem_cursor = child.walk();
                    for elem_child in child.children(&mut elem_cursor) {
                        if elem_child.kind() == "type_identifier"
                            || elem_child.kind() == "qualified_type"
                        {
                            embedded_name = self.node_text(&elem_child).trim().to_string();
                            break;
                        }
                    }
                    if embedded_name.is_empty() {
                        embedded_name = self.node_text(&child).trim().to_string();
                    }
                    if !embedded_name.is_empty() {
                        let if_span = GoParser::node_to_span(&child);
                        embedded_interfaces.push(embedded_name.clone());

                        let dep = ParsedDependency::new(
                            id.clone(),
                            embedded_name,
                            DependencyKind::Extends,
                            if_span,
                        );
                        self.dependencies.push(dep);
                    }
                }
                "type_identifier" | "qualified_type" => {
                    // Embedded interface
                    let embedded_name = self.node_text(&child).trim().to_string();
                    if !embedded_name.is_empty() {
                        let if_span = GoParser::node_to_span(&child);
                        embedded_interfaces.push(embedded_name.clone());

                        let dep = ParsedDependency::new(
                            id.clone(),
                            embedded_name,
                            DependencyKind::Extends,
                            if_span,
                        );
                        self.dependencies.push(dep);
                    }
                }
                _ => {}
            }
        }

        let mut entity = EntityNode::new(
            id,
            name.to_string(),
            EntityKind::Interface,
            span,
            visibility,
        )
        .with_doc_comments(self.pending_comments.clone());

        if !embedded_interfaces.is_empty() {
            entity = entity.with_metadata("embedded_interfaces", embedded_interfaces.join(", "));
            entity = entity.with_metadata("embeds", embedded_interfaces.join(", "));
        }

        self.entities.push(entity);
    }

    // -------------------------------------------------------------------------
    // Constants and Variables
    // -------------------------------------------------------------------------
    fn extract_const_declaration(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "comment" => {
                    let cleaned = self.clean_comment(self.node_text(&child));
                    if !cleaned.is_empty() {
                        self.pending_comments.push(cleaned);
                    }
                }
                "const_spec" => {
                    self.extract_value_spec(&child, true);
                    self.clear_pending();
                }
                "const_spec_list" => {
                    let mut list_cursor = child.walk();
                    for inner in child.children(&mut list_cursor) {
                        if inner.kind() == "comment" {
                            let cleaned = self.clean_comment(self.node_text(&inner));
                            if !cleaned.is_empty() {
                                self.pending_comments.push(cleaned);
                            }
                        } else if inner.kind() == "const_spec" {
                            self.extract_value_spec(&inner, true);
                            self.clear_pending();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_var_declaration(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "comment" => {
                    let cleaned = self.clean_comment(self.node_text(&child));
                    if !cleaned.is_empty() {
                        self.pending_comments.push(cleaned);
                    }
                }
                "var_spec" => {
                    self.extract_value_spec(&child, false);
                    self.clear_pending();
                }
                "var_spec_list" => {
                    let mut list_cursor = child.walk();
                    for inner in child.children(&mut list_cursor) {
                        if inner.kind() == "comment" {
                            let cleaned = self.clean_comment(self.node_text(&inner));
                            if !cleaned.is_empty() {
                                self.pending_comments.push(cleaned);
                            }
                        } else if inner.kind() == "var_spec" {
                            self.extract_value_spec(&inner, false);
                            self.clear_pending();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_value_spec(&mut self, spec_node: &Node<'a>, is_const: bool) {
        let mut names = Vec::new();
        let mut cursor = spec_node.walk();
        for child in spec_node.children(&mut cursor) {
            if child.kind() == "identifier" {
                names.push((
                    self.node_text(&child).to_string(),
                    GoParser::node_to_span(&child),
                ));
            }
        }

        let type_text = spec_node
            .child_by_field_name("type")
            .map(|n| self.node_text(&n).to_string());
        let value_text = spec_node
            .child_by_field_name("value")
            .map(|n| self.node_text(&n).to_string());

        for (name, ident_span) in names {
            let id = format!("{}::{}", self.file_id, name);
            let visibility = GoParser::classify_visibility(&name);

            let mut entity =
                EntityNode::new(id, name, EntityKind::Variable, ident_span, visibility)
                    .with_doc_comments(self.pending_comments.clone());

            if is_const {
                entity = entity.with_metadata("constant", "true");
            } else {
                entity = entity.with_metadata("variable", "true");
            }

            if let Some(ref t) = type_text {
                entity = entity.with_metadata("type", t.clone());
            }
            if let Some(ref v) = value_text {
                entity = entity.with_metadata("value", v.clone());
            }

            self.entities.push(entity);
        }
    }
}
