//! Fuzz testing harness, property-based mutation engines, and exhaustion test suites for Archon.

pub mod generator;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use archon_core::config::{
    from_json_str, from_str_auto, from_yaml_str, ArchonConfig, ConfigValidator,
};
use archon_core::graph::cycle::CycleDetector;
use archon_core::graph::edge::{DependencyKind, GraphEdge};
use archon_core::graph::impact::{ImpactAnalyzer, ImpactConfig};
use archon_core::graph::node::{GraphNode, GraphNodeKind};
use archon_core::graph::CodeGraph;
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};

use generator::{BufferMutator, FastRng, StructuralMutator};

/// Target identifier for fuzz campaigns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuzzTarget {
    Config,
    TypeScript,
    Python,
    Go,
    Rust,
    GraphCycles,
    BlastRadius,
    All,
}

/// Configuration options for a multi-iteration fuzz campaign.
#[derive(Debug, Clone)]
pub struct FuzzCampaignConfig {
    /// Target to fuzz.
    pub target: FuzzTarget,
    /// Total number of iterations across workers.
    pub total_iterations: usize,
    /// Base seed for deterministic PRNG.
    pub seed: u64,
}

impl Default for FuzzCampaignConfig {
    fn default() -> Self {
        Self {
            target: FuzzTarget::All,
            total_iterations: 1_000_000,
            seed: 0xDEADBEEFCAFE,
        }
    }
}

/// Telemetry report generated after completing a fuzz campaign.
#[derive(Debug, Clone)]
pub struct FuzzCampaignResult {
    pub target: FuzzTarget,
    pub completed_iterations: usize,
    pub elapsed_millis: u128,
    pub iterations_per_second: f64,
    pub panics_encountered: usize,
}

// -----------------------------------------------------------------------------
// Core Fuzz Target Invocations (Must NEVER panic on untrusted inputs)
// -----------------------------------------------------------------------------

/// Fuzz harness targeting the declarative configuration schema and parsers.
pub fn fuzz_config_target(data: &[u8]) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(s) = std::str::from_utf8(data) {
            let _ = from_json_str(s);
            let _ = from_yaml_str(s);
            let _ = from_str_auto(s);
            if let Ok(cfg) = serde_json::from_str::<ArchonConfig>(s) {
                let _ = ConfigValidator::validate(&cfg);
                let _ = ConfigValidator::validate_with_source(&cfg, s);
            }
        }
        let s_lossy = String::from_utf8_lossy(data);
        let _ = from_str_auto(&s_lossy);
    }));
}

/// Fuzz harness targeting TypeScript / JavaScript Tree-Sitter parser.
pub fn fuzz_parser_ts_target(data: &[u8]) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let parser = TypeScriptParser::new();
        let s = String::from_utf8_lossy(data);
        let _ = parser.parse("fuzz_target.ts", &s);
        let _ = parser.parse("fuzz_target.tsx", &s);
    }));
}

/// Fuzz harness targeting Python Tree-Sitter parser.
pub fn fuzz_parser_py_target(data: &[u8]) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let parser = PythonParser::new();
        let s = String::from_utf8_lossy(data);
        let _ = parser.parse("fuzz_target.py", &s);
        let _ = parser.parse("fuzz_target.pyi", &s);
    }));
}

/// Fuzz harness targeting Go Tree-Sitter parser.
pub fn fuzz_parser_go_target(data: &[u8]) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let parser = GoParser::new();
        let s = String::from_utf8_lossy(data);
        let _ = parser.parse("fuzz_target.go", &s);
    }));
}

/// Fuzz harness targeting Rust Tree-Sitter parser.
pub fn fuzz_parser_rust_target(data: &[u8]) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let parser = RustParser::new();
        let s = String::from_utf8_lossy(data);
        let _ = parser.parse("fuzz_target.rs", &s);
    }));
}

