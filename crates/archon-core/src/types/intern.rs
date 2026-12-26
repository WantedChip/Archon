//! String interning engine and compact symbol representation.
//!
//! Provides [`StringInterner`], [`ConcurrentInterner`], and [`InternedStr`] to deduplicate
//! repetitive symbol names, file paths, and layer identifiers across the AST IR graph,
//! reducing peak RSS memory consumption while maintaining 100% `wasm32-unknown-unknown`
//! compatibility.

use std::collections::HashMap;
use std::fmt;
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

/// Lightweight 32-bit handle representing an interned string.
///
/// Designed to replace duplicate heap-allocated `String` representations of
/// module paths, symbol identifiers, and layer tags across the graph IR.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct InternedStr(pub u32);

impl InternedStr {
    /// The empty string interned symbol (always indexed at 0).
    pub const EMPTY: Self = Self(0);

    /// Constructs an `InternedStr` from a raw 32-bit index.
    #[inline]
    pub const fn from_u32(val: u32) -> Self {
        Self(val)
    }

    /// Returns the raw 32-bit index.
    #[inline]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    /// Resolves this interned string against a provided [`StringInterner`].
    #[inline]
    pub fn resolve<'a>(&self, interner: &'a StringInterner) -> Option<&'a str> {
        interner.resolve(*self)
    }

    /// Resolves this interned string against the global [`ConcurrentInterner`].
    #[inline]
    pub fn resolve_global(&self) -> Option<String> {
        global_interner().resolve_string(*self)
    }
}

impl fmt::Display for InternedStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(s) = self.resolve_global() {
            write!(f, "{s}")
        } else {
            write!(f, "#{}", self.0)
        }
    }
}

/// Single-threaded or exclusive-access string interner.
///
/// Maps string slices to compact 32-bit `InternedStr` handles.
/// Deduplicates identical strings to reduce peak RSS memory consumption.
#[derive(Debug, Clone)]
pub struct StringInterner {
    strings: Vec<String>,
    lookup: HashMap<String, InternedStr>,
}

impl Default for StringInterner {
    fn default() -> Self {
        Self::new()
    }
}

impl StringInterner {
    /// Creates a new `StringInterner` pre-populating the empty string at index 0.
    pub fn new() -> Self {
        let mut interner = Self {
            strings: Vec::new(),
            lookup: HashMap::new(),
        };
        interner.intern("");
        interner
    }

    /// Creates a new `StringInterner` with pre-allocated capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        let mut interner = Self {
            strings: Vec::with_capacity(capacity),
            lookup: HashMap::with_capacity(capacity),
        };
        interner.intern("");
        interner
    }

    /// Interns a string slice, returning its unique `InternedStr` handle.
    pub fn intern(&mut self, s: &str) -> InternedStr {
        if let Some(&id) = self.lookup.get(s) {
            return id;
        }

        let id = InternedStr(self.strings.len() as u32);
        self.strings.push(s.to_string());
        self.lookup.insert(s.to_string(), id);
        id
    }

    /// Looks up an existing interned string without inserting if absent.
    #[inline]
    pub fn get(&self, s: &str) -> Option<InternedStr> {
        self.lookup.get(s).copied()
    }

    /// Resolves an `InternedStr` back to its string slice.
    #[inline]
    pub fn resolve(&self, sym: InternedStr) -> Option<&str> {
        self.strings.get(sym.0 as usize).map(|s| s.as_str())
    }

    /// Returns the number of distinct interned strings (including the empty string).
    #[inline]
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    /// Returns true if only the empty string or no strings are interned.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.strings.len() <= 1
    }

    /// Returns an estimate of the heap memory allocated in bytes.
    pub fn memory_usage(&self) -> usize {
        let str_bytes: usize = self.strings.iter().map(|s| s.capacity()).sum();
        let vec_bytes = self.strings.capacity() * std::mem::size_of::<String>();
        let map_bytes = self.lookup.capacity()
            * (std::mem::size_of::<String>() + std::mem::size_of::<InternedStr>());
        str_bytes + vec_bytes + map_bytes
    }

    /// Clears all interned strings and re-inserts the empty string.
    pub fn clear(&mut self) {
        self.strings.clear();
        self.lookup.clear();
        self.intern("");
    }
}

/// Thread-safe string interner suitable for concurrent workloads.
///
/// Uses an `RwLock`-protected `StringInterner` with read-lock fast path.
#[derive(Debug, Default)]
pub struct ConcurrentInterner {
    inner: RwLock<StringInterner>,
}

