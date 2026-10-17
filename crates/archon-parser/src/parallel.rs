//! Rayon-powered multi-file parallel AST parsing and memory-mapped file ingestion pipeline.
//!
//! Provides [`ParallelParser`], [`FileBuffer`], and parallel execution functions to parse
//! source files concurrently across CPU cores using Rayon work-stealing parallelism,
//! leveraging memory-mapped file buffers (`memmap2`) for large source files (>64KB) to avoid
//! unnecessary heap allocation during Tree-Sitter ingestion.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::str::Utf8Error;

use memmap2::Mmap;
use rayon::prelude::*;

use crate::error::ParserError;
use crate::languages::{
    GoParser, LanguageParser, ParseResult, PythonParser, RustParser, TypeScriptParser,
};

/// File size threshold in bytes (64 KB) above which memory mapping is used.
pub const MMAP_THRESHOLD_BYTES: u64 = 64 * 1024;

/// Content buffer either loaded in-memory as a heap [`String`] or memory-mapped via [`Mmap`].
#[derive(Debug)]
pub enum FileBuffer {
    /// In-memory UTF-8 string for small files (<= 64KB).
    Heap(String),
    /// Memory-mapped file buffer for large files (> 64KB).
    Mmap(Mmap),
}

impl FileBuffer {
    /// Reads a file from disk, choosing memory mapping for files larger than 64KB.
    pub fn open(path: &Path) -> Result<Self, std::io::Error> {
        let metadata = std::fs::metadata(path)?;
        let file_size = metadata.len();

        if file_size > MMAP_THRESHOLD_BYTES {
            let file = File::open(path)?;
            // SAFETY: The file is opened read-only and mapped for read-only parsing.
            let mmap = unsafe { Mmap::map(&file)? };
            Ok(Self::Mmap(mmap))
        } else {
            let content = std::fs::read_to_string(path)?;
            Ok(Self::Heap(content))
        }
    }

    /// Borrows the buffer contents as a UTF-8 string slice.
    pub fn as_str(&self) -> Result<&str, Utf8Error> {
        match self {
            Self::Heap(s) => Ok(s.as_str()),
            Self::Mmap(mmap) => std::str::from_utf8(mmap),
        }
    }

    /// Borrows the underlying raw bytes of the buffer.
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Heap(s) => s.as_bytes(),
            Self::Mmap(mmap) => mmap,
        }
    }

    /// Returns the length of the buffer in bytes.
    pub fn len(&self) -> usize {
        match self {
            Self::Heap(s) => s.len(),
            Self::Mmap(mmap) => mmap.len(),
        }
    }

    /// Returns true if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Parses source code by detecting the appropriate language parser from the file extension.
pub fn parse_source_by_extension(file_id: &str, content: &str) -> Result<ParseResult, ParserError> {
    let path = Path::new(file_id);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => {
            let parser = TypeScriptParser::new();
            parser.parse(file_id, content)
        }
        "py" | "pyi" => {
            let parser = PythonParser::new();
            parser.parse(file_id, content)
        }
        "go" => {
            let parser = GoParser::new();
            parser.parse(file_id, content)
        }
        "rs" => {
            let parser = RustParser::new();
            parser.parse(file_id, content)
        }
        _ => Err(ParserError::UnsupportedLanguage(format!(
            "Unsupported file extension: .{ext} for file '{file_id}'"
        ))),
    }
}

/// Reads a file from disk (using `memmap2` if >64KB) and parses it with the appropriate parser.
pub fn parse_file_from_disk(abs_path: &Path, rel_path: &str) -> Result<ParseResult, ParserError> {
    let buffer = FileBuffer::open(abs_path).map_err(|e| ParserError::IoError(e.to_string()))?;
    let content = buffer
        .as_str()
        .map_err(|e| ParserError::Utf8Error(e.to_string()))?;
    parse_source_by_extension(rel_path, content)
}

/// Rayon-powered multi-file parallel parser coordinator.
#[derive(Debug, Default, Clone)]
pub struct ParallelParser;

impl ParallelParser {
    /// Creates a new `ParallelParser`.
    pub fn new() -> Self {
        Self
    }

    /// Parses a single file by auto-detecting language from `file_id`.
    #[inline]
    pub fn parse_file(&self, file_id: &str, content: &str) -> Result<ParseResult, ParserError> {
        parse_source_by_extension(file_id, content)
    }

