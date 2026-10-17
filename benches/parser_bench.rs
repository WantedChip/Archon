//! Micro-benchmarks measuring single-file Tree-Sitter parsing throughput
//! for TypeScript, Python, Go, and Rust.

use std::time::Duration;

use archon_benches::{
    sample_go_source, sample_python_source, sample_rust_source, sample_typescript_source,
};
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

fn bench_parser_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("parser_throughput");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(1));

    // TypeScript parser micro-benchmark (~500-1000 LOC)
    {
        let ts_source = sample_typescript_source(15);
        let loc = ts_source.lines().count();
        let parser = TypeScriptParser::new();
        group.throughput(Throughput::Elements(loc as u64));
        group.bench_function(BenchmarkId::new("typescript", format!("{loc}_loc")), |b| {
            b.iter(|| {
                let res = parser
                    .parse("user.ts", &ts_source)
                    .expect("TS parse failed");
                criterion::black_box(res);
            });
        });
    }

    // Python parser micro-benchmark (~500-1000 LOC)
    {
        let py_source = sample_python_source(15);
        let loc = py_source.lines().count();
        let parser = PythonParser::new();
        group.throughput(Throughput::Elements(loc as u64));
        group.bench_function(BenchmarkId::new("python", format!("{loc}_loc")), |b| {
            b.iter(|| {
                let res = parser
                    .parse("user.py", &py_source)
                    .expect("Python parse failed");
                criterion::black_box(res);
            });
        });
    }

    // Go parser micro-benchmark (~500-1000 LOC)
    {
        let go_source = sample_go_source(15);
        let loc = go_source.lines().count();
        let parser = GoParser::new();
        group.throughput(Throughput::Elements(loc as u64));
        group.bench_function(BenchmarkId::new("go", format!("{loc}_loc")), |b| {
            b.iter(|| {
                let res = parser
                    .parse("user.go", &go_source)
                    .expect("Go parse failed");
                criterion::black_box(res);
            });
        });
    }

    // Rust parser micro-benchmark (~500-1000 LOC)
    {
        let rs_source = sample_rust_source(15);
        let loc = rs_source.lines().count();
        let parser = RustParser::new();
        group.throughput(Throughput::Elements(loc as u64));
        group.bench_function(BenchmarkId::new("rust", format!("{loc}_loc")), |b| {
            b.iter(|| {
                let res = parser
                    .parse("user.rs", &rs_source)
                    .expect("Rust parse failed");
                criterion::black_box(res);
            });
        });
    }

    group.finish();
}

criterion_group!(benches, bench_parser_throughput);
criterion_main!(benches);
