//! End-to-end macro-benchmarks measuring cold parse, warm cache parse,
//! rule evaluation, and SARIF generation on the synthetic 100k LOC fixture.

use std::time::Duration;

use archon_benches::generate_benchmark_monorepo;
use archon_cli::cli::CheckFormat;
use archon_cli::formatters::{create_formatter, ReportContext};
use archon_cli::scanner::scan_and_build_graph;
use archon_core::config::ArchonConfig;
use criterion::{criterion_group, criterion_main, Criterion};

fn bench_monorepo_100k(c: &mut Criterion) {
    let temp_dir =
        tempfile::tempdir().expect("Failed to create temporary directory for monorepo fixture");
    let fixture_path = temp_dir.path();

    // 1. Generate the synthetic 100k LOC monorepo fixture once
    println!("Generating synthetic 100k LOC monorepo fixture for macro-benchmarking...");
    generate_benchmark_monorepo(fixture_path, 100_000)
        .expect("Failed to generate 100k LOC monorepo fixture");

    let (config, cfg_path) =
        ArchonConfig::discover(fixture_path).expect("Failed to discover Archon config in fixture");
    let root = cfg_path.parent().unwrap_or(fixture_path).to_path_buf();

    let mut group = c.benchmark_group("monorepo_100k");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));

    // A. Cold Parse (full parse from scratch, no cache)
    group.bench_function("cold_parse", |b| {
        b.iter(|| {
            let res = scan_and_build_graph(&root, &config, true).expect("Cold scan failed");
            criterion::black_box(res);
        });
    });

    // Populate the disk cache for warm cache parsing
    let _ =
        scan_and_build_graph(&root, &config, false).expect("Initial cache populate scan failed");

    // B. Warm Cache Parse (relying on content-hashed incremental cache)
    group.bench_function("warm_cache_parse", |b| {
        b.iter(|| {
            let res = scan_and_build_graph(&root, &config, false).expect("Warm cache scan failed");
            criterion::black_box(res);
        });
    });

    // C. Rule Evaluation (evaluating layer boundaries & cycle detection)
    let scan_result = scan_and_build_graph(&root, &config, false)
        .expect("Scan for rule evaluation benchmark failed");
    group.bench_function("rule_evaluation", |b| {
        b.iter(|| {
            let mut violations = scan_result.engine.evaluate(&scan_result.graph);
            if config.cycles.enabled {
                violations.extend(
                    scan_result
                        .engine
                        .check_cycle_violations(&scan_result.graph),
                );
            }
            criterion::black_box(violations);
        });
    });

    // D. SARIF Generation
    let mut violations = scan_result.engine.evaluate(&scan_result.graph);
    if config.cycles.enabled {
        violations.extend(
            scan_result
                .engine
                .check_cycle_violations(&scan_result.graph),
        );
    }
    let summary = scan_result.engine.summary(&violations);
    let duration = Duration::from_millis(50);
    let edges_count = scan_result.graph.edge_count();
    let rules_count = config.rules.len()
        + if config.cycles.enabled { 1 } else { 0 }
        + if config.public_api.enabled { 1 } else { 0 };

    let context = ReportContext {
        violations: &violations,
        summary: &summary,
        files_scanned: scan_result.discovered_files.len(),
        edges_count,
        rules_count,
        duration,
        baseline_status: None,
        config: &config,
        root: root.clone(),
        strict: false,
        impact: None,
    };
    let formatter = create_formatter(CheckFormat::Sarif);

    group.bench_function("sarif_generation", |b| {
        b.iter(|| {
            let sarif_output = formatter
                .format_report(&context)
                .expect("SARIF formatting failed");
            criterion::black_box(sarif_output);
        });
    });

    // E. End-to-End Evaluation (<150ms verification)
    group.bench_function("end_to_end_evaluation", |b| {
        b.iter(|| {
            let scan_res = scan_and_build_graph(&root, &config, false)
                .expect("Scan for end-to-end evaluation failed");
            let mut e2e_violations = scan_res.engine.evaluate(&scan_res.graph);
            if config.cycles.enabled {
                e2e_violations.extend(scan_res.engine.check_cycle_violations(&scan_res.graph));
            }
            let e2e_summary = scan_res.engine.summary(&e2e_violations);
            let e2e_context = ReportContext {
                violations: &e2e_violations,
                summary: &e2e_summary,
                files_scanned: scan_res.discovered_files.len(),
                edges_count: scan_res.graph.edge_count(),
                rules_count,
                duration,
                baseline_status: None,
                config: &config,
                root: root.clone(),
                strict: false,
                impact: None,
            };
            let output = formatter
                .format_report(&e2e_context)
                .expect("End-to-end formatting failed");
            criterion::black_box(output);
        });
    });

    group.finish();
}

criterion_group!(benches, bench_monorepo_100k);
criterion_main!(benches);
