//! Python Tree-Sitter parser implementation.
//!
//! Extracts AST declarations ([`EntityNode`]), import dependencies ([`ParsedDependency`]),
//! decorators, class inheritance, docstrings, and `__all__` export lists across `.py` and `.pyi` files.
//! Supports absolute, relative, aliased, star imports, `TYPE_CHECKING` guards, async routines,
//! and incremental CST re-parsing with non-fatal syntax error resilience.

use std::collections::HashSet;
use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};

use super::{LanguageParser, ParseResult, ParsedDependency, ParserDiagnostic};
use crate::error::ParserError;

/// Parser for Python source files (`.py`) and typing stubs (`.pyi`).
#[derive(Debug, Default, Clone)]
pub struct PythonParser;

impl PythonParser {
    /// Creates a new `PythonParser`.
    pub fn new() -> Self {
        Self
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

    /// Strips surrounding string quotes and prefixes from a Python string literal.
    pub fn clean_string(raw: &str) -> String {
        let trimmed = raw.trim();
        let stripped_prefix = if let Some(stripped) = trimmed
            .strip_prefix("r\"\"\"")
            .or_else(|| trimmed.strip_prefix("R\"\"\""))
            .or_else(|| trimmed.strip_prefix("u\"\"\""))
            .or_else(|| trimmed.strip_prefix("U\"\"\""))
            .or_else(|| trimmed.strip_prefix("f\"\"\""))
            .or_else(|| trimmed.strip_prefix("F\"\"\""))
            .or_else(|| trimmed.strip_prefix("b\"\"\""))
            .or_else(|| trimmed.strip_prefix("B\"\"\""))
        {
            format!("\"\"\"{}", stripped)
        } else if let Some(stripped) = trimmed
            .strip_prefix("r'''")
            .or_else(|| trimmed.strip_prefix("R'''"))
            .or_else(|| trimmed.strip_prefix("u'''"))
            .or_else(|| trimmed.strip_prefix("U'''"))
            .or_else(|| trimmed.strip_prefix("f'''"))
            .or_else(|| trimmed.strip_prefix("F'''"))
            .or_else(|| trimmed.strip_prefix("b'''"))
            .or_else(|| trimmed.strip_prefix("B'''"))
        {
            format!("'''{}", stripped)
        } else if let Some(stripped) = trimmed
            .strip_prefix('r')
            .or_else(|| trimmed.strip_prefix('R'))
            .or_else(|| trimmed.strip_prefix('u'))
            .or_else(|| trimmed.strip_prefix('U'))
            .or_else(|| trimmed.strip_prefix('f'))
            .or_else(|| trimmed.strip_prefix('F'))
            .or_else(|| trimmed.strip_prefix('b'))
            .or_else(|| trimmed.strip_prefix('B'))
        {
            stripped.to_string()
        } else {
            trimmed.to_string()
        };

        let s = stripped_prefix.trim();
        if ((s.starts_with("\"\"\"") && s.ends_with("\"\"\""))
            || (s.starts_with("'''") && s.ends_with("'''")))
            && s.len() >= 6
        {
            s[3..s.len() - 3].trim().to_string()
        } else if ((s.starts_with('"') && s.ends_with('"'))
            || (s.starts_with('\'') && s.ends_with('\'')))
            && s.len() >= 2
        {
            s[1..s.len() - 1].trim().to_string()
        } else {
            s.to_string()
        }
    }
}

impl LanguageParser for PythonParser {
    fn language_id(&self) -> &'static str {
        "python"
    }

    fn can_parse(&self, path: &Path) -> bool {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) => matches!(ext.to_ascii_lowercase().as_str(), "py" | "pyi"),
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
        let language: tree_sitter::Language = tree_sitter_python::LANGUAGE.into();
        parser
            .set_language(&language)
            .map_err(|err| ParserError::TreeSitterError(err.to_string()))?;

        let tree = parser
            .parse(source, old_tree)
            .ok_or_else(|| ParserError::SyntaxError {
                file: file_id.to_string(),
                message: "Tree-sitter parser returned empty tree".to_string(),
            })?;

