//! Scoped symbol tables and normalized symbol path models.
//!
//! Provides lexical and package scoping mechanisms (`SymbolTable`) and language-agnostic
//! fully-qualified symbol path resolution (`SymbolPath`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

use super::entity::EntityNode;

/// Normalized, fully-qualified symbol path composed of hierarchical segments.
///
/// Can represent paths across multiple programming languages (e.g. `crate::module::Item` in Rust,
/// `package.Class.method` in Python/Java, or `@app/services/auth` in TypeScript).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SymbolPath {
    /// Ordered segments forming the path hierarchy from root to leaf.
    pub segments: Vec<String>,
}

impl SymbolPath {
    /// Creates a new empty `SymbolPath`.
    #[inline]
    pub const fn new() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// Constructs a `SymbolPath` from an iterator of segments.
    pub fn from_segments<I, S>(segments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            segments: segments.into_iter().map(Into::into).collect(),
        }
    }

    /// Parses and normalizes a string into a canonical `SymbolPath`.
    ///
    /// Recognizes common language path delimiters (`::`, `.`, `/`, `\`),
    /// filters empty segments, trims whitespace, and resolves relative navigation (`..`).
    pub fn parse(input: &str) -> Self {
        let raw_parts: Vec<&str> = if input.contains("::") {
            input.split("::").collect()
        } else if input.contains('/') || input.contains('\\') {
            input.split(['/', '\\']).collect()
        } else if input.contains('.') {
            input.split('.').collect()
        } else if input.trim().is_empty() {
            return Self::new();
        } else {
            vec![input]
        };

        let mut segments = Vec::new();
        for part in raw_parts {
            let trimmed = part.trim();
            if trimmed.is_empty() || trimmed == "." {
                continue;
            }
            if trimmed == ".." {
                segments.pop();
            } else {
                segments.push(trimmed.to_string());
            }
        }

        Self { segments }
    }

    /// Returns the number of segments in this path.
    #[inline]
    pub fn len(&self) -> usize {
        self.segments.len()
    }

    /// Returns true if this path contains zero segments.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// Appends a new segment to the end of this path.
    pub fn push(&mut self, segment: impl Into<String>) {
        self.segments.push(segment.into());
    }

    /// Removes and returns the last segment of this path, if any.
    pub fn pop(&mut self) -> Option<String> {
        self.segments.pop()
    }

    /// Returns the leaf (final) segment of this path, or None if empty.
    pub fn leaf(&self) -> Option<&str> {
        self.segments.last().map(String::as_str)
    }

    /// Returns the parent path (all segments except the final leaf), or None if empty.
    pub fn parent(&self) -> Option<Self> {
        if self.segments.len() <= 1 {
            None
        } else {
            Some(Self {
                segments: self.segments[..self.segments.len() - 1].to_vec(),
            })
        }
    }

    /// Formats the path using standard Rust-style `::` canonical notation.
    pub fn to_canonical_string(&self) -> String {
        self.segments.join("::")
    }

    /// Formats the path using a custom delimiter (e.g. `.` or `/`).
    pub fn to_delimited_string(&self, delimiter: &str) -> String {
        self.segments.join(delimiter)
    }

    /// Returns true if this path starts with the given prefix path.
    pub fn starts_with(&self, prefix: &SymbolPath) -> bool {
        if prefix.segments.len() > self.segments.len() {
            return false;
        }
        self.segments[..prefix.segments.len()] == prefix.segments[..]
    }

    /// Returns true if this path ends with the given suffix path.
    pub fn ends_with(&self, suffix: &SymbolPath) -> bool {
        if suffix.segments.len() > self.segments.len() {
            return false;
        }
        let start = self.segments.len() - suffix.segments.len();
        self.segments[start..] == suffix.segments[..]
    }
}

impl Default for SymbolPath {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for SymbolPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_canonical_string())
    }
}

impl<S: Into<String>> FromIterator<S> for SymbolPath {
    fn from_iter<T: IntoIterator<Item = S>>(iter: T) -> Self {
        Self::from_segments(iter)
    }
}

impl From<&str> for SymbolPath {
    fn from(s: &str) -> Self {
        Self::parse(s)
    }
}

impl From<Vec<String>> for SymbolPath {
    fn from(segments: Vec<String>) -> Self {
        Self { segments }
    }
}

/// A scoped symbol table indexing declared entities and nesting child scopes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolTable {
    /// Scope name or identifier (e.g. "root", "module_name", "AuthService").
    pub name: String,
    /// Direct entities declared within this immediate scope, indexed by entity name.
    pub symbols: BTreeMap<String, EntityNode>,
    /// Child scopes nested within this scope.
    pub children: BTreeMap<String, SymbolTable>,
}