impl ConcurrentInterner {
    /// Creates a new `ConcurrentInterner`.
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(StringInterner::new()),
        }
    }

    /// Creates a new `ConcurrentInterner` with initial capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: RwLock::new(StringInterner::with_capacity(capacity)),
        }
    }

    /// Interns a string slice concurrently.
    pub fn intern(&self, s: &str) -> InternedStr {
        // Read-lock fast path
        if let Ok(guard) = self.inner.read() {
            if let Some(id) = guard.get(s) {
                return id;
            }
        }

        // Write-lock slow path
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        guard.intern(s)
    }

    /// Looks up an existing string without inserting.
    pub fn get(&self, s: &str) -> Option<InternedStr> {
        let guard = self.inner.read().ok()?;
        guard.get(s)
    }

    /// Resolves an `InternedStr` to an owned `String`.
    pub fn resolve_string(&self, sym: InternedStr) -> Option<String> {
        let guard = self.inner.read().ok()?;
        guard.resolve(sym).map(|s| s.to_string())
    }

    /// Executes a closure with a borrowed reference to the interned string slice.
    pub fn with_str<F, R>(&self, sym: InternedStr, f: F) -> Option<R>
    where
        F: FnOnce(&str) -> R,
    {
        let guard = self.inner.read().ok()?;
        let s = guard.resolve(sym)?;
        Some(f(s))
    }

    /// Returns the number of distinct interned strings.
    pub fn len(&self) -> usize {
        self.inner.read().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns true if empty.
    pub fn is_empty(&self) -> bool {
        self.inner.read().map(|g| g.is_empty()).unwrap_or(true)
    }

    /// Returns estimated memory usage in bytes.
    pub fn memory_usage(&self) -> usize {
        self.inner.read().map(|g| g.memory_usage()).unwrap_or(0)
    }
}

/// Global shared concurrent interner instance.
static GLOBAL_INTERNER: OnceLock<ConcurrentInterner> = OnceLock::new();

/// Returns a reference to the global `ConcurrentInterner`.
pub fn global_interner() -> &'static ConcurrentInterner {
    GLOBAL_INTERNER.get_or_init(ConcurrentInterner::new)
}

/// Helper function to intern into the global interner.
#[inline]
pub fn intern_str(s: &str) -> InternedStr {
    global_interner().intern(s)
}

/// Helper function to resolve an `InternedStr` from the global interner.
#[inline]
pub fn resolve_interned(sym: InternedStr) -> Option<String> {
    global_interner().resolve_string(sym)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interner_deduplication() {
        let mut interner = StringInterner::new();
        let id1 = interner.intern("src/models/user.ts");
        let id2 = interner.intern("src/models/user.ts");
        let id3 = interner.intern("src/models/post.ts");

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
        assert_eq!(interner.resolve(id1), Some("src/models/user.ts"));
        assert_eq!(interner.resolve(id3), Some("src/models/post.ts"));
    }

    #[test]
    fn test_interner_empty_string() {
        let mut interner = StringInterner::new();
        let id = interner.intern("");
        assert_eq!(id, InternedStr::EMPTY);
        assert_eq!(interner.resolve(id), Some(""));
    }

    #[test]
    fn test_concurrent_interner() {
        let interner = ConcurrentInterner::new();
        let id1 = interner.intern("UserEntity");
        let id2 = interner.intern("UserEntity");
        let id3 = interner.intern("PostEntity");

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
        assert_eq!(interner.resolve_string(id1).as_deref(), Some("UserEntity"));
        assert_eq!(
            interner.with_str(id3, |s| s.to_uppercase()),
            Some("POSTENTITY".to_string())
        );
    }

    #[test]
    fn test_global_interner() {
        let id = intern_str("domain::repository");
        assert_eq!(resolve_interned(id).as_deref(), Some("domain::repository"));
        assert_eq!(id.resolve_global().as_deref(), Some("domain::repository"));
        assert_eq!(format!("{id}"), "domain::repository");
    }

    #[test]
    fn test_interned_str_serde() {
        let id = InternedStr::from_u32(42);
        let json = serde_json::to_string(&id).unwrap();
        let deserialized: InternedStr = serde_json::from_str(&json).unwrap();
        assert_eq!(id, deserialized);
    }

    #[test]
    fn test_memory_usage_reporting() {
        let mut interner = StringInterner::with_capacity(100);
        interner.intern("test_string_with_some_length");
        assert!(interner.memory_usage() > 0);
        assert_eq!(interner.len(), 2); // empty string + test string
    }
}
