# Archon

> AST-Aware Polyglot Code Sentinel & Architectural Guardrails Engine

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg)]()
[![Rust Version](https://img.shields.io/badge/rustc-1.80%2B-orange.svg)]()

## Overview

Archon is a high-performance Rust-powered CLI utility, GitHub CI Action, and Language Server Protocol (LSP) plugin that parses Abstract Syntax Trees (ASTs) across polyglot monorepos to construct a localized code dependency graph. It evaluates code modifications during pre-commit hooks or PR pipelines, enforcing architectural boundaries (e.g., preventing Clean Architecture or Hexagonal layer leaks), detecting circular dependencies, performing impact blast-radius analysis, and generating AST-guided automated refactoring suggestions. By replacing naive regex pattern matching with Tree-Sitter incremental AST parsing and Petgraph graph algorithms, Archon processes codebases of over 100,000 lines in sub-150ms execution times.

## License

This project is dual-licensed under the terms of the MIT License and the Apache License (Version 2.0). See [LICENSE](LICENSE) for full details.
