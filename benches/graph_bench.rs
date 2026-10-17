//! Graph benchmarks measuring Petgraph node insertion, edge creation,
//! and Tarjan SCC cycle detection on 10,000 to 100,000 node graphs.

use std::time::Duration;

use archon_core::graph::node::{GraphNode, GraphNodeKind};
use archon_core::graph::{CodeGraph, CycleDetector, DependencyKind, GraphEdge};
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use petgraph::stable_graph::StableDiGraph;

const PACKAGE_SIZE: usize = 25;

/// Helper to build a modular synthetic `StableDiGraph` with N nodes and directed edges,
/// matching realistic software architectures (bounded call-depth per package) and
/// containing 5 intentional circular dependency cycles.
fn build_benchmark_raw_graph(size: usize) -> StableDiGraph<GraphNode, GraphEdge> {
    let mut graph = StableDiGraph::new();
    let mut indices = Vec::with_capacity(size);

    for i in 0..size {
        let node = GraphNode::new(
            format!("pkg_{}/module_{}.ts", i / PACKAGE_SIZE, i % PACKAGE_SIZE),
            GraphNodeKind::File,
            format!("module_{}", i % PACKAGE_SIZE),
        );
        indices.push(graph.add_node(node));
    }

    let num_packages = size / PACKAGE_SIZE;

    for p in 0..num_packages {
        let base = p * PACKAGE_SIZE;
        for i in 0..(PACKAGE_SIZE - 1) {
            let edge = GraphEdge::new(DependencyKind::RuntimeImport);
            graph.add_edge(indices[base + i], indices[base + i + 1], edge);
        }

        if p > 0 {
            let edge = GraphEdge::new(DependencyKind::RuntimeImport);
            graph.add_edge(indices[base], indices[0], edge);
        }
    }

    // Add 5 intentional 3-hop cycles in the first 5 packages: module_0 -> module_1 -> module_2 -> module_0
    let cycle_count = 5.min(num_packages);
    for c in 0..cycle_count {
        let base = c * PACKAGE_SIZE;
        let edge = GraphEdge::new(DependencyKind::RuntimeImport);
        graph.add_edge(indices[base + 2], indices[base], edge);
    }

    graph
}

/// Helper to build a modular `CodeGraph` of a given size with cycles.
fn build_benchmark_code_graph(size: usize) -> CodeGraph {
    let mut graph = CodeGraph::new();
    let num_packages = size / PACKAGE_SIZE;

    for i in 0..size {
        let layer = match (i % PACKAGE_SIZE) % 4 {
            0 => "domain",
            1 => "application",
            2 => "infrastructure",
            _ => "presentation",
        };
        let node = GraphNode::new(
            format!("pkg_{}/module_{}.ts", i / PACKAGE_SIZE, i % PACKAGE_SIZE),
            GraphNodeKind::File,
            format!("module_{}", i % PACKAGE_SIZE),
        )
        .with_layer(layer);
        graph.add_or_get_node(node);
    }

    for p in 0..num_packages {
        for i in 0..(PACKAGE_SIZE - 1) {
            let edge = GraphEdge::new(DependencyKind::RuntimeImport);
            let _ = graph.add_edge(
                &format!("pkg_{p}/module_{}.ts", i),
                &format!("pkg_{p}/module_{}.ts", i + 1),
                edge,
            );
        }

        if p > 0 {
            let edge = GraphEdge::new(DependencyKind::RuntimeImport);
            let _ = graph.add_edge(&format!("pkg_{p}/module_0.ts"), "pkg_0/module_0.ts", edge);
        }
    }

    let cycle_count = 5.min(num_packages);
    for c in 0..cycle_count {
        let edge = GraphEdge::new(DependencyKind::RuntimeImport);
        let _ = graph.add_edge(
            &format!("pkg_{c}/module_2.ts"),
            &format!("pkg_{c}/module_0.ts"),
            edge,
        );
    }

    graph
}

fn bench_graph_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("graph_operations");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(1));

    let sizes = [10_000, 100_000];

    // 1. Node Insertion Benchmark
    for &size in &sizes {
        group.throughput(Throughput::Elements(size as u64));
        group.bench_function(BenchmarkId::new("node_insertion", size), |b| {
            b.iter(|| {
                let mut graph: StableDiGraph<GraphNode, GraphEdge> = StableDiGraph::new();
                for i in 0..size {
                    let node = GraphNode::new(
                        format!("node_{i}.ts"),
                        GraphNodeKind::File,
                        format!("node_{i}"),
                    );
                    graph.add_node(node);
                }
                criterion::black_box(graph);
            });
        });
    }

    // 2. Edge Creation Benchmark
    for &size in &sizes {
        group.throughput(Throughput::Elements(size as u64));
        group.bench_function(BenchmarkId::new("edge_creation", size), |b| {
            b.iter_batched(
                || {
                    let mut graph: StableDiGraph<GraphNode, GraphEdge> = StableDiGraph::new();
                    let indices: Vec<_> = (0..size)
                        .map(|i| {
                            graph.add_node(GraphNode::new(
                                format!("node_{i}.ts"),
                                GraphNodeKind::File,
                                format!("node_{i}"),
                            ))
                        })
                        .collect();
                    (graph, indices)
                },
                |(mut graph, indices)| {
                    let num_packages = size / PACKAGE_SIZE;
                    for p in 0..num_packages {
                        let base = p * PACKAGE_SIZE;
                        for i in 0..(PACKAGE_SIZE - 1) {
                            let edge = GraphEdge::new(DependencyKind::RuntimeImport);
                            graph.add_edge(indices[base + i], indices[base + i + 1], edge);
                        }
                    }
                    criterion::black_box(graph);
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    // 3. Tarjan SCC Cycle Detection Benchmark
    for &size in &sizes {
        let raw_graph = build_benchmark_raw_graph(size);
        group.throughput(Throughput::Elements(size as u64));
        group.bench_function(BenchmarkId::new("tarjan_scc", size), |b| {
            b.iter(|| {
                let sccs = petgraph::algo::tarjan_scc(&raw_graph);
                criterion::black_box(sccs);
            });
        });

        let code_graph = build_benchmark_code_graph(size);
        let detector = CycleDetector::new();
        group.bench_function(BenchmarkId::new("cycle_detector", size), |b| {
            b.iter(|| {
                let cycles = detector.detect_cycles(&code_graph);
                criterion::black_box(cycles);
            });
        });
    }

    group.finish();
}

criterion_group!(benches, bench_graph_operations);
criterion_main!(benches);
