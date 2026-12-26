//! Cycle detection and Strongly Connected Components (SCC) analysis for `CodeGraph`.
//!
//! Utilizes Tarjan's Strongly Connected Components algorithm (`petgraph::algo::tarjan_scc`)
//! and bounded BFS path extraction on the directed dependency graph to identify circular
//! import loops across files and architectural packages.
//!
//! Key capabilities:
//! - Identifies all strongly connected subgraphs with size > 1 and self-referential loops (`A -> A`).
//! - Extracts the minimal elementary circular dependency path (e.g. `A.ts -> B.ts -> C.ts -> A.ts`).
//! - Supports cycle depth limits if configured (`cycles.max_depth`).
//! - Allows filtering cycles by edge kind (`cycles.ignore_type_only: true`).
//! - Suggests optimal cycle-break points based on edge weights and type-only import candidates.

use std::collections::{HashMap, HashSet, VecDeque};

use petgraph::graph::NodeIndex;
use petgraph::stable_graph::StableDiGraph;
use petgraph::visit::EdgeRef;
use serde::{Deserialize, Serialize};

use crate::config::CyclesConfig;
use crate::graph::edge::{DependencyKind, GraphEdge};
use crate::graph::node::{GraphNode, GraphNodeKind};
use crate::graph::CodeGraph;
use crate::types::Span;

/// A single step or directed hop along a detected circular dependency path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleStep {
    /// Origin node identifier.
    pub from: String,
    /// Target node identifier.
    pub to: String,
    /// Origin file path, if known.
    pub from_file: Option<String>,
    /// Target file path, if known.
    pub to_file: Option<String>,
    /// Nature of this dependency relationship (e.g. runtime vs. type-only import).
    pub kind: DependencyKind,
    /// Invocation or reference count weight.
    pub weight: usize,
    /// Exact source code span of the call site or import statement, if available.
    pub span: Option<Span>,
    /// 1-based source code line of the import or reference, if available.
    pub line: Option<usize>,
    /// 1-based source code column of the import or reference, if available.
    pub column: Option<usize>,
}

/// Suggested edge to break in order to resolve a circular dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleBreakPoint {
    /// Origin node identifier of the candidate edge to decouple.
    pub from: String,
    /// Target node identifier of the candidate edge to decouple.
    pub to: String,
    /// Explanation of why this edge is recommended as the break point.
    pub reason: String,
    /// Nature of the candidate edge.
    pub kind: DependencyKind,
    /// Invocation weight of the candidate edge.
    pub weight: usize,
    /// Source code span of the candidate edge, if available.
    pub span: Option<Span>,
    /// 1-based line of the candidate edge, if available.
    pub line: Option<usize>,
    /// 1-based column of the candidate edge, if available.
    pub column: Option<usize>,
}

/// A detected circular dependency loop in the code graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedCycle {
    /// Ordered list of node identifiers along the cycle, closing with the initial node.
    /// E.g. `["src/a.ts", "src/b.ts", "src/c.ts", "src/a.ts"]`.
    pub nodes: Vec<String>,
    /// Ordered sequence of steps/edges connecting adjacent nodes along the cycle path.
    pub steps: Vec<CycleStep>,
    /// Unique participating files in this circular dependency loop.
    pub files: Vec<String>,
    /// Whether this cycle consists exclusively of compile-time type-only imports.
    pub is_type_only: bool,
    /// Length of the cycle in number of directed edges/hops.
    pub length: usize,
    /// Suggested break point for decoupling this cycle.
    pub break_point: Option<CycleBreakPoint>,
}

/// Cycle detector implementing Tarjan's Strongly Connected Components algorithm
/// and bounded BFS cycle extraction over `CodeGraph`.
#[derive(Debug, Clone, Default)]
pub struct CycleDetector {
    /// Active circular dependency configuration.
    config: CyclesConfig,
}

impl CycleDetector {
    /// Creates a new `CycleDetector` with default configuration.
    pub fn new() -> Self {
        Self {
            config: CyclesConfig::default(),
        }
    }

    /// Creates a new `CycleDetector` configured with a custom `CyclesConfig`.
    pub fn with_config(config: CyclesConfig) -> Self {
        Self { config }
    }

    /// Returns a shared reference to the active `CyclesConfig`.
    pub fn config(&self) -> &CyclesConfig {
        &self.config
    }