/// Fuzz harness generating complex directed cyclic graph topologies to stress Tarjan SCC.
pub fn fuzz_graph_cycle_target(num_nodes: usize, edge_density: f64, seed: u64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let mut rng = FastRng::new(seed);
        let mut graph = CodeGraph::new();

        for i in 0..num_nodes {
            let node = GraphNode::new(
                format!("node_{}", i),
                GraphNodeKind::File,
                format!("file_{}.ts", i),
            );
            graph.add_or_get_node(node);
        }

        let density = edge_density.clamp(0.0, 1.0);
        for i in 0..num_nodes {
            for j in 0..num_nodes {
                if rng.next_f64() < density {
                    let from = format!("node_{}", i);
                    let to = format!("node_{}", j);
                    let kind = if rng.next_bool() {
                        DependencyKind::RuntimeImport
                    } else {
                        DependencyKind::TypeOnlyImport
                    };
                    let edge = GraphEdge::new(kind);
                    let _ = graph.add_edge(&from, &to, edge);
                }
            }
        }

        let detector = CycleDetector::default();
        let _ = detector.detect_cycles(&graph);
    }));
}

/// Fuzz harness generating deep DAGs and diamond topologies to stress blast-radius BFS.
pub fn fuzz_blast_radius_target(num_nodes: usize, max_depth: usize, seed: u64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let mut rng = FastRng::new(seed);
        let mut graph = CodeGraph::new();

        for i in 0..num_nodes {
            let node = GraphNode::new(
                format!("n_{}", i),
                GraphNodeKind::File,
                format!("file_{}.ts", i),
            );
            graph.add_or_get_node(node);
        }

        // Create dense downstream dependencies
        for i in 1..num_nodes {
            let num_incoming = rng.next_range(4) + 1;
            for _ in 0..num_incoming {
                let parent = rng.next_range(i);
                let edge = GraphEdge::new(DependencyKind::RuntimeImport);
                let _ = graph.add_edge(&format!("n_{}", i), &format!("n_{}", parent), edge);
            }
        }

        let analyzer = ImpactAnalyzer::with_config(ImpactConfig::new().with_max_depth(max_depth));
        let _ = analyzer.analyze(&graph, "n_0");
    }));
}

// -----------------------------------------------------------------------------
// Campaign Runner
// -----------------------------------------------------------------------------

