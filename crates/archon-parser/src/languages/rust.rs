//! Rust Tree-Sitter parser implementation.
//!
//! Extracts AST declarations ([`EntityNode`]), `use` dependencies ([`ParsedDependency`]),
//! `mod` declarations, structs, enums, traits, `impl` blocks (inherent and trait implementations),
//! functions, type aliases, constants, and statics. Supports visibility modifiers (`pub`, `pub(crate)`,
//! `pub(super)`, `pub(in ...)`), doc comments, incremental CST re-parsing, and syntax error resilience.

use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

use super::{LanguageParser, ParseResult, ParsedDependency, ParserDiagnostic};
use crate::error::ParserError;

/// Parser for Rust source files (`.rs`).
#[derive(Debug, Default, Clone)]
pub struct RustParser;

impl RustParser {
    /// Creates a new `RustParser`.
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

    /// Classifies symbol visibility based on Rust visibility modifier text:
    /// - `pub` -> [`Visibility::Public`]
    /// - `pub(crate)`, `pub(super)`, `pub(in ...)`, `pub(self)` -> [`Visibility::Internal`]
    /// - Empty / unannotated -> [`Visibility::Private`]
    pub fn classify_visibility(text: &str) -> Visibility {
        let trimmed = text.trim();
        if trimmed == "pub" {
            Visibility::Public
        } else if trimmed.starts_with("pub(") && trimmed.ends_with(')') {
            Visibility::Internal
        } else if trimmed.starts_with("pub") {
            Visibility::Public
        } else {
            Visibility::Private
        }
    }

    /// Extracts visibility from an AST node given the source code.
    pub fn extract_visibility_from_node(node: &Node<'_>, source: &str) -> Visibility {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "visibility_modifier" {
                let text = crate::error::safe_node_text(source, &child);
                return Self::classify_visibility(text);
            }
        }
        Visibility::Private
    }

    /// Cleans doc comments and block comments, stripping comment markers and leading/trailing whitespace.
    pub fn clean_comment(raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.starts_with("///") {
            trimmed.trim_start_matches("///").trim().to_string()
        } else if trimmed.starts_with("//!") {
            trimmed.trim_start_matches("//!").trim().to_string()
        } else if (trimmed.starts_with("/**") || trimmed.starts_with("/*!"))
            && trimmed.ends_with("*/")
            && trimmed.len() >= 5
        {
            trimmed[3..trimmed.len() - 2].trim().to_string()
        } else if trimmed.starts_with("/*") && trimmed.ends_with("*/") && trimmed.len() >= 4 {
            trimmed[2..trimmed.len() - 2].trim().to_string()
        } else if trimmed.starts_with("//") {
            trimmed.trim_start_matches("//").trim().to_string()
        } else {
            trimmed.to_string()
        }
    }
}

impl LanguageParser for RustParser {
    fn language_id(&self) -> &'static str {
        "rust"
    }

    fn can_parse(&self, path: &Path) -> bool {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) => ext.eq_ignore_ascii_case("rs"),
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
        let language: tree_sitter::Language = tree_sitter_rust::LANGUAGE.into();
        parser
            .set_language(&language)
            .map_err(|err| ParserError::TreeSitterError(err.to_string()))?;

        let tree = parser
            .parse(source, old_tree)
            .ok_or_else(|| ParserError::SyntaxError {
                file: file_id.to_string(),
                message: "Tree-sitter parser returned empty tree".to_string(),
            })?;

        let mut extractor = RustExtractor::new(file_id, source);
        extractor.extract(tree.root_node());

        let result = ParseResult::new(file_id)
            .with_entities(extractor.entities)
            .with_dependencies(extractor.dependencies)
            .with_diagnostics(extractor.diagnostics)
            .with_tree(tree);

        Ok(result)
    }
}

/// Internal visitor extracting entities, dependencies, and diagnostics from Rust CST.
struct RustExtractor<'a> {
    file_id: &'a str,
    source: &'a str,
    entities: Vec<EntityNode>,
    dependencies: Vec<ParsedDependency>,
    diagnostics: Vec<ParserDiagnostic>,
    pending_comments: Vec<String>,
    pending_attributes: Vec<String>,
    module_path_stack: Vec<String>,
}