        let mut extractor = PythonExtractor::new(file_id, source);
        extractor.extract(tree.root_node());

        let result = ParseResult::new(file_id)
            .with_entities(extractor.entities)
            .with_dependencies(extractor.dependencies)
            .with_diagnostics(extractor.diagnostics)
            .with_tree(tree);

        Ok(result)
    }
}

/// Internal visitor extracting entities, dependencies, and diagnostics from Python CST.
struct PythonExtractor<'a> {
    file_id: &'a str,
    source: &'a str,
    entities: Vec<EntityNode>,
    dependencies: Vec<ParsedDependency>,
    diagnostics: Vec<ParserDiagnostic>,
    exported_names: HashSet<String>,
    has_explicit_all: bool,
    pending_comments: Vec<String>,
    in_type_checking: bool,
}

impl<'a> PythonExtractor<'a> {
    fn new(file_id: &'a str, source: &'a str) -> Self {
        Self {
            file_id,
            source,
            entities: Vec::new(),
            dependencies: Vec::new(),
            diagnostics: Vec::new(),
            exported_names: HashSet::new(),
            has_explicit_all: false,
            pending_comments: Vec::new(),
            in_type_checking: false,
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

    fn has_child_of_kind(&self, node: &Node<'a>, kind: &str) -> bool {
        self.find_child_by_kind(node, kind).is_some()
    }

    fn clean_comment(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.starts_with('#') {
            trimmed.trim_start_matches('#').trim().to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn clear_pending(&mut self) {
        self.pending_comments.clear();
    }

    fn extract(&mut self, root: Node<'a>) {
        // Collect syntax error diagnostics if tree has errors
        if root.has_error() {
            self.collect_diagnostics(root);
            if self.diagnostics.is_empty() {
                self.diagnostics.push(ParserDiagnostic::error(
                    "Syntax error in parsed source",
                    Some(PythonParser::node_to_span(&root)),
                ));
            }
        }

        // Check for module-level docstring
        self.extract_module_docstring(&root);

        // Visit top-level statements
        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            self.visit_top_level_node(child);
        }

        // Scan for dynamic imports (importlib.import_module, __import__)
        self.scan_calls_recursively(root);

        // Reconcile visibility and re-exports when __all__ is present
        if self.has_explicit_all {
            for entity in &mut self.entities {
                if entity.name == "__all__" || entity.kind == EntityKind::Module {
                    continue;
                }
                // Only reconcile top-level entities
                if entity.id == format!("{}::{}", self.file_id, entity.name) {
                    if self.exported_names.contains(&entity.name) {
                        entity.visibility = Visibility::Public;
                        entity
                            .metadata
                            .insert("exported".to_string(), "true".to_string());
                    } else if !entity.name.starts_with('_') {
                        entity.visibility = Visibility::Internal;
                    }
                }
            }

            for dep in &mut self.dependencies {
                if dep.symbols.iter().any(|s| self.exported_names.contains(s)) {
                    dep.is_reexport = true;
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
                Some(PythonParser::node_to_span(&node)),
            ));
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() {
                self.collect_diagnostics(child);
            }
        }
    }

    fn extract_module_docstring(&mut self, root: &Node<'a>) {
        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            if child.kind() == "comment" {
                continue;
            }
            if child.kind() == "expression_statement" {
                if let Some(str_node) = self.find_child_by_kind(&child, "string") {
                    let doc = PythonParser::clean_string(self.node_text(&str_node));
                    if !doc.is_empty() {
                        let module_name = Path::new(self.file_id)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(self.file_id);
                        let span = PythonParser::node_to_span(&str_node);
                        let module_entity = EntityNode::new(
                            self.file_id,
                            module_name,
                            EntityKind::Module,
                            span,
                            Visibility::Public,
                        )
                        .with_doc_comments(vec![doc]);
                        self.entities.push(module_entity);
                    }
                }
            }
            break;
        }
    }

    fn visit_top_level_node(&mut self, node: Node<'a>) {
        if node.is_error() || node.is_missing() {
            self.diagnostics.push(ParserDiagnostic::error(
                format!("Syntax error near: {:?}", self.node_text(&node).trim()),
                Some(PythonParser::node_to_span(&node)),
            ));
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
            "import_statement" => {
                self.extract_import_statement(&node);
                self.clear_pending();
            }
            "import_from_statement" => {
                self.extract_import_from_statement(&node);
                self.clear_pending();
            }
            "if_statement" => {
                self.visit_if_statement(&node);
                self.clear_pending();
            }
            "decorated_definition" => {
                self.visit_decorated_definition(&node);
                self.clear_pending();
            }
            "class_definition" => {
                self.extract_class(&node, Vec::new());
                self.clear_pending();
            }
            "function_definition" => {
                self.extract_function(&node, Vec::new(), false);
                self.clear_pending();
            }
            "expression_statement" => {
                self.inspect_expression_statement(&node);
                self.clear_pending();
            }
            "try_statement" => {
                self.visit_try_statement(&node);
                self.clear_pending();
            }
            _ => {
                self.pending_comments.clear();
            }
        }
    }

    // -------------------------------------------------------------------------
    // Imports Extraction
    // -------------------------------------------------------------------------

    fn extract_import_statement(&mut self, node: &Node<'a>) {
        let kind = if self.in_type_checking {
            DependencyKind::TypeOnlyImport
        } else {
            DependencyKind::RuntimeImport
        };

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "dotted_name" => {
                    let target = self.node_text(&child).to_string();
                    let dep_span = PythonParser::node_to_span(&child);
                    let dep = ParsedDependency::new(self.file_id, target.clone(), kind, dep_span)
                        .with_symbols(vec![target]);
                    self.dependencies.push(dep);
                }
                "aliased_import" => {
                    let mut name = String::new();
                    let mut alias = String::new();
                    let mut seen_as = false;

                    let mut inner_cursor = child.walk();
                    for part in child.children(&mut inner_cursor) {
                        if part.kind() == "dotted_name" || part.kind() == "identifier" {
                            if !seen_as && name.is_empty() {
                                name = self.node_text(&part).to_string();
                            } else if seen_as && alias.is_empty() {
                                alias = self.node_text(&part).to_string();
                            }
                        } else if part.kind() == "as" {
                            seen_as = true;
                        }
                    }

                    if !name.is_empty() {
                        let sym = if !alias.is_empty() {
                            alias
                        } else {
                            name.clone()
                        };
                        let dep_span = PythonParser::node_to_span(&child);
                        let dep = ParsedDependency::new(self.file_id, name, kind, dep_span)
                            .with_symbols(vec![sym]);
                        self.dependencies.push(dep);
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_import_from_statement(&mut self, node: &Node<'a>) {
        let span = PythonParser::node_to_span(node);
        let kind = if self.in_type_checking {
            DependencyKind::TypeOnlyImport
        } else {
            DependencyKind::RuntimeImport
        };

        let mut target_module = String::new();
        let mut symbols = Vec::new();
        let mut seen_import = false;

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "import" {
                seen_import = true;
                continue;
            }

            if !seen_import {
                // Before `import`: could be `dotted_name` or `relative_import`
                if child.kind() == "dotted_name" || child.kind() == "relative_import" {
                    target_module = self.node_text(&child).to_string();
                }
            } else {
                // After `import`: imported names, parenthesized lists, wildcard
                self.extract_import_from_symbols(&child, &mut symbols);
            }
        }

        if !target_module.is_empty() {
            let dep = ParsedDependency::new(self.file_id, target_module, kind, span)
                .with_symbols(symbols);
            self.dependencies.push(dep);
        }
    }

    fn extract_import_from_symbols(&self, node: &Node<'a>, symbols: &mut Vec<String>) {
        match node.kind() {
            "dotted_name" | "identifier" => {
                symbols.push(self.node_text(node).to_string());
            }
            "wildcard_import" | "*" => {
                symbols.push("*".to_string());
            }
            "aliased_import" => {
                // e.g. `cos as cosine`
                // Name in target module is `cos`
                let mut name = String::new();
                let mut inner_cursor = node.walk();
                for part in node.children(&mut inner_cursor) {
                    if (part.kind() == "dotted_name" || part.kind() == "identifier")
                        && name.is_empty()
                    {
                        name = self.node_text(&part).to_string();
                        break;
                    }
                }
                if !name.is_empty() {
                    symbols.push(name);
                }
            }
            "parenthesized_list" => {
                let mut inner_cursor = node.walk();
                for inner in node.children(&mut inner_cursor) {
                    self.extract_import_from_symbols(&inner, symbols);
                }
            }
            _ => {
                // For any other grouping, iterate children
                let mut inner_cursor = node.walk();
                for inner in node.children(&mut inner_cursor) {
                    if matches!(
                        inner.kind(),
                        "dotted_name" | "identifier" | "wildcard_import" | "*" | "aliased_import"
                    ) {
                        self.extract_import_from_symbols(&inner, symbols);
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Control Flow: TYPE_CHECKING Guards & Blocks
    // -------------------------------------------------------------------------

    fn visit_if_statement(&mut self, node: &Node<'a>) {
        let cond_text = node
            .child_by_field_name("condition")
            .map(|c| self.node_text(&c).trim())
            .unwrap_or("");

        let is_type_guard = cond_text.contains("TYPE_CHECKING") || cond_text == "False";
        let is_negated = cond_text.starts_with("not ") || cond_text.starts_with("not(");

        let prev = self.in_type_checking;

        if let Some(consequence) = node.child_by_field_name("consequence") {
            if is_type_guard {
                self.in_type_checking = !is_negated;
            }
            self.visit_block(&consequence);
            self.in_type_checking = prev;
        }

        if let Some(alternative) = node.child_by_field_name("alternative") {
            if is_type_guard {
                self.in_type_checking = is_negated;
            }
            self.visit_block_or_clause(&alternative);
            self.in_type_checking = prev;
        }
    }

    fn visit_block_or_clause(&mut self, node: &Node<'a>) {
        match node.kind() {
            "block" => self.visit_block(node),
            "else_clause" => {
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_block(&body);
                }
            }
            "elif_clause" => {
                let cond_text = node
                    .child_by_field_name("condition")
                    .map(|c| self.node_text(&c).trim())
                    .unwrap_or("");

                let is_type_guard = cond_text.contains("TYPE_CHECKING") || cond_text == "False";
                let is_negated = cond_text.starts_with("not ") || cond_text.starts_with("not(");

                let prev = self.in_type_checking;
                if let Some(consequence) = node.child_by_field_name("consequence") {
                    if is_type_guard {
                        self.in_type_checking = !is_negated;
                    }
                    self.visit_block(&consequence);
                    self.in_type_checking = prev;
                }

                if let Some(alternative) = node.child_by_field_name("alternative") {
                    if is_type_guard {
                        self.in_type_checking = is_negated;
                    }
                    self.visit_block_or_clause(&alternative);
                    self.in_type_checking = prev;
                }
            }
            _ => {
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "block" {
                        self.visit_block(&child);
                    }
                }
            }
        }
    }

    fn visit_block(&mut self, block: &Node<'a>) {
        let mut cursor = block.walk();
        for child in block.children(&mut cursor) {
            match child.kind() {
                "import_statement" => self.extract_import_statement(&child),
                "import_from_statement" => self.extract_import_from_statement(&child),
                "if_statement" => self.visit_if_statement(&child),
                "try_statement" => self.visit_try_statement(&child),
                "with_statement" | "for_statement" | "while_statement" => {
                    if let Some(body) = child.child_by_field_name("body") {
                        self.visit_block(&body);
                    }
                }
                "class_definition" => self.extract_class(&child, Vec::new()),
                "function_definition" => self.extract_function(&child, Vec::new(), true),
                "decorated_definition" => self.visit_decorated_definition(&child),
                _ => {
                    // In case of error nodes or other compound statements, recursively scan for imports
                    if child.is_error() {
                        let mut inner_cursor = child.walk();
                        for inner in child.children(&mut inner_cursor) {
                            if inner.kind() == "import_statement" {
                                self.extract_import_statement(&inner);
                            } else if inner.kind() == "import_from_statement" {
                                self.extract_import_from_statement(&inner);
                            }
                        }
                    }
                }
            }
        }
    }

    fn visit_try_statement(&mut self, node: &Node<'a>) {
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_block(&body);
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "except_clause" || child.kind() == "finally_clause" {
                let mut inner_cursor = child.walk();
                for inner in child.children(&mut inner_cursor) {
                    if inner.kind() == "block" {
                        self.visit_block(&inner);
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Decorated Definitions
    // -------------------------------------------------------------------------

    fn visit_decorated_definition(&mut self, node: &Node<'a>) {
        let mut decorators = Vec::new();
        let mut inner_def = None;

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "decorator" {
                let text = self.node_text(&child).trim().to_string();
                let name = self.extract_decorator_name(&child);
                decorators.push((name, text));
            } else if child.kind() == "class_definition" || child.kind() == "function_definition" {
                inner_def = Some(child);
            }
        }

        if let Some(def) = inner_def {
            if def.kind() == "class_definition" {
                self.extract_class(&def, decorators);
            } else if def.kind() == "function_definition" {
                self.extract_function(&def, decorators, false);
            }
        }
    }

    fn extract_decorator_name(&self, node: &Node<'a>) -> String {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "identifier" => return self.node_text(&child).to_string(),
                "attribute" => return self.node_text(&child).to_string(),
                "call" => {
                    if let Some(func) = child.child_by_field_name("function") {
                        return self.node_text(&func).to_string();
                    }
                }
                _ => {}
            }
        }
        let text = self.node_text(node).trim();
        text.strip_prefix('@')
            .unwrap_or(text)
            .split('(')
            .next()
            .unwrap_or("decorator")
            .trim()
            .to_string()
    }

    // -------------------------------------------------------------------------
    // Class Extractions
    // -------------------------------------------------------------------------

    fn extract_class(&mut self, node: &Node<'a>, decorators: Vec<(String, String)>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("AnonymousClass")
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = PythonParser::node_to_span(node);

        let visibility = if name.starts_with('_') {
            Visibility::Private
        } else {
            Visibility::Public
        };

        let mut entity = EntityNode::new(
            id.clone(),
            name.clone(),
            EntityKind::Class,
            span,
            visibility,
        );

        if !self.pending_comments.is_empty() {
            entity = entity.with_doc_comments(self.pending_comments.clone());
        }

        if !decorators.is_empty() {
            let full_texts: Vec<String> = decorators.iter().map(|(_, t)| t.clone()).collect();
            entity = entity.with_metadata("decorators", full_texts.join(", "));
            for (dec_name, dec_text) in &decorators {
                entity = entity.with_metadata(format!("decorator:{}", dec_name), dec_text.clone());
            }
        }

        // Base classes
        let mut base_classes = Vec::new();
        let superclasses = node
            .child_by_field_name("superclasses")
            .or_else(|| self.find_child_by_kind(node, "argument_list"));

        if let Some(superclasses) = superclasses {
            let mut cur = superclasses.walk();
            for child in superclasses.children(&mut cur) {
                match child.kind() {
                    "identifier" | "attribute" => {
                        let base_name = self.node_text(&child).to_string();
                        base_classes.push((base_name, PythonParser::node_to_span(&child)));
                    }
                    "subscript" => {
                        let full_name = self.node_text(&child).to_string();
                        base_classes.push((full_name, PythonParser::node_to_span(&child)));
                    }
                    _ => {}
                }
            }
        }

        if !base_classes.is_empty() {
            let names: Vec<String> = base_classes.iter().map(|(n, _)| n.clone()).collect();
            entity = entity.with_metadata("extends", names.join(", "));
            for (base_name, base_span) in base_classes {
                let dep = ParsedDependency::new(
                    id.clone(),
                    base_name,
                    DependencyKind::Extends,
                    base_span,
                );
                self.dependencies.push(dep);
            }
        }

        if let Some(body) = node.child_by_field_name("body") {
            if let Some(doc) = self.extract_block_docstring(&body) {
                let mut docs = entity.doc_comments.clone();
                docs.push(doc);
                entity = entity.with_doc_comments(docs);
            }

            self.extract_class_members(&name, &body);
        }

        self.entities.push(entity);
    }

    fn extract_class_members(&mut self, class_name: &str, body: &Node<'a>) {
        let mut cursor = body.walk();
        for child in body.children(&mut cursor) {
            match child.kind() {
                "comment" => {
                    let cleaned = self.clean_comment(self.node_text(&child));
                    if !cleaned.is_empty() {
                        self.pending_comments.push(cleaned);
                    }
                }
                "function_definition" => {
                    self.extract_method(class_name, &child, Vec::new());
                    self.clear_pending();
                }
                "decorated_definition" => {
                    let mut member_decorators = Vec::new();
                    let mut inner_func = None;
                    let mut inner_cursor = child.walk();
                    for inner in child.children(&mut inner_cursor) {
                        if inner.kind() == "decorator" {
                            let text = self.node_text(&inner).trim().to_string();
                            let dec_name = self.extract_decorator_name(&inner);
                            member_decorators.push((dec_name, text));
                        } else if inner.kind() == "function_definition" {
                            inner_func = Some(inner);
                        }
                    }
                    if let Some(func) = inner_func {
                        self.extract_method(class_name, &func, member_decorators);
                    }
                    self.clear_pending();
                }
                "expression_statement" => {
                    self.extract_class_field(class_name, &child);
                    self.clear_pending();
                }
                _ => {}
            }
        }
    }

    fn extract_method(
        &mut self,
        class_name: &str,
        node: &Node<'a>,
        decorators: Vec<(String, String)>,
    ) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("anonymous_method")
            .to_string();

        let id = format!("{}::{}::{}", self.file_id, class_name, name);
        let span = PythonParser::node_to_span(node);

        let visibility = if name.starts_with("__") && name.ends_with("__") {
            Visibility::Public
        } else if name.starts_with('_') {
            Visibility::Private
        } else {
            Visibility::Public
        };

        let mut entity = EntityNode::new(id, name, EntityKind::Method, span, visibility);

        if !self.pending_comments.is_empty() {
            entity = entity.with_doc_comments(self.pending_comments.clone());
        }

        if !decorators.is_empty() {
            let full_texts: Vec<String> = decorators.iter().map(|(_, t)| t.clone()).collect();
            entity = entity.with_metadata("decorators", full_texts.join(", "));
            for (dec_name, dec_text) in &decorators {
                entity = entity.with_metadata(format!("decorator:{}", dec_name), dec_text.clone());
            }
        }

        if let Some(params) = node.child_by_field_name("parameters") {
            entity = entity.with_metadata("parameters", self.node_text(&params).to_string());
        }

        if let Some(ret) = node.child_by_field_name("return_type") {
            entity = entity.with_metadata("return_type", self.node_text(&ret).to_string());
        }

        if self.has_child_of_kind(node, "async") {
            entity = entity.with_metadata("async", "true");
        }

        if let Some(body) = node.child_by_field_name("body") {
            if let Some(doc) = self.extract_block_docstring(&body) {
                let mut docs = entity.doc_comments.clone();
                docs.push(doc);
                entity = entity.with_doc_comments(docs);
            }
            self.visit_block(&body);
        }

        self.entities.push(entity);
    }

    fn extract_class_field(&mut self, class_name: &str, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "assignment" {
                if let Some(left) = child.child_by_field_name("left") {
                    if left.kind() == "identifier" {
                        let field_name = self.node_text(&left).to_string();
                        let field_id = format!("{}::{}::{}", self.file_id, class_name, field_name);
                        let span = PythonParser::node_to_span(node);
                        let visibility = if field_name.starts_with('_') {
                            Visibility::Private
                        } else {
                            Visibility::Public
                        };
                        let entity = EntityNode::new(
                            field_id,
                            field_name,
                            EntityKind::Variable,
                            span,
                            visibility,
                        )
                        .with_doc_comments(self.pending_comments.clone());
                        self.entities.push(entity);
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Functions & Async Routines
    // -------------------------------------------------------------------------

    fn extract_function(
        &mut self,
        node: &Node<'a>,
        decorators: Vec<(String, String)>,
        is_nested: bool,
    ) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.node_text(&n))
            .unwrap_or("anonymous_func")
            .to_string();

        let id = format!("{}::{}", self.file_id, name);
        let span = PythonParser::node_to_span(node);

        let visibility = if name.starts_with("__") && name.ends_with("__") {
            Visibility::Public
        } else if name.starts_with('_') || is_nested {
            Visibility::Private
        } else {
            Visibility::Public
        };

        let mut entity = EntityNode::new(id, name, EntityKind::Function, span, visibility);

        if !self.pending_comments.is_empty() {
            entity = entity.with_doc_comments(self.pending_comments.clone());
        }

        if !decorators.is_empty() {
            let full_texts: Vec<String> = decorators.iter().map(|(_, t)| t.clone()).collect();
            entity = entity.with_metadata("decorators", full_texts.join(", "));
            for (dec_name, dec_text) in &decorators {
                entity = entity.with_metadata(format!("decorator:{}", dec_name), dec_text.clone());
            }
        }

        if let Some(params) = node.child_by_field_name("parameters") {
            entity = entity.with_metadata("parameters", self.node_text(&params).to_string());
        }

        if let Some(ret) = node.child_by_field_name("return_type") {
            entity = entity.with_metadata("return_type", self.node_text(&ret).to_string());
        }

        if self.has_child_of_kind(node, "async") {
            entity = entity.with_metadata("async", "true");
        }

        if let Some(body) = node.child_by_field_name("body") {
            if let Some(doc) = self.extract_block_docstring(&body) {
                let mut docs = entity.doc_comments.clone();
                docs.push(doc);
                entity = entity.with_doc_comments(docs);
            }
            self.visit_block(&body);
        }

        self.entities.push(entity);
    }

    fn extract_block_docstring(&self, block: &Node<'a>) -> Option<String> {
        let mut cursor = block.walk();
        for child in block.children(&mut cursor) {
            if child.kind() == "comment" {
                continue;
            }
            if child.kind() == "expression_statement" {
                if let Some(str_node) = self.find_child_by_kind(&child, "string") {
                    let doc = PythonParser::clean_string(self.node_text(&str_node));
                    if !doc.is_empty() {
                        return Some(doc);
                    }
                }
            }
            break;
        }
        None
    }

    // -------------------------------------------------------------------------
    // Top-Level Expressions: Variables & __all__ Exports
    // -------------------------------------------------------------------------

    fn inspect_expression_statement(&mut self, node: &Node<'a>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "assignment" => {
                    if let Some(left) = child.child_by_field_name("left") {
                        let left_text = self.node_text(&left).trim();
                        if left_text == "__all__" {
                            self.extract_all_assignment(&child, node);
                        } else if left.kind() == "identifier" {
                            let name = left_text.to_string();
                            let id = format!("{}::{}", self.file_id, name);
                            let span = PythonParser::node_to_span(node);
                            let visibility = if name.starts_with('_') {
                                Visibility::Private
                            } else {
                                Visibility::Public
                            };
                            let entity =
                                EntityNode::new(id, name, EntityKind::Variable, span, visibility)
                                    .with_doc_comments(self.pending_comments.clone());
                            self.entities.push(entity);
                        }
                    }
                }
                "augmented_assignment" => {
                    if let Some(left) = child.child_by_field_name("left") {
                        let left_text = self.node_text(&left).trim();
                        if left_text == "__all__" {
                            self.extract_all_augmented_assignment(&child, node);
                        }
                    }
                }
                "call" => {
                    if let Some(func) = child.child_by_field_name("function") {
                        let func_text = self.node_text(&func).trim();
                        if func_text == "__all__.append" || func_text == "__all__.extend" {
                            self.extract_all_call(&child, node);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_all_assignment(&mut self, assignment_node: &Node<'a>, stmt_node: &Node<'a>) {
        self.has_explicit_all = true;
        let mut extracted = Vec::new();
        if let Some(right) = assignment_node.child_by_field_name("right") {
            self.collect_strings_from_sequence(&right, &mut extracted);
        }

        for name in &extracted {
            self.exported_names.insert(name.clone());
        }

        let id = format!("{}::__all__", self.file_id);
        let span = PythonParser::node_to_span(stmt_node);
        let mut entity = EntityNode::new(
            id,
            "__all__".to_string(),
            EntityKind::Variable,
            span,
            Visibility::Public,
        )
        .with_doc_comments(self.pending_comments.clone());

        if !self.exported_names.is_empty() {
            let list: Vec<String> = self.exported_names.iter().cloned().collect();
            entity = entity.with_metadata("exports", list.join(", "));
        }

        self.entities.push(entity);
    }

    fn extract_all_augmented_assignment(&mut self, aug_node: &Node<'a>, stmt_node: &Node<'a>) {
        self.has_explicit_all = true;
        let mut extracted = Vec::new();
        if let Some(right) = aug_node.child_by_field_name("right") {
            self.collect_strings_from_sequence(&right, &mut extracted);
        }
        for name in &extracted {
            self.exported_names.insert(name.clone());
        }

        if let Some(entity) = self.entities.iter_mut().find(|e| e.name == "__all__") {
            let list: Vec<String> = self.exported_names.iter().cloned().collect();
            entity
                .metadata
                .insert("exports".to_string(), list.join(", "));
        } else {
            let id = format!("{}::__all__", self.file_id);
            let span = PythonParser::node_to_span(stmt_node);
            let entity = EntityNode::new(
                id,
                "__all__".to_string(),
                EntityKind::Variable,
                span,
                Visibility::Public,
            )
            .with_metadata("exports", extracted.join(", "));
            self.entities.push(entity);
        }
    }

    fn extract_all_call(&mut self, call_node: &Node<'a>, stmt_node: &Node<'a>) {
        self.has_explicit_all = true;
        let mut extracted = Vec::new();
        if let Some(args) = call_node.child_by_field_name("arguments") {
            self.collect_strings_from_sequence(&args, &mut extracted);
        }
        for name in &extracted {
            self.exported_names.insert(name.clone());
        }

        if let Some(entity) = self.entities.iter_mut().find(|e| e.name == "__all__") {
            let list: Vec<String> = self.exported_names.iter().cloned().collect();
            entity
                .metadata
                .insert("exports".to_string(), list.join(", "));
        } else {
            let id = format!("{}::__all__", self.file_id);
            let span = PythonParser::node_to_span(stmt_node);
            let entity = EntityNode::new(
                id,
                "__all__".to_string(),
                EntityKind::Variable,
                span,
                Visibility::Public,
            )
            .with_metadata("exports", extracted.join(", "));
            self.entities.push(entity);
        }
    }

    fn collect_strings_from_sequence(&self, node: &Node<'a>, output: &mut Vec<String>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "string" {
                let s = PythonParser::clean_string(self.node_text(&child));
                if !s.is_empty() {
                    output.push(s);
                }
            } else if matches!(child.kind(), "list" | "tuple" | "set" | "argument_list") {
                self.collect_strings_from_sequence(&child, output);
            }
        }
    }

    // -------------------------------------------------------------------------
    // Deep Call Scanning: Dynamic Imports
    // -------------------------------------------------------------------------

    fn scan_calls_recursively(&mut self, node: Node<'a>) {
        if node.kind() == "call" {
            if let Some(func_node) = node.child_by_field_name("function") {
                let func_text = self.node_text(&func_node).trim();
                if func_text == "importlib.import_module" || func_text == "__import__" {
                    if let Some(args) = node.child_by_field_name("arguments") {
                        let mut args_cursor = args.walk();
                        for arg in args.children(&mut args_cursor) {
                            if arg.kind() == "string" {
                                let target = PythonParser::clean_string(self.node_text(&arg));
                                if !target.is_empty() {
                                    let span = PythonParser::node_to_span(&node);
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
            }
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.scan_calls_recursively(child);
        }
    }
}