    /// Detects all circular dependency loops in the provided `CodeGraph`.
    ///
    /// Evaluates strongly connected components, extracts minimal elementary cycles,
    /// filters cycles by edge kind if configured, and calculates break points.
    pub fn detect_cycles(&self, graph: &CodeGraph) -> Vec<DetectedCycle> {
        if !self.config.enabled {
            return Vec::new();
        }

        let raw_graph = graph.raw_graph();
        if raw_graph.node_count() == 0 || raw_graph.edge_count() == 0 {
            return Vec::new();
        }

        let sccs = petgraph::algo::tarjan_scc(raw_graph);
        let mut detected_cycles = Vec::new();
        let mut seen_canonical: HashSet<Vec<String>> = HashSet::new();

        for scc in sccs {
            if scc.is_empty() {
                continue;
            }

            if scc.len() == 1 {
                // Check for 1-node self-referential loop (u -> u) across all parallel edges
                let u = scc[0];
                let self_edge = raw_graph
                    .edges_connecting(u, u)
                    .find(|e| !self.config.ignore_type_only || !e.weight().kind.is_type_only());
                if let Some(edge_ref) = self_edge {
                    let edge = edge_ref.weight();
                    let is_type_only = edge.kind.is_type_only();
                    if self.config.ignore_type_only && is_type_only {
                        continue;
                    }

                    if let Some(max_depth) = self.config.max_depth {
                        if max_depth < 1 {
                            continue;
                        }
                    }

                    let u_node = &raw_graph[u];
                    let u_file = u_node.file_path.clone().or_else(|| {
                        if u_node.kind == GraphNodeKind::File {
                            Some(u_node.id.clone())
                        } else {
                            None
                        }
                    });

                    let span = edge.call_sites.first().cloned();
                    let line = span
                        .as_ref()
                        .map(|s| s.start.line)
                        .or_else(|| u_node.span.as_ref().map(|s| s.start.line));
                    let column = span
                        .as_ref()
                        .map(|s| s.start.column)
                        .or_else(|| u_node.span.as_ref().map(|s| s.start.column));

                    let step = CycleStep {
                        from: u_node.id.clone(),
                        to: u_node.id.clone(),
                        from_file: u_file.clone(),
                        to_file: u_file.clone(),
                        kind: edge.kind,
                        weight: edge.weight,
                        span,
                        line,
                        column,
                    };

                    let break_point = CycleBreakPoint {
                        from: u_node.id.clone(),
                        to: u_node.id.clone(),
                        reason: "Self-referential loop".to_string(),
                        kind: edge.kind,
                        weight: edge.weight,
                        span,
                        line,
                        column,
                    };

                    let nodes = vec![u_node.id.clone(), u_node.id.clone()];
                    let files = match u_file {
                        Some(f) => vec![f],
                        None => vec![u_node.id.clone()],
                    };

                    detected_cycles.push(DetectedCycle {
                        nodes,
                        steps: vec![step],
                        files,
                        is_type_only,
                        length: 1,
                        break_point: Some(break_point),
                    });
                }
                continue;
            }

            // scc.len() > 1: extract minimal elementary cycles
            self.extract_scc_cycles(raw_graph, &scc, &mut seen_canonical, &mut detected_cycles);
        }

        detected_cycles
    }

    /// Extracts elementary cycles from a strongly connected subgraph.
    fn extract_scc_cycles(
        &self,
        graph: &StableDiGraph<GraphNode, GraphEdge>,
        scc: &[NodeIndex],
        seen_canonical: &mut HashSet<Vec<String>>,
        detected: &mut Vec<DetectedCycle>,
    ) {
        let scc_set: HashSet<NodeIndex> = scc.iter().copied().collect();
        let is_large_scc = scc.len() > 100;
        let mut covered_nodes: HashSet<NodeIndex> = HashSet::new();

        for &u in scc {
            if is_large_scc && covered_nodes.contains(&u) {
                continue;
            }

            for neighbor in graph.neighbors_directed(u, petgraph::Direction::Outgoing) {
                if !scc_set.contains(&neighbor) || neighbor == u {
                    continue;
                }

                // Find shortest directed path from neighbor back to u.
                // If ignore_type_only is enabled and the shortest path yields a purely
                // type-only cycle, retry while excluding type-only edges so a shorter
                // type-only cycle cannot mask a longer runtime cycle.
                let Some(initial_path) =
                    self.find_shortest_scc_path(graph, neighbor, u, &scc_set, false)
                else {
                    continue;
                };

                let mut cycle_indices = Vec::with_capacity(initial_path.len() + 1);
                cycle_indices.push(u);
                cycle_indices.extend(initial_path);

                let mut cycle_length = cycle_indices.len().saturating_sub(1);
                let mut canonical_ids = self.canonicalize_cycle(graph, &cycle_indices);
                let (mut steps, mut is_type_only) =
                    self.build_cycle_steps(graph, &canonical_ids, &cycle_indices);

                if self.config.ignore_type_only && is_type_only {
                    if let Some(rt_path) =
                        self.find_shortest_scc_path(graph, neighbor, u, &scc_set, true)
                    {
                        cycle_indices.clear();
                        cycle_indices.push(u);
                        cycle_indices.extend(rt_path);
                        cycle_length = cycle_indices.len().saturating_sub(1);
                        canonical_ids = self.canonicalize_cycle(graph, &cycle_indices);
                        let built = self.build_cycle_steps(graph, &canonical_ids, &cycle_indices);
                        steps = built.0;
                        is_type_only = built.1;
                    } else {
                        continue;
                    }
                }

                if self.config.ignore_type_only && is_type_only {
                    continue;
                }

                if let Some(max_depth) = self.config.max_depth {
                    if cycle_length > max_depth {
                        continue;
                    }
                }

                if !seen_canonical.insert(canonical_ids.clone()) {
                    continue;
                }

                let break_point = self.suggest_break_point(&steps);
                let files = self.extract_unique_files(graph, &cycle_indices);

                for &idx in &cycle_indices[..cycle_length] {
                    covered_nodes.insert(idx);
                }

                detected.push(DetectedCycle {
                    nodes: canonical_ids,
                    steps,
                    files,
                    is_type_only,
                    length: cycle_length,
                    break_point,
                });
            }
        }
    }