    /// Parses a batch of `(file_id, content)` pairs in parallel across Rayon threads.
    pub fn parse_batch<'a>(
        &self,
        items: &[(&'a str, &'a str)],
    ) -> Vec<Result<ParseResult, ParserError>> {
        items
            .par_iter()
            .map(|(file_id, content)| parse_source_by_extension(file_id, content))
            .collect()
    }

    /// Parses a batch of owned `(file_id, content)` pairs in parallel across Rayon threads.
    pub fn parse_batch_owned(
        &self,
        items: Vec<(String, String)>,
    ) -> Vec<Result<ParseResult, ParserError>> {
        items
            .into_par_iter()
            .map(|(file_id, content)| parse_source_by_extension(&file_id, &content))
            .collect()
    }

    /// Reads and parses a slice of disk files in parallel across Rayon threads.
    pub fn parse_disk_files(
        &self,
        files: &[(PathBuf, String)],
    ) -> Vec<Result<ParseResult, ParserError>> {
        files
            .par_iter()
            .map(|(abs_path, rel_path)| parse_file_from_disk(abs_path, rel_path))
            .collect()
    }
}

/// Convenience function to parse a slice of `(file_id, content)` in parallel across Rayon threads.
pub fn parse_files_parallel(items: &[(&str, &str)]) -> Vec<Result<ParseResult, ParserError>> {
    ParallelParser::new().parse_batch(items)
}

/// Convenience function to read and parse disk files in parallel across Rayon threads.
pub fn parse_disk_files_parallel(
    files: &[(PathBuf, String)],
) -> Vec<Result<ParseResult, ParserError>> {
    ParallelParser::new().parse_disk_files(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_parse_source_by_extension_polyglot() {
        let ts_code = "export function add(a: number, b: number): number { return a + b; }";
        let py_code = "def greet(name: str) -> str:\n    return f'Hello, {name}'\n";
        let go_code = "package main\nfunc Compute() int { return 42 }\n";
        let rs_code = "pub fn answer() -> u32 { 42 }\n";

        let results = parse_files_parallel(&[
            ("src/math.ts", ts_code),
            ("src/greet.py", py_code),
            ("src/calc.go", go_code),
            ("src/lib.rs", rs_code),
        ]);

        assert_eq!(results.len(), 4);
        for res in results {
            assert!(res.is_ok(), "Expected successful parse: {:?}", res.err());
        }
    }

    #[test]
    fn test_unsupported_extension() {
        let res = parse_source_by_extension("script.rb", "puts 'hello'");
        assert!(res.is_err());
        match res.unwrap_err() {
            ParserError::UnsupportedLanguage(msg) => {
                assert!(msg.contains("Unsupported file extension"));
            }
            other => panic!("Unexpected error variant: {:?}", other),
        }
    }

    #[test]
    fn test_file_buffer_heap_and_mmap() {
        let temp_dir = tempfile::tempdir().unwrap();

        // 1. Small file (<64KB) -> Heap
        let small_path = temp_dir.path().join("small.ts");
        std::fs::write(&small_path, "export const X: number = 1;").unwrap();
        let small_buf = FileBuffer::open(&small_path).unwrap();
        assert!(matches!(small_buf, FileBuffer::Heap(_)));
        assert_eq!(small_buf.as_str().unwrap(), "export const X: number = 1;");

        // 2. Large file (>64KB) -> Mmap
        let large_path = temp_dir.path().join("large.ts");
        let mut large_file = std::fs::File::create(&large_path).unwrap();
        // Write 70 KB of valid TypeScript
        let line = "// Padding line to exceed 64KB threshold for memory-mapped I/O testing\n";
        let repeats = (70 * 1024 / line.len()) + 1;
        for _ in 0..repeats {
            large_file.write_all(line.as_bytes()).unwrap();
        }
        large_file
            .write_all(b"export const LARGE_CONST: number = 9999;\n")
            .unwrap();
        large_file.flush().unwrap();
        drop(large_file);

        let large_buf = FileBuffer::open(&large_path).unwrap();
        assert!(
            matches!(large_buf, FileBuffer::Mmap(_)),
            "Expected Mmap for file > 64KB"
        );
        let content_str = large_buf.as_str().unwrap();
        assert!(content_str.contains("export const LARGE_CONST"));

        // Parse through parse_file_from_disk
        let parsed = parse_file_from_disk(&large_path, "large.ts").unwrap();
        assert_eq!(parsed.file_id, "large.ts");
    }
}
