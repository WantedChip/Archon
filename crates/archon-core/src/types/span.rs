//! Source code location representations: positions and spans.
//!
//! Provides granular source code coordinates (`Position`) and bounding ranges (`Span`)
//! used by AST entities and dependency edges.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A point coordinate within a source file.
///
/// Uses 1-based indexing for line and column numbers (consistent with LSP and editor standards)
/// and 0-based indexing for byte offsets (consistent with Tree-Sitter and buffer slicing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Position {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number (character offset within the line).
    pub column: usize,
    /// 0-based byte offset from the start of the source file.
    pub byte_offset: usize,
}

impl Position {
    /// Creates a new `Position` with line, column, and byte offset.
    #[inline]
    pub const fn new(line: usize, column: usize, byte_offset: usize) -> Self {
        Self {
            line,
            column,
            byte_offset,
        }
    }

    /// Returns the coordinate representing the start of a file (line 1, column 1, offset 0).
    #[inline]
    pub const fn zero() -> Self {
        Self {
            line: 1,
            column: 1,
            byte_offset: 0,
        }
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// A contiguous span within a source file, bounded by starting and ending coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Span {
    /// Starting position (inclusive).
    pub start: Position,
    /// Ending position (typically exclusive for byte offset, inclusive for line/column).
    pub end: Position,
}

impl Span {
    /// Creates a new `Span` from start and end positions.
    #[inline]
    pub const fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }

    /// Creates a zero-length point span at a specific position.
    #[inline]
    pub const fn point(position: Position) -> Self {
        Self {
            start: position,
            end: position,
        }
    }

    /// Returns the length in bytes covered by this span.
    #[inline]
    pub const fn byte_len(&self) -> usize {
        self.end.byte_offset.saturating_sub(self.start.byte_offset)
    }

    /// Checks if a byte offset falls within this span's byte range `[start, end]`.
    #[inline]
    pub fn contains_offset(&self, offset: usize) -> bool {
        offset >= self.start.byte_offset && offset <= self.end.byte_offset
    }

    /// Checks if a given position falls within this span.
    #[inline]
    pub fn contains_position(&self, pos: &Position) -> bool {
        self.contains_offset(pos.byte_offset)
    }

    /// Checks if this span completely encloses another span.
    #[inline]
    pub fn encloses(&self, other: &Span) -> bool {
        self.start.byte_offset <= other.start.byte_offset
            && self.end.byte_offset >= other.end.byte_offset
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}-{}:{}",
            self.start.line, self.start.column, self.end.line, self.end.column
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_position_creation_and_display() {
        let pos = Position::new(10, 5, 142);
        assert_eq!(pos.line, 10);
        assert_eq!(pos.column, 5);
        assert_eq!(pos.byte_offset, 142);
        assert_eq!(pos.to_string(), "10:5");

        let zero = Position::zero();
        assert_eq!(zero.line, 1);
        assert_eq!(zero.column, 1);
        assert_eq!(zero.byte_offset, 0);
    }

    #[test]
    fn test_position_ordering() {
        let p1 = Position::new(1, 1, 0);
        let p2 = Position::new(1, 5, 4);
        let p3 = Position::new(2, 1, 10);
        assert!(p1 < p2);
        assert!(p2 < p3);
    }

    #[test]
    fn test_span_creation_and_methods() {
        let start = Position::new(1, 1, 0);
        let end = Position::new(3, 10, 50);
        let span = Span::new(start, end);

        assert_eq!(span.byte_len(), 50);
        assert_eq!(span.to_string(), "1:1-3:10");

        assert!(span.contains_offset(0));
        assert!(span.contains_offset(25));
        assert!(span.contains_offset(50));
        assert!(!span.contains_offset(51));

        let inner_pos = Position::new(2, 4, 25);
        let outer_pos = Position::new(4, 1, 60);
        assert!(span.contains_position(&inner_pos));
        assert!(!span.contains_position(&outer_pos));

        let inner_span = Span::new(Position::new(2, 1, 10), Position::new(2, 20, 30));
        assert!(span.encloses(&inner_span));
        assert!(!inner_span.encloses(&span));

        let point_span = Span::point(start);
        assert_eq!(point_span.byte_len(), 0);
        assert_eq!(point_span.start, point_span.end);
    }

    #[test]
    fn test_span_serde_roundtrip() {
        let span = Span::new(Position::new(12, 4, 120), Position::new(15, 20, 200));
        let json = serde_json::to_string(&span).expect("serialization succeeds");
        let deserialized: Span = serde_json::from_str(&json).expect("deserialization succeeds");
        assert_eq!(span, deserialized);
    }
}