    /// Finds the shortest directed path from `start` to `target` inside `scc_set` using BFS.
    fn find_shortest_scc_path(
        &self,
        graph: &StableDiGraph<GraphNode, GraphEdge>,
        start: NodeIndex,
        target: NodeIndex,
        scc_set: &HashSet<NodeIndex>,
        exclude_type_only: bool,
    ) -> Option<Vec<NodeIndex>> {
        if start == target {
            return Some(vec![target]);
        }

        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        let mut parent = HashMap::new();

        queue.push_back(start);
        visited.insert(start);

        let mut found = false;
        while let Some(current) = queue.pop_front() {
            if current == target {
                found = true;
                break;
            }

            for edge_ref in graph.edges_directed(current, petgraph::Direction::Outgoing) {
                if exclude_type_only && edge_ref.weight().kind.is_type_only() {
                    continue;
                }
                let next = edge_ref.target();
                if !scc_set.contains(&next) {
                    continue;
                }

                if next == target {
                    parent.insert(next, current);
                    found = true;
                    break;
                }

                if visited.insert(next) {
                    parent.insert(next, current);
                    queue.push_back(next);
                }
            }

            if found {
                break;
            }
        }

        if !found {
            return None;
        }

        let mut path = Vec::new();
        let mut curr = target;
        path.push(curr);
        while curr != start {
            curr = *parent.get(&curr)?;
            path.push(curr);
        }
        path.reverse();

        if let Some(max_depth) = self.config.max_depth {
            // Overall cycle length will be path.len() (since path includes start..=target)
            if path.len() > max_depth {
                return None;
            }
        }

        Some(path)
    }

    /// Produces a canonical representation of a cycle path by cyclically shifting it
    /// so that the lexicographically smallest node identifier is at position 0.
    fn canonicalize_cycle(
        &self,
        graph: &StableDiGraph<GraphNode, GraphEdge>,
        cycle_indices: &[NodeIndex],
    ) -> Vec<String> {
        let k = cycle_indices.len().saturating_sub(1);
        if k == 0 {
            return Vec::new();
        }

        let node_ids: Vec<String> = cycle_indices[..k]
            .iter()
            .map(|&idx| graph[idx].id.clone())
            .collect();

        let mut min_idx = 0;
        for i in 1..k {
            if node_ids[i] < node_ids[min_idx] {
                min_idx = i;
            }
        }

        let mut canonical = Vec::with_capacity(k + 1);
        for i in 0..k {
            canonical.push(node_ids[(min_idx + i) % k].clone());
        }
        canonical.push(node_ids[min_idx].clone());
        canonical
    }

