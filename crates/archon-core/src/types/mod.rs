//! AST Intermediate Representation (IR), symbol tables, entity models, and dependency relations.
//!
//! Provides normalized abstractions for polyglot AST parsing and architectural dependency analysis:
//! - [`span`]: Precise source coordinates ([`Position`]) and code ranges ([`Span`]).
//! - [`entity`]: Syntactic and semantic declarations ([`EntityNode`], [`EntityKind`], [`Visibility`]).
//! - [`relation`]: Directed dependency connections and weights ([`DependencyEdge`], [`DependencyKind`]).
//! - [`symbol`]: Lexical scoping hierarchies ([`SymbolTable`]) and canonical paths ([`SymbolPath`]).

pub mod entity;
pub mod impact;
pub mod intern;
pub mod relation;
pub mod span;
pub mod symbol;

pub use entity::{EntityKind, EntityNode, Visibility};
pub use impact::{AffectedEntity, ImpactReport, ImpactStatistics, ImpactedNode};
pub use intern::{
    global_interner, intern_str, resolve_interned, ConcurrentInterner, InternedStr, StringInterner,
};
pub use relation::{DependencyEdge, DependencyKind};
pub use span::{Position, Span};
pub use symbol::{SymbolPath, SymbolTable};