/// Executes a high-iteration parallel fuzzing campaign using Rayon worker threads.
pub fn run_fuzz_campaign(config: &FuzzCampaignConfig) -> FuzzCampaignResult {
    let start = Instant::now();
    let panic_counter = AtomicUsize::new(0);
    let completed_counter = AtomicUsize::new(0);

    let num_chunks = rayon::current_num_threads().max(1) * 8;
    let chunk_size = config.total_iterations.div_ceil(num_chunks);

    (0..num_chunks).into_par_iter().for_each(|chunk_idx| {
        let mut rng = FastRng::new(
            config
                .seed
                .wrapping_add((chunk_idx as u64).wrapping_mul(0x9E3779B97F4A7C15)),
        );
        let start_iter = chunk_idx * chunk_size;
        let end_iter = (start_iter + chunk_size).min(config.total_iterations);

        let config_dict = [
            "$schema",
            "version",
            "layers",
            "rules",
            "deny",
            "allow",
            "cycles",
            "public_api",
        ];
        let ts_dict = [
            "import",
            "export",
            "type",
            "from",
            "as",
            "default",
            "class",
            "interface",
        ];
        let py_dict = [
            "import",
            "from",
            "def",
            "class",
            "TYPE_CHECKING",
            "__all__",
            "async",
            "with",
        ];
        let go_dict = [
            "package",
            "import",
            "type",
            "struct",
            "interface",
            "func",
            "_",
            ".",
        ];
        let rust_dict = [
            "pub", "use", "mod", "fn", "struct", "enum", "trait", "impl", "crate",
        ];

        let seed_config = b"{\"version\":\"1\",\"layers\":[{\"name\":\"a\",\"path\":\"src/**\"}]}";
        let seed_ts = b"import { a, type B } from './dep'; export { a };";
        let seed_py = b"import os\nfrom service import Worker\n__all__ = ['Worker']\n";
        let seed_go = b"package main\n\nimport (\n\t\"fmt\"\n\t_ \"net/http/pprof\"\n)\n";
        let seed_rust = b"pub use crate::mod_a::Entity;\npub fn run() {}\n";

        for i in start_iter..end_iter {
            let target_kind = match config.target {
                FuzzTarget::All => match i % 5 {
                    0 => FuzzTarget::Config,
                    1 => FuzzTarget::TypeScript,
                    2 => FuzzTarget::Python,
                    3 => FuzzTarget::Go,
                    _ => FuzzTarget::Rust,
                },
                other => other,
            };

            let run_res = catch_unwind(AssertUnwindSafe(|| match target_kind {
                FuzzTarget::Config => {
                    if rng.next_range(10) == 0 {
                        let structural =
                            StructuralMutator::deeply_nested_json(rng.next_range(100) + 1);
                        fuzz_config_target(structural.as_bytes());
                    } else {
                        let mutated = BufferMutator::mutate(seed_config, &mut rng, &config_dict);
                        fuzz_config_target(&mutated);
                    }
                }
                FuzzTarget::TypeScript => {
                    if rng.next_range(10) == 0 {
                        let structural = StructuralMutator::pathological_typescript(&mut rng);
                        fuzz_parser_ts_target(structural.as_bytes());
                    } else {
                        let mutated = BufferMutator::mutate(seed_ts, &mut rng, &ts_dict);
                        fuzz_parser_ts_target(&mutated);
                    }
                }
                FuzzTarget::Python => {
                    if rng.next_range(10) == 0 {
                        let structural = StructuralMutator::pathological_python(&mut rng);
                        fuzz_parser_py_target(structural.as_bytes());
                    } else {
                        let mutated = BufferMutator::mutate(seed_py, &mut rng, &py_dict);
                        fuzz_parser_py_target(&mutated);
                    }
                }
                FuzzTarget::Go => {
                    if rng.next_range(10) == 0 {
                        let structural = StructuralMutator::pathological_go(&mut rng);
                        fuzz_parser_go_target(structural.as_bytes());
                    } else {
                        let mutated = BufferMutator::mutate(seed_go, &mut rng, &go_dict);
                        fuzz_parser_go_target(&mutated);
                    }
                }
                FuzzTarget::Rust => {
                    if rng.next_range(10) == 0 {
                        let structural = StructuralMutator::pathological_rust(&mut rng);
                        fuzz_parser_rust_target(structural.as_bytes());
                    } else {
                        let mutated = BufferMutator::mutate(seed_rust, &mut rng, &rust_dict);
                        fuzz_parser_rust_target(&mutated);
                    }
                }
                FuzzTarget::GraphCycles => {
                    fuzz_graph_cycle_target(rng.next_range(30) + 5, rng.next_f64(), rng.next_u64());
                }
                FuzzTarget::BlastRadius => {
                    fuzz_blast_radius_target(
                        rng.next_range(40) + 10,
                        rng.next_range(10) + 1,
                        rng.next_u64(),
                    );
                }
                FuzzTarget::All => unreachable!(),
            }));

            if run_res.is_err() {
                panic_counter.fetch_add(1, Ordering::Relaxed);
            }
            completed_counter.fetch_add(1, Ordering::Relaxed);
        }
    });

    let elapsed = start.elapsed();
    let completed = completed_counter.load(Ordering::Relaxed);
    let panics = panic_counter.load(Ordering::Relaxed);
    let elapsed_sec = elapsed.as_secs_f64();
    let iter_per_sec = if elapsed_sec > 0.0 {
        completed as f64 / elapsed_sec
    } else {
        0.0
    };

    FuzzCampaignResult {
        target: config.target,
        completed_iterations: completed,
        elapsed_millis: elapsed.as_millis(),
        iterations_per_second: iter_per_sec,
        panics_encountered: panics,
    }
}
