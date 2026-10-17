//! Comprehensive integration test suite verifying fuzz targets, property tests, and exhaustion limits.

use archon_fuzz::{
    fuzz_blast_radius_target, fuzz_config_target, fuzz_graph_cycle_target, fuzz_parser_go_target,
    fuzz_parser_py_target, fuzz_parser_rust_target, fuzz_parser_ts_target,
    generator::{BufferMutator, FastRng, StructuralMutator},
    run_fuzz_campaign, FuzzCampaignConfig, FuzzTarget,
};

#[test]
fn test_fuzz_config_schema_zero_panics() {
    let mut rng = FastRng::new(0xCAFE_BABE_0001);
    let dict = [
        "$schema",
        "version",
        "layers",
        "rules",
        "deny",
        "allow",
        "cycles",
        "public_api",
    ];
    let seed = b"{\"version\":\"1\",\"layers\":[{\"name\":\"core\",\"path\":\"src/**\"}]}";

    for _ in 0..2_000 {
        let mutated = BufferMutator::mutate(seed, &mut rng, &dict);
        fuzz_config_target(&mutated);
    }
}

#[test]
fn test_fuzz_typescript_zero_panics() {
    let mut rng = FastRng::new(0xCAFE_BABE_0002);
    let dict = [
        "import",
        "export",
        "type",
        "from",
        "as",
        "class",
        "interface",
    ];
    let seed = b"import { a, type B } from './dep'; export { a };";

    for _ in 0..1_000 {
        let mutated = BufferMutator::mutate(seed, &mut rng, &dict);
        fuzz_parser_ts_target(&mutated);
    }
}

#[test]
fn test_fuzz_python_zero_panics() {
    let mut rng = FastRng::new(0xCAFE_BABE_0003);
    let dict = ["import", "from", "def", "class", "TYPE_CHECKING", "__all__"];
    let seed = b"import os\nfrom service import Worker\n__all__ = ['Worker']\n";

    for _ in 0..1_000 {
        let mutated = BufferMutator::mutate(seed, &mut rng, &dict);
        fuzz_parser_py_target(&mutated);
    }
}

#[test]
fn test_fuzz_go_zero_panics() {
    let mut rng = FastRng::new(0xCAFE_BABE_0004);
    let dict = ["package", "import", "type", "struct", "interface", "func"];
    let seed = b"package main\n\nimport (\n\t\"fmt\"\n\t_ \"net/http/pprof\"\n)\n";

    for _ in 0..1_000 {
        let mutated = BufferMutator::mutate(seed, &mut rng, &dict);
        fuzz_parser_go_target(&mutated);
    }
}

#[test]
fn test_fuzz_rust_zero_panics() {
    let mut rng = FastRng::new(0xCAFE_BABE_0005);
    let dict = ["pub", "use", "mod", "fn", "struct", "enum", "trait", "impl"];
    let seed = b"pub use crate::mod_a::Entity;\npub fn run() {}\n";

    for _ in 0..1_000 {
        let mutated = BufferMutator::mutate(seed, &mut rng, &dict);
        fuzz_parser_rust_target(&mutated);
    }
}

#[test]
fn test_deep_recursion_exhaustion_battery() {
    // 1. Extreme 1,000-deep nested JSON configuration
    let deep_json = StructuralMutator::deeply_nested_json(1_000);
    fuzz_config_target(deep_json.as_bytes());

    // 2. Extreme 500-deep TypeScript generic bracket hierarchy
    let deep_ts =
        StructuralMutator::deeply_nested_brackets(500, "Array<Map<string, ", ">>", "number");
    fuzz_parser_ts_target(deep_ts.as_bytes());

    // 3. Extreme 100-level indented with-block nesting in Python
    let mut deep_py = String::new();
    for i in 0..100 {
        deep_py.push_str(&"  ".repeat(i));
        deep_py.push_str(&format!("with ctx_{}():\n", i));
    }
    deep_py.push_str(&"  ".repeat(100));
    deep_py.push_str("from service import worker\n");
    fuzz_parser_py_target(deep_py.as_bytes());

    // 4. Extreme 150-deep closure nesting in Go
    let mut deep_go = String::from("package main\nfunc Run() {\n");
    for _ in 0..150 {
        deep_go.push_str("func() {\n");
    }
    deep_go.push_str("println(\"innermost\")\n");
    for _ in 0..150 {
        deep_go.push_str("}()\n");
    }
    deep_go.push_str("}\n");
    fuzz_parser_go_target(deep_go.as_bytes());

    // 5. Extreme 150-deep use-tree hierarchy in Rust
    let mut deep_rust = String::from("pub use crate::");
    for i in 0..150 {
        deep_rust.push_str(&format!("m{}::{{", i));
    }
    deep_rust.push_str("Entity");
    for _ in 0..150 {
        deep_rust.push('}');
    }
    deep_rust.push_str(";\n");
    fuzz_parser_rust_target(deep_rust.as_bytes());
}

#[test]
fn test_graph_clique_and_cycle_bombs() {
    // Complete graph K_30 (870 directed edges)
    fuzz_graph_cycle_target(30, 1.0, 42);

    // Dense random graph (50 nodes, density 0.3)
    fuzz_graph_cycle_target(50, 0.3, 101);

    // Self-referential loop bomb
    fuzz_graph_cycle_target(1, 1.0, 7);
}

#[test]
fn test_blast_radius_exponential_bombs() {
    // Deep DAG with 200 nodes and depth limit 15
    fuzz_blast_radius_target(200, 15, 999);

    // Shallow broad DAG with 100 nodes and depth limit 2
    fuzz_blast_radius_target(100, 2, 888);
}

#[test]
fn test_malformed_multibyte_buffer_boundaries() {
    let mut raw_buf = vec![0xFFu8; 50_000];
    for chunk in raw_buf.chunks_mut(50) {
        chunk[0] = 0x00;
        chunk[1] = 0xC0; // Overlong UTF-8
        chunk[2] = 0x80;
    }
    fuzz_config_target(&raw_buf);
    fuzz_parser_ts_target(&raw_buf);
    fuzz_parser_py_target(&raw_buf);
    fuzz_parser_go_target(&raw_buf);
    fuzz_parser_rust_target(&raw_buf);
}

#[test]
fn test_parallel_campaign_runner_mini_batch() {
    let config = FuzzCampaignConfig {
        target: FuzzTarget::All,
        total_iterations: 10_000,
        seed: 0x9999_8888,
    };
    let res = run_fuzz_campaign(&config);
    assert_eq!(res.panics_encountered, 0);
    assert_eq!(res.completed_iterations, 10_000);
}
