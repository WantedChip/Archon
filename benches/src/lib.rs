//! Criterion benchmark harness library and shared utilities for Archon.

pub mod fixtures;

pub use fixtures::{
    generate_benchmark_monorepo, sample_go_source, sample_python_source, sample_rust_source,
    sample_typescript_source,
};
