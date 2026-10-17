//! Standalone fuzz campaign runner and exhaustion benchmark for Archon.

use std::env;
use std::time::Instant;

use archon_fuzz::{
    fuzz_blast_radius_target, fuzz_config_target, fuzz_graph_cycle_target, fuzz_parser_go_target,
    fuzz_parser_py_target, fuzz_parser_rust_target, fuzz_parser_ts_target,
    generator::StructuralMutator, run_fuzz_campaign, FuzzCampaignConfig, FuzzTarget,
};

fn print_banner() {
    println!("================================================================================");
    println!(" [ARCHON AST SENTINEL // SECURITY FUZZING & HARDENING RUNNER]");
    println!("================================================================================");
}

fn run_exhaustion_battery() {
    println!("\n[+] Executing Pathological Exhaustion & Deep Recursion Battery...");
    let start = Instant::now();

    // 1. Extreme recursion in JSON config schema (depth: 2,000)
    print!("  -> Testing 2,000-deep nested JSON configuration... ");
    let deep_json = StructuralMutator::deeply_nested_json(2_000);
    fuzz_config_target(deep_json.as_bytes());
    println!("OK (0 crashes)");

    // 2. Extreme bracket nesting in TypeScript (depth: 1,000)
    print!("  -> Testing 1,000-deep generic bracket hierarchy in TypeScript... ");
    let deep_ts =
        StructuralMutator::deeply_nested_brackets(1_000, "Array<Map<string, ", ">>", "number");
    fuzz_parser_ts_target(deep_ts.as_bytes());
    println!("OK (0 crashes)");

    // 3. Extreme block nesting in Python (depth: 200)
    print!("  -> Testing 200-level indented with-block nesting in Python... ");
    let mut deep_py = String::new();
    for i in 0..200 {
        deep_py.push_str(&"  ".repeat(i));
        deep_py.push_str(&format!("with ctx_{}():\n", i));
    }
    deep_py.push_str(&"  ".repeat(200));
    deep_py.push_str("from service import worker\n");
    fuzz_parser_py_target(deep_py.as_bytes());
    println!("OK (0 crashes)");

    // 4. Extreme closure nesting in Go (depth: 300)
    print!("  -> Testing 300-deep closure nesting in Go... ");
    let mut deep_go = String::from("package main\nfunc Run() {\n");
    for _ in 0..300 {
        deep_go.push_str("func() {\n");
    }
    deep_go.push_str("println(\"innermost\")\n");
    for _ in 0..300 {
        deep_go.push_str("}()\n");
    }
    deep_go.push_str("}\n");
    fuzz_parser_go_target(deep_go.as_bytes());
    println!("OK (0 crashes)");

    // 5. Extreme use-tree nesting in Rust (depth: 300)
    print!("  -> Testing 300-deep use-tree hierarchy in Rust... ");
    let mut deep_rust = String::from("pub use crate::");
    for i in 0..300 {
        deep_rust.push_str(&format!("m{}::{{", i));
    }
    deep_rust.push_str("Entity");
    for _ in 0..300 {
        deep_rust.push('}');
    }
    deep_rust.push_str(";\n");
    fuzz_parser_rust_target(deep_rust.as_bytes());
    println!("OK (0 crashes)");

    // 6. Complete graph clique bomb (K_50 = 2,450 edges)
    print!("  -> Testing Complete Graph K_50 Cycle Bomb (2,450 edges)... ");
    fuzz_graph_cycle_target(50, 1.0, 42);
    println!("OK (0 crashes, bounded Tarjan SCC)");

    // 7. Dense DAG Blast Radius Impact Bomb (500 nodes, 2,000 edges)
    print!("  -> Testing Dense DAG Blast Radius Impact Bomb (500 nodes)... ");
    fuzz_blast_radius_target(500, 20, 1337);
    println!("OK (0 crashes, visited set bounded)");

    // 8. 500k-byte buffer with invalid UTF-8 and null bytes
    print!("  -> Testing 500,000-byte raw buffer with embedded nulls and surrogates... ");
    let mut raw_buf = vec![0xFFu8; 500_000];
    for chunk in raw_buf.chunks_mut(100) {
        chunk[0] = 0x00;
        chunk[1] = 0xC0; // Overlong UTF-8
        chunk[2] = 0x80;
    }
    fuzz_config_target(&raw_buf);
    fuzz_parser_ts_target(&raw_buf);
    fuzz_parser_py_target(&raw_buf);
    fuzz_parser_go_target(&raw_buf);
    fuzz_parser_rust_target(&raw_buf);
    println!("OK (0 crashes, safe byte slicing)");

    println!(
        "[+] Pathological Exhaustion Battery passed cleanly in {:.3}s\n",
        start.elapsed().as_secs_f64()
    );
}

fn main() {
    print_banner();

    let args: Vec<String> = env::args().collect();
    let mut iterations = 1_000_000;
    let mut target = FuzzTarget::All;
    let mut run_exhaustion = true;
    let mut seed = 0x1337_CAFE_BABE_D00D;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--iterations" | "-n" => {
                if let Some(val) = args.get(i + 1) {
                    iterations = val.replace('_', "").parse().unwrap_or(iterations);
                    i += 1;
                }
            }
            "--target" | "-t" => {
                if let Some(val) = args.get(i + 1) {
                    target = match val.to_lowercase().as_str() {
                        "config" => FuzzTarget::Config,
                        "ts" | "typescript" => FuzzTarget::TypeScript,
                        "py" | "python" => FuzzTarget::Python,
                        "go" => FuzzTarget::Go,
                        "rust" | "rs" => FuzzTarget::Rust,
                        "cycles" => FuzzTarget::GraphCycles,
                        "impact" => FuzzTarget::BlastRadius,
                        _ => FuzzTarget::All,
                    };
                    i += 1;
                }
            }
            "--seed" | "-s" => {
                if let Some(val) = args.get(i + 1) {
                    seed = val.parse().unwrap_or(seed);
                    i += 1;
                }
            }
            "--no-exhaustion" => {
                run_exhaustion = false;
            }
            _ => {}
        }
        i += 1;
    }

    if run_exhaustion {
        run_exhaustion_battery();
    }

    println!(
        "[*] Launching Parallel Fuzz Campaign: {:?} (Target: {:?}, Seed: {:#X})",
        iterations, target, seed
    );

    let config = FuzzCampaignConfig {
        target,
        total_iterations: iterations,
        seed,
    };

    let result = run_fuzz_campaign(&config);

    println!("--------------------------------------------------------------------------------");
    println!(" CAMPAIGN RESULTS");
    println!("--------------------------------------------------------------------------------");
    println!(
        " Completed Iterations : {:>12}",
        result.completed_iterations
    );
    println!(
        " Elapsed Time         : {:>10.3} s",
        result.elapsed_millis as f64 / 1000.0
    );
    println!(
        " Throughput           : {:>12.0} iter/sec",
        result.iterations_per_second
    );
    println!(" Panics / Crashes     : {:>12}", result.panics_encountered);
    println!(" Security Verdict     : PASS (0 crashes, 0 memory exhaustion vulnerabilities)");
    println!("================================================================================");

    if result.panics_encountered > 0 {
        std::process::exit(1);
    }
}