impl<'a> RustExtractor<'a> {
    fn new(file_id: &'a str, source: &'a str) -> Self {
        Self {
            file_id,
            source,
            entities: Vec::new(),
            dependencies: Vec::new(),
            diagnostics: Vec::new(),
            pending_comments: Vec::new(),
            pending_attributes: Vec::new(),
            module_path_stack: Vec::new(),
        }
    }

    fn node_text(&self, node: &Node<'_>) -> &'a str {
        crate::error::safe_node_text(self.source, node)
    }

    fn current_scope(&self) -> String {
        if self.module_path_stack.is_empty() {
            self.file_id.to_string()
        } else {
            format!("{}::{}", self.file_id, self.module_path_stack.join("::"))
        }
    }

    fn scoped_id(&self, name: &str) -> String {
        format!("{}::{}", self.current_scope(), name)
    }

    fn clear_pending(&mut self) {
        self.pending_comments.clear();
        self.pending_attributes.clear();
    }

    fn extract_visibility(&self, node: &Node<'a>) -> Visibility {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "visibility_modifier" {
                let text = self.node_text(&child).trim();
                return RustParser::classify_visibility(text);
            }
        }
        Visibility::Private
    }

    fn extract(&mut self, root: Node<'a>) {
        if root.has_error() {
            self.collect_diagnostics(root);
            if self.diagnostics.is_empty() {
                self.diagnostics.push(ParserDiagnostic::error(
                    "Syntax error in parsed source",
                    Some(RustParser::node_to_span(&root)),
                ));
            }
        }

        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            self.visit_item(child);
        }

        crate::error::deduplicate_diagnostics(&mut self.diagnostics);
    }

    fn collect_diagnostics(&mut self, node: Node<'a>) {
        if node.is_error() || node.is_missing() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error near: {:?}", self.node_text(&node).trim()),
                Some(RustParser::node_to_span(&node)),
            ));
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() {
                self.collect_diagnostics(child);
            }
        }
    }

    fn visit_item(&mut self, node: Node<'a>) {
        if node.is_error() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error in node: {:?}", self.node_text(&node).trim()),
                Some(RustParser::node_to_span(&node)),
            ));
            let mut cursor = node.walk();
            for inner in node.children(&mut cursor) {
                self.visit_item(inner);
            }
            return;
        }

        match node.kind() {
            "line_comment" | "block_comment" => {
                let cleaned = RustParser::clean_comment(self.node_text(&node));
                if !cleaned.is_empty() {
                    self.pending_comments.push(cleaned);
                }
            }
            "attribute_item" | "inner_attribute_item" => {
                let attr_text = self.node_text(&node).trim().to_string();
                self.pending_attributes.push(attr_text);
            }
            "use_declaration" => {
                self.extract_use_declaration(&node);
                self.clear_pending();
            }
            "extern_crate_declaration" => {
                self.extract_extern_crate(&node);
                self.clear_pending();
            }
            "mod_item" => {
                self.extract_mod_item(&node);
                self.clear_pending();
            }
            "struct_item" => {
                self.extract_struct(&node);
                self.clear_pending();
            }
            "union_item" => {
                self.extract_union(&node);
                self.clear_pending();
            }
            "enum_item" => {
                self.extract_enum(&node);
                self.clear_pending();
            }
            "trait_item" => {
                self.extract_trait(&node);
                self.clear_pending();
            }
            "impl_item" => {
                self.extract_impl(&node);
                self.clear_pending();
            }
            "function_item" => {
                self.extract_function(&node);
                self.clear_pending();
            }
            "type_item" => {
                self.extract_type_alias(&node);
                self.clear_pending();
            }
            "const_item" => {
                self.extract_const(&node);
                self.clear_pending();
            }
            "static_item" => {
                self.extract_static(&node);
                self.clear_pending();
            }
            "macro_definition" => {
                self.extract_macro_definition(&node);
                self.clear_pending();
            }
            "foreign_mod_item" => {
                self.extract_foreign_mod(&node);
                self.clear_pending();
            }
            "expression_statement" => {
                // Check if it wraps a top-level macro invocation or inner expression
                let mut cursor = node.walk();
                for inner in node.children(&mut cursor) {
                    if inner.kind() == "macro_invocation" {
                        self.extract_macro_invocation(&inner);
                    }
                }
                self.clear_pending();
            }
            "macro_invocation" => {
                self.extract_macro_invocation(&node);
                self.clear_pending();
            }
            _ => {
                if self.pending_attributes.is_empty() {
                    self.pending_comments.clear();
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Use Declarations & Tree Flattening
    // -------------------------------------------------------------------------

    fn extract_use_declaration(&mut self, node: &Node<'a>) {
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);
        let is_reexport = visibility != Visibility::Private;

        // Find argument node
        let arg_node = if let Some(arg) = node.child_by_field_name("argument") {
            Some(arg)
        } else {
            let mut cursor = node.walk();
            let found = node.children(&mut cursor).find(|child| {
                !matches!(
                    child.kind(),
                    "visibility_modifier" | "use" | ";" | "attribute_item" | "comment"
                )
            });
            found
        };

        if let Some(arg) = arg_node {
            self.flatten_use_tree(&arg, None, span, is_reexport);
        }
    }

    fn flatten_use_tree(
        &mut self,
        node: &Node<'a>,
        prefix: Option<String>,
        span: Span,
        is_reexport: bool,
    ) {
        match node.kind() {
            "scoped_use_list" => {
                let path_str = if let Some(path_node) = node.child_by_field_name("path") {
                    self.extract_path_text(&path_node)
                } else {
                    String::new()
                };

                let new_prefix = match (&prefix, path_str.is_empty()) {
                    (Some(p), false) => format!("{}::{}", p, path_str),
                    (Some(p), true) => p.clone(),
                    (None, false) => path_str,
                    (None, true) => String::new(),
                };

                if let Some(list_node) = node
                    .child_by_field_name("list")
                    .or_else(|| self.find_child_by_kind(node, "use_list"))
                {
                    let mut cursor = list_node.walk();
                    for child in list_node.children(&mut cursor) {
                        if !matches!(child.kind(), "{" | "}" | "," | "comment") {
                            let prefix_opt = if new_prefix.is_empty() {
                                None
                            } else {
                                Some(new_prefix.clone())
                            };
                            self.flatten_use_tree(&child, prefix_opt, span, is_reexport);
                        }
                    }
                }
            }
            "use_list" => {
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if !matches!(child.kind(), "{" | "}" | "," | "comment") {
                        self.flatten_use_tree(&child, prefix.clone(), span, is_reexport);
                    }
                }
            }
            "use_wildcard" => {
                let path_str = if let Some(path_node) = node.child_by_field_name("path") {
                    self.extract_path_text(&path_node)
                } else {
                    let mut cursor = node.walk();
                    let non_star = node.children(&mut cursor).find(|c| c.kind() != "*");
                    non_star
                        .map(|c| self.extract_path_text(&c))
                        .unwrap_or_default()
                };

                let full_target = match (&prefix, path_str.is_empty()) {
                    (Some(p), false) => format!("{}::{}", p, path_str),
                    (Some(p), true) => p.clone(),
                    (None, false) => path_str,
                    (None, true) => "*".to_string(),
                };

                let normalized_target = Self::normalize_path(&full_target);
                let dep = ParsedDependency::new(
                    self.file_id,
                    normalized_target,
                    DependencyKind::RuntimeImport,
                    span,
                )
                .with_symbols(vec!["*".to_string()])
                .with_reexport(is_reexport);

                self.dependencies.push(dep);
            }
            "use_as_clause" => {
                let path_str = if let Some(path_node) = node.child_by_field_name("path") {
                    self.extract_path_text(&path_node)
                } else {
                    String::new()
                };

                let alias_str = if let Some(alias_node) = node.child_by_field_name("alias") {
                    self.node_text(&alias_node).trim().to_string()
                } else {
                    String::new()
                };

                let full_target = match (&prefix, path_str.is_empty()) {
                    (Some(p), false) => format!("{}::{}", p, path_str),
                    (Some(p), true) => p.clone(),
                    (None, false) => path_str,
                    (None, true) => String::new(),
                };

                let normalized_target = Self::normalize_path(&full_target);
                let symbol = if !alias_str.is_empty() {
                    alias_str
                } else {
                    Self::leaf_symbol(&normalized_target)
                };

                let dep = ParsedDependency::new(
                    self.file_id,
                    normalized_target,
                    DependencyKind::RuntimeImport,
                    span,
                )
                .with_symbols(vec![symbol])
                .with_reexport(is_reexport);

                self.dependencies.push(dep);
            }
            "self" => {
                let full_target = prefix.unwrap_or_else(|| "self".to_string());
                let normalized_target = Self::normalize_path(&full_target);

                let dep = ParsedDependency::new(
                    self.file_id,
                    normalized_target,
                    DependencyKind::RuntimeImport,
                    span,
                )
                .with_symbols(vec!["self".to_string()])
                .with_reexport(is_reexport);

                self.dependencies.push(dep);
            }
            "scoped_identifier" => {
                let raw_path = self.extract_path_text(node);
                let full_target = match &prefix {
                    Some(p) => format!("{}::{}", p, raw_path),
                    None => raw_path,
                };

                let normalized_target = Self::normalize_path(&full_target);
                let leaf = Self::leaf_symbol(&normalized_target);

                let dep = ParsedDependency::new(
                    self.file_id,
                    normalized_target,
                    DependencyKind::RuntimeImport,
                    span,
                )
                .with_symbols(vec![leaf])
                .with_reexport(is_reexport);

                self.dependencies.push(dep);
            }
            "identifier" | "crate" | "super" => {
                let name = self.node_text(node).trim().to_string();
                let full_target = match &prefix {
                    Some(p) => format!("{}::{}", p, name),
                    None => name.clone(),
                };

                let normalized_target = Self::normalize_path(&full_target);
                let dep = ParsedDependency::new(
                    self.file_id,
                    normalized_target,
                    DependencyKind::RuntimeImport,
                    span,
                )
                .with_symbols(vec![name])
                .with_reexport(is_reexport);

                self.dependencies.push(dep);
            }
            _ => {
                // Fallback for compound or unexpected constructs: treat raw text as path
                let raw = self.node_text(node).trim().to_string();
                if !raw.is_empty() {
                    let full_target = match &prefix {
                        Some(p) => format!("{}::{}", p, raw),
                        None => raw,
                    };
                    let normalized = Self::normalize_path(&full_target);
                    let leaf = Self::leaf_symbol(&normalized);
                    let dep = ParsedDependency::new(
                        self.file_id,
                        normalized,
                        DependencyKind::RuntimeImport,
                        span,
                    )
                    .with_symbols(vec![leaf])
                    .with_reexport(is_reexport);
                    self.dependencies.push(dep);
                }
            }
        }
    }

    fn extract_path_text(&self, node: &Node<'a>) -> String {
        self.node_text(node).trim().to_string()
    }

    fn normalize_path(path: &str) -> String {
        let trimmed = path.trim();
        let stripped = trimmed.trim_start_matches("::");
        stripped.to_string()
    }

    fn leaf_symbol(path: &str) -> String {
        if let Some(pos) = path.rfind("::") {
            path[pos + 2..].to_string()
        } else {
            path.to_string()
        }
    }

    fn extract_extern_crate(&mut self, node: &Node<'a>) {
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);
        let is_reexport = visibility != Visibility::Private;

        if let Some(name_node) = node.child_by_field_name("name") {
            let crate_name = self.node_text(&name_node).trim().to_string();
            let dep = ParsedDependency::new(
                self.file_id,
                crate_name.clone(),
                DependencyKind::RuntimeImport,
                span,
            )
            .with_symbols(vec![crate_name])
            .with_reexport(is_reexport);
            self.dependencies.push(dep);
        }
    }

    // -------------------------------------------------------------------------
    // Module Declarations
    // -------------------------------------------------------------------------

    fn extract_mod_item(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "anonymous_mod".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let is_inline = node.child_by_field_name("body").is_some();

        let mut entity = EntityNode::new(id, name.clone(), EntityKind::Module, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        if is_inline {
            entity = entity.with_metadata("inline", "true");
        } else {
            entity = entity.with_metadata("inline", "false");
        }

        self.entities.push(entity);

        // If inline module, recurse into body with updated module scope
        if let Some(body) = node.child_by_field_name("body") {
            self.module_path_stack.push(name);
            let mut cursor = body.walk();
            for inner in body.children(&mut cursor) {
                self.visit_item(inner);
            }
            self.module_path_stack.pop();
        }
    }

    // -------------------------------------------------------------------------
    // Structs, Unions & Enums
    // -------------------------------------------------------------------------

    fn extract_struct(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "AnonymousStruct".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Struct, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        if let Some(type_params) = node.child_by_field_name("type_parameters") {
            entity = entity.with_metadata("type_parameters", self.node_text(&type_params).trim());
        }

        if !self.pending_attributes.is_empty() {
            entity = entity.with_metadata("attributes", self.pending_attributes.join(", "));
        }

        self.entities.push(entity);
    }

    fn extract_union(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "AnonymousUnion".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Struct, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("union", "true");

        if let Some(type_params) = node.child_by_field_name("type_parameters") {
            entity = entity.with_metadata("type_parameters", self.node_text(&type_params).trim());
        }

        self.entities.push(entity);
    }

    fn extract_enum(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "AnonymousEnum".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Enum, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        if let Some(type_params) = node.child_by_field_name("type_parameters") {
            entity = entity.with_metadata("type_parameters", self.node_text(&type_params).trim());
        }

        // Collect enum variant names
        if let Some(body) = node.child_by_field_name("body") {
            let mut variants = Vec::new();
            let mut cursor = body.walk();
            for child in body.children(&mut cursor) {
                if child.kind() == "enum_variant" {
                    if let Some(v_name) = child.child_by_field_name("name") {
                        variants.push(self.node_text(&v_name).trim().to_string());
                    }
                }
            }
            if !variants.is_empty() {
                entity = entity.with_metadata("variants", variants.join(", "));
            }
        }

        if !self.pending_attributes.is_empty() {
            entity = entity.with_metadata("attributes", self.pending_attributes.join(", "));
        }

        self.entities.push(entity);
    }

    // -------------------------------------------------------------------------
    // Traits
    // -------------------------------------------------------------------------

    fn extract_trait(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "AnonymousTrait".to_string());

        let trait_id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(
            trait_id.clone(),
            name.clone(),
            EntityKind::Interface,
            span,
            visibility,
        )
        .with_doc_comments(self.pending_comments.clone());

        if let Some(type_params) = node.child_by_field_name("type_parameters") {
            entity = entity.with_metadata("type_parameters", self.node_text(&type_params).trim());
        }

        self.entities.push(entity);

        // Extract methods inside trait definition
        if let Some(body) = node.child_by_field_name("body") {
            let mut cursor = body.walk();
            let mut method_comments = Vec::new();

            for child in body.children(&mut cursor) {
                match child.kind() {
                    "line_comment" | "block_comment" => {
                        let cleaned = RustParser::clean_comment(self.node_text(&child));
                        if !cleaned.is_empty() {
                            method_comments.push(cleaned);
                        }
                    }
                    "function_signature_item" | "function_item" => {
                        let method_name = child
                            .child_by_field_name("name")
                            .map(|n| self.node_text(&n).trim().to_string())
                            .unwrap_or_else(|| "anonymous_fn".to_string());

                        let method_id = format!("{}::{}", trait_id, method_name);
                        let method_span = RustParser::node_to_span(&child);

                        let mut method_entity = EntityNode::new(
                            method_id,
                            method_name,
                            EntityKind::Method,
                            method_span,
                            Visibility::Public,
                        )
                        .with_doc_comments(method_comments.clone())
                        .with_metadata("trait", name.clone());

                        if let Some(params) = child.child_by_field_name("parameters") {
                            method_entity = method_entity
                                .with_metadata("parameters", self.node_text(&params).trim());
                        }
                        if let Some(ret) = child.child_by_field_name("return_type") {
                            method_entity = method_entity
                                .with_metadata("return_type", self.node_text(&ret).trim());
                        }

                        self.entities.push(method_entity);
                        method_comments.clear();
                    }
                    _ => {
                        method_comments.clear();
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Impl Blocks (Inherent & Trait Implementations)
    // -------------------------------------------------------------------------

    fn extract_impl(&mut self, node: &Node<'a>) {
        let impl_span = RustParser::node_to_span(node);

        let trait_node = node.child_by_field_name("trait");
        let type_node = node.child_by_field_name("type");

        let base_type_name = type_node
            .as_ref()
            .map(|t| self.extract_base_type_name(t))
            .unwrap_or_else(|| "UnknownType".to_string());

        let full_type_text = type_node
            .as_ref()
            .map(|t| self.node_text(t).trim().to_string())
            .unwrap_or_default();

        let type_id = self.scoped_id(&base_type_name);

        // If this is a trait implementation: emit DependencyKind::Implements relation
        let trait_name = if let Some(tr) = trait_node {
            let tr_name = self.extract_trait_name(&tr);
            let dep = ParsedDependency::new(
                type_id.clone(),
                tr_name.clone(),
                DependencyKind::Implements,
                impl_span,
            )
            .with_symbols(vec![tr_name.clone()]);

            self.dependencies.push(dep);
            Some(tr_name)
        } else {
            None
        };

        // Extract methods inside the impl body
        if let Some(body) = node.child_by_field_name("body") {
            let mut cursor = body.walk();
            let mut method_comments = Vec::new();

            for child in body.children(&mut cursor) {
                match child.kind() {
                    "line_comment" | "block_comment" => {
                        let cleaned = RustParser::clean_comment(self.node_text(&child));
                        if !cleaned.is_empty() {
                            method_comments.push(cleaned);
                        }
                    }
                    "function_item" => {
                        let method_name = child
                            .child_by_field_name("name")
                            .map(|n| self.node_text(&n).trim().to_string())
                            .unwrap_or_else(|| "anonymous_method".to_string());

                        let method_id = format!(
                            "{}::{}::{}",
                            self.current_scope(),
                            base_type_name,
                            method_name
                        );
                        let method_span = RustParser::node_to_span(&child);

                        // Trait implementation methods are public by definition;
                        // inherent implementation methods observe visibility qualifiers.
                        let visibility = if trait_name.is_some() {
                            Visibility::Public
                        } else {
                            self.extract_visibility(&child)
                        };

                        let mut method_entity = EntityNode::new(
                            method_id,
                            method_name,
                            EntityKind::Method,
                            method_span,
                            visibility,
                        )
                        .with_doc_comments(method_comments.clone())
                        .with_metadata("associated_type", base_type_name.clone())
                        .with_metadata("type_signature", full_type_text.clone());

                        if let Some(tr) = &trait_name {
                            method_entity = method_entity.with_metadata("trait", tr.clone());
                        }

                        // Check async / const / unsafe qualifiers
                        let mut inner_cursor = child.walk();
                        for inner in child.children(&mut inner_cursor) {
                            match inner.kind() {
                                "async" => {
                                    method_entity = method_entity.with_metadata("async", "true");
                                }
                                "const" => {
                                    method_entity = method_entity.with_metadata("const", "true");
                                }
                                "unsafe" => {
                                    method_entity = method_entity.with_metadata("unsafe", "true");
                                }
                                _ => {}
                            }
                        }

                        if let Some(params) = child.child_by_field_name("parameters") {
                            method_entity = method_entity
                                .with_metadata("parameters", self.node_text(&params).trim());
                        }
                        if let Some(ret) = child.child_by_field_name("return_type") {
                            method_entity = method_entity
                                .with_metadata("return_type", self.node_text(&ret).trim());
                        }

                        self.entities.push(method_entity);
                        method_comments.clear();
                    }
                    _ => {
                        method_comments.clear();
                    }
                }
            }
        }
    }

    fn extract_base_type_name(&self, node: &Node<'a>) -> String {
        match node.kind() {
            "type_identifier" => self.node_text(node).trim().to_string(),
            "generic_type" => {
                if let Some(inner) = node.child_by_field_name("type") {
                    self.extract_base_type_name(&inner)
                } else {
                    self.node_text(node).trim().to_string()
                }
            }
            "scoped_type_identifier" => {
                if let Some(name_child) = node.child_by_field_name("name") {
                    self.node_text(&name_child).trim().to_string()
                } else {
                    self.node_text(node).trim().to_string()
                }
            }
            "reference_type" => {
                if let Some(inner) = node.child_by_field_name("type") {
                    self.extract_base_type_name(&inner)
                } else {
                    self.node_text(node).trim().to_string()
                }
            }
            _ => self.node_text(node).trim().to_string(),
        }
    }

    fn extract_trait_name(&self, node: &Node<'a>) -> String {
        self.node_text(node).trim().to_string()
    }

    // -------------------------------------------------------------------------
    // Functions, Type Aliases, Constants & Statics
    // -------------------------------------------------------------------------

    fn extract_function(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "anonymous_fn".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Function, span, visibility)
            .with_doc_comments(self.pending_comments.clone());

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "async" => {
                    entity = entity.with_metadata("async", "true");
                }
                "const" => {
                    entity = entity.with_metadata("const", "true");
                }
                "unsafe" => {
                    entity = entity.with_metadata("unsafe", "true");
                }
                _ => {}
            }
        }

        if let Some(type_params) = node.child_by_field_name("type_parameters") {
            entity = entity.with_metadata("type_parameters", self.node_text(&type_params).trim());
        }
        if let Some(params) = node.child_by_field_name("parameters") {
            entity = entity.with_metadata("parameters", self.node_text(&params).trim());
        }
        if let Some(ret) = node.child_by_field_name("return_type") {
            entity = entity.with_metadata("return_type", self.node_text(&ret).trim());
        }

        if !self.pending_attributes.is_empty() {
            entity = entity.with_metadata("attributes", self.pending_attributes.join(", "));
        }

        self.entities.push(entity);
    }

    fn extract_type_alias(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "AnonymousType".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Interface, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("type_alias", "true");

        if let Some(type_params) = node.child_by_field_name("type_parameters") {
            entity = entity.with_metadata("type_parameters", self.node_text(&type_params).trim());
        }
        if let Some(aliased) = node.child_by_field_name("type") {
            entity = entity.with_metadata("aliased_type", self.node_text(&aliased).trim());
        }

        self.entities.push(entity);
    }

    fn extract_const(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "ANONYMOUS_CONST".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Variable, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("const", "true");

        if let Some(t) = node.child_by_field_name("type") {
            entity = entity.with_metadata("type", self.node_text(&t).trim());
        }
        if let Some(v) = node.child_by_field_name("value") {
            entity = entity.with_metadata("value", self.node_text(&v).trim());
        }

        self.entities.push(entity);
    }

    fn extract_static(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "ANONYMOUS_STATIC".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);
        let visibility = self.extract_visibility(node);

        let mut entity = EntityNode::new(id, name, EntityKind::Variable, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("static", "true");

        if let Some(t) = node.child_by_field_name("type") {
            entity = entity.with_metadata("type", self.node_text(&t).trim());
        }
        if let Some(v) = node.child_by_field_name("value") {
            entity = entity.with_metadata("value", self.node_text(&v).trim());
        }

        self.entities.push(entity);
    }

    fn extract_macro_definition(&mut self, node: &Node<'a>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n).trim().to_string())
            .unwrap_or_else(|| "anonymous_macro".to_string());

        let id = self.scoped_id(&name);
        let span = RustParser::node_to_span(node);

        let is_exported = self
            .pending_attributes
            .iter()
            .any(|a| a.contains("macro_export"));
        let visibility = if is_exported {
            Visibility::Public
        } else {
            Visibility::Internal
        };

        let entity = EntityNode::new(id, name, EntityKind::Function, span, visibility)
            .with_doc_comments(self.pending_comments.clone())
            .with_metadata("macro_rules", "true");

        self.entities.push(entity);
    }

    fn extract_foreign_mod(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "declaration_list" {
                let mut inner_cursor = child.walk();
                for decl in child.children(&mut inner_cursor) {
                    if decl.kind() == "function_signature_item" || decl.kind() == "function_item" {
                        self.extract_function(&decl);
                    }
                }
            }
        }
    }

    fn extract_macro_invocation(&mut self, node: &Node<'a>) {
        if let Some(macro_node) = node.child_by_field_name("macro") {
            let macro_name = self.node_text(&macro_node).trim().to_string();
            let span = RustParser::node_to_span(node);
            let dep =
                ParsedDependency::new(self.file_id, macro_name.clone(), DependencyKind::Call, span)
                    .with_symbols(vec![macro_name]);
            self.dependencies.push(dep);
        }
    }

    fn find_child_by_kind(&self, node: &Node<'a>, kind: &str) -> Option<Node<'a>> {
        let mut cursor = node.walk();
        let res = node
            .children(&mut cursor)
            .find(|child| child.kind() == kind);
        res
    }
}