impl SymbolTable {
    /// Creates a new empty scope with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            symbols: BTreeMap::new(),
            children: BTreeMap::new(),
        }
    }

    /// Creates a top-level root symbol table named "root".
    pub fn root() -> Self {
        Self::new("root")
    }

    /// Inserts an entity into the immediate scope using `entity.name` as the lookup key.
    ///
    /// Returns the previous entity mapped under this name, if any.
    pub fn insert(&mut self, entity: EntityNode) -> Option<EntityNode> {
        let key = entity.name.clone();
        self.symbols.insert(key, entity)
    }

    /// Inserts an entity under an explicit key.
    pub fn insert_with_key(
        &mut self,
        key: impl Into<String>,
        entity: EntityNode,
    ) -> Option<EntityNode> {
        self.symbols.insert(key.into(), entity)
    }

    /// Looks up an entity directly declared in this immediate scope.
    pub fn lookup(&self, name: &str) -> Option<&EntityNode> {
        self.symbols.get(name)
    }

    /// Looks up a mutable reference to an entity directly declared in this scope.
    pub fn lookup_mut(&mut self, name: &str) -> Option<&mut EntityNode> {
        self.symbols.get_mut(name)
    }

    /// Attaches a child scope, returning any previous child mapped under the same name.
    pub fn add_child(&mut self, child: SymbolTable) -> Option<SymbolTable> {
        self.children.insert(child.name.clone(), child)
    }

    /// Retrieves an immutable reference to a direct child scope.
    pub fn get_child(&self, name: &str) -> Option<&SymbolTable> {
        self.children.get(name)
    }

    /// Retrieves a mutable reference to a direct child scope.
    pub fn get_child_mut(&mut self, name: &str) -> Option<&mut SymbolTable> {
        self.children.get_mut(name)
    }

    /// Retrieves a mutable reference to a child scope, creating an empty one if missing.
    pub fn get_or_create_child(&mut self, name: &str) -> &mut SymbolTable {
        self.children
            .entry(name.to_string())
            .or_insert_with(|| SymbolTable::new(name))
    }

    /// Inserts an entity at a nested path, creating intermediate child scopes as needed.
    pub fn insert_at_path(&mut self, path: &SymbolPath, entity: EntityNode) {
        if path.is_empty() {
            self.insert(entity);
            return;
        }

        let segments = if path.segments.first().map(String::as_str) == Some(&self.name) {
            &path.segments[1..]
        } else {
            &path.segments[..]
        };

        if segments.is_empty() {
            self.insert(entity);
            return;
        }

        let (prefix, _) = segments.split_at(segments.len() - 1);
        let mut current = self;
        for part in prefix {
            current = current.get_or_create_child(part);
        }
        current.insert(entity);
    }

    /// Resolves an entity following a hierarchical `SymbolPath`.
    pub fn lookup_path(&self, path: &SymbolPath) -> Option<&EntityNode> {
        if path.is_empty() {
            return None;
        }

        let segments = if path.segments.first().map(String::as_str) == Some(&self.name) {
            if path.segments.len() == 1 {
                return None;
            }
            &path.segments[1..]
        } else {
            &path.segments[..]
        };

        self.lookup_segments(segments)
    }

    fn lookup_segments(&self, segments: &[String]) -> Option<&EntityNode> {
        match segments {
            [] => None,
            [name] => self.symbols.get(name),
            [first, rest @ ..] => {
                if let Some(child) = self.children.get(first) {
                    child.lookup_segments(rest)
                } else {
                    None
                }
            }
        }
    }

    /// Searches recursively across this scope and all descendant scopes for a symbol.
    pub fn lookup_deep(&self, name: &str) -> Option<&EntityNode> {
        if let Some(entity) = self.symbols.get(name) {
            return Some(entity);
        }
        for child in self.children.values() {
            if let Some(entity) = child.lookup_deep(name) {
                return Some(entity);
            }
        }
        None
    }

    /// Returns the total count of symbols across this scope and all nested children.
    pub fn count_symbols(&self) -> usize {
        let child_count: usize = self.children.values().map(SymbolTable::count_symbols).sum();
        self.symbols.len() + child_count
    }

    /// Recursively collects all symbols declared in this scope and nested child scopes.
    pub fn all_symbols(&self) -> Vec<&EntityNode> {
        let mut result = Vec::new();
        self.collect_symbols(&mut result);
        result
    }

    fn collect_symbols<'a>(&'a self, acc: &mut Vec<&'a EntityNode>) {
        acc.extend(self.symbols.values());
        for child in self.children.values() {
            child.collect_symbols(acc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::entity::{EntityKind, Visibility};
    use crate::types::span::{Position, Span};

    fn make_test_entity(id: &str, name: &str, kind: EntityKind) -> EntityNode {
        EntityNode::new(
            id,
            name,
            kind,
            Span::new(Position::new(1, 1, 0), Position::new(1, 10, 20)),
            Visibility::Public,
        )
    }

    #[test]
    fn test_symbol_path_parsing_and_normalization() {
        let rust_path = SymbolPath::parse("crate::types::span::Span");
        assert_eq!(rust_path.segments, vec!["crate", "types", "span", "Span"]);
        assert_eq!(rust_path.to_canonical_string(), "crate::types::span::Span");

        let trimmed_path = SymbolPath::parse("::foo::bar::");
        assert_eq!(trimmed_path.segments, vec!["foo", "bar"]);

        let fs_path = SymbolPath::parse("src/components/Button/index");
        assert_eq!(
            fs_path.segments,
            vec!["src", "components", "Button", "index"]
        );

        let rel_path = SymbolPath::parse("services/auth/../user/profile");
        assert_eq!(rel_path.segments, vec!["services", "user", "profile"]);

        let py_path = SymbolPath::parse("app.models.user");
        assert_eq!(py_path.segments, vec!["app", "models", "user"]);
        assert_eq!(py_path.to_delimited_string("/"), "app/models/user");

        let empty = SymbolPath::parse("");
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
    }

    #[test]
    fn test_symbol_path_manipulation() {
        let mut path = SymbolPath::from_segments(vec!["app", "services"]);
        path.push("Auth");
        assert_eq!(path.len(), 3);
        assert_eq!(path.leaf(), Some("Auth"));

        let parent = path.parent().expect("has parent");
        assert_eq!(parent.segments, vec!["app", "services"]);
        assert_eq!(parent.parent().unwrap().segments, vec!["app"]);
        assert!(parent.parent().unwrap().parent().is_none());

        assert_eq!(path.pop(), Some("Auth".to_string()));
        assert_eq!(path.len(), 2);

        let prefix = SymbolPath::from_segments(vec!["app"]);
        let suffix = SymbolPath::from_segments(vec!["services"]);
        assert!(path.starts_with(&prefix));
        assert!(path.ends_with(&suffix));
    }

    #[test]
    fn test_symbol_table_insertion_and_local_lookup() {
        let mut table = SymbolTable::root();
        let entity = make_test_entity("root::user", "user", EntityKind::Struct);

        assert!(table.lookup("user").is_none());
        table.insert(entity.clone());

        assert_eq!(table.lookup("user"), Some(&entity));
        assert_eq!(table.count_symbols(), 1);

        // Mutable lookup
        if let Some(found_mut) = table.lookup_mut("user") {
            found_mut.doc_comments.push("Updated doc".to_string());
        }
        assert_eq!(
            table.lookup("user").unwrap().doc_comments,
            vec!["Updated doc"]
        );
    }

    #[test]
    fn test_symbol_table_child_scopes_and_path_resolution() {
        let mut root = SymbolTable::root();

        let mut child_mod = SymbolTable::new("models");
        let user_struct = make_test_entity("models::User", "User", EntityKind::Struct);
        child_mod.insert(user_struct.clone());
        root.add_child(child_mod);

        assert_eq!(root.count_symbols(), 1);
        assert!(root.get_child("models").is_some());

        // Path lookup
        let path = SymbolPath::parse("models::User");
        assert_eq!(root.lookup_path(&path), Some(&user_struct));

        // Deep lookup
        assert_eq!(root.lookup_deep("User"), Some(&user_struct));
        assert!(root.lookup_deep("NonExistent").is_none());
    }

    #[test]
    fn test_symbol_table_insert_at_path() {
        let mut root = SymbolTable::root();
        let entity = make_test_entity("auth::jwt::verify", "verify", EntityKind::Function);

        let path = SymbolPath::parse("auth::jwt::verify");
        root.insert_at_path(&path, entity.clone());

        assert_eq!(root.lookup_path(&path), Some(&entity));
        assert_eq!(root.count_symbols(), 1);

        let all = root.all_symbols();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "verify");
    }

    #[test]
    fn test_symbol_table_serde_roundtrip() {
        let mut root = SymbolTable::root();
        let e1 = make_test_entity("root::Config", "Config", EntityKind::Struct);
        let e2 = make_test_entity("root::utils::helper", "helper", EntityKind::Function);

        root.insert(e1);
        root.insert_at_path(&SymbolPath::parse("utils::helper"), e2);

        let json = serde_json::to_string(&root).expect("symbol table serializes");
        let deserialized: SymbolTable =
            serde_json::from_str(&json).expect("symbol table deserializes");

        assert_eq!(root, deserialized);
    }
}