    /// Builds ordered `CycleStep` items along the cycle path and assesses whether the cycle is purely type-only.
    fn build_cycle_steps(
        &self,
        graph: &StableDiGraph<GraphNode, GraphEdge>,
        canonical_ids: &[String],
        cycle_indices: &[NodeIndex],
    ) -> (Vec<CycleStep>, bool) {
        let k = cycle_indices.len().saturating_sub(1);
        if k == 0 || canonical_ids.len() < 2 {
            return (Vec::new(), false);
        }

        // Map node ID to its NodeIndex in the cycle for fast lookups
        let id_to_idx: HashMap<String, NodeIndex> = cycle_indices[..k]
            .iter()
            .map(|&idx| (graph[idx].id.clone(), idx))
            .collect();

        let mut steps = Vec::with_capacity(k);
        let mut all_type_only = true;

        for i in 0..k {
            let from_id = &canonical_ids[i];
            let to_id = &canonical_ids[i + 1];

            let from_idx = id_to_idx.get(from_id).copied();
            let to_idx = id_to_idx.get(to_id).copied();

            let edge_info = match (from_idx, to_idx) {
                (Some(s), Some(t)) => graph
                    .find_edge(s, t)
                    .and_then(|e| graph.edge_weight(e))
                    .cloned(),
                _ => None,
            };

            let from_node = from_idx.map(|idx| &graph[idx]);
            let to_node = to_idx.map(|idx| &graph[idx]);

            let from_file = from_node.and_then(|n| {
                n.file_path.clone().or_else(|| {
                    if n.kind == GraphNodeKind::File {
                        Some(n.id.clone())
                    } else {
                        None
                    }
                })
            });

            let to_file = to_node.and_then(|n| {
                n.file_path.clone().or_else(|| {
                    if n.kind == GraphNodeKind::File {
                        Some(n.id.clone())
                    } else {
                        None
                    }
                })
            });

            let (kind, weight, span, line, column) = match edge_info {
                Some(edge) => {
                    let span = edge.call_sites.first().cloned();
                    let line = span
                        .as_ref()
                        .map(|s| s.start.line)
                        .or_else(|| from_node.and_then(|n| n.span.as_ref().map(|s| s.start.line)));
                    let column = span.as_ref().map(|s| s.start.column).or_else(|| {
                        from_node.and_then(|n| n.span.as_ref().map(|s| s.start.column))
                    });
                    if !edge.kind.is_type_only() {
                        all_type_only = false;
                    }
                    (edge.kind, edge.weight, span, line, column)
                }
                None => {
                    all_type_only = false;
                    (
                        DependencyKind::RuntimeImport,
                        1,
                        None,
                        from_node.and_then(|n| n.span.as_ref().map(|s| s.start.line)),
                        from_node.and_then(|n| n.span.as_ref().map(|s| s.start.column)),
                    )
                }
            };

            steps.push(CycleStep {
                from: from_id.clone(),
                to: to_id.clone(),
                from_file,
                to_file,
                kind,
                weight,
                span,
                line,
                column,
            });
        }

        (steps, all_type_only)
    }

    /// Evaluates the sequence of cycle steps to suggest an optimal break point.
    ///
    /// Prioritizes type-only imports (which decouple compilation without runtime logic alterations),
    /// followed by the dependency edge with the lowest invocation or reference count weight.
    fn suggest_break_point(&self, steps: &[CycleStep]) -> Option<CycleBreakPoint> {
        if steps.is_empty() {
            return None;
        }

        // 1. Prioritize type-only imports
        let type_only_steps: Vec<&CycleStep> =
            steps.iter().filter(|s| s.kind.is_type_only()).collect();
        if !type_only_steps.is_empty() {
            let best = type_only_steps.iter().min_by_key(|s| s.weight).unwrap();
            return Some(CycleBreakPoint {
                from: best.from.clone(),
                to: best.to.clone(),
                reason: format!(
                    "Type-only import candidate with lowest invocation weight (weight: {})",
                    best.weight
                ),
                kind: best.kind,
                weight: best.weight,
                span: best.span,
                line: best.line,
                column: best.column,
            });
        }

        // 2. Fall back to edge with lowest invocation weight
        let best = steps.iter().min_by_key(|s| s.weight).unwrap();
        Some(CycleBreakPoint {
            from: best.from.clone(),
            to: best.to.clone(),
            reason: format!(
                "Lowest invocation weight (weight: {}, lowest coupling)",
                best.weight
            ),
            kind: best.kind,
            weight: best.weight,
            span: best.span,
            line: best.line,
            column: best.column,
        })
    }

    /// Extracts ordered unique participating files in the cycle.
    fn extract_unique_files(
        &self,
        graph: &StableDiGraph<GraphNode, GraphEdge>,
        cycle_indices: &[NodeIndex],
    ) -> Vec<String> {
        let mut files = Vec::new();
        let mut seen = HashSet::new();

        let k = cycle_indices.len().saturating_sub(1);
        for &idx in &cycle_indices[..k] {
            let node = &graph[idx];
            let file_path = node.file_path.clone().unwrap_or_else(|| node.id.clone());

            if seen.insert(file_path.clone()) {
                files.push(file_path);
            }
        }

        files
    }
}
