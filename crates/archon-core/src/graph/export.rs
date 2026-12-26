//! Multi-format architectural graph exporter for visualization and documentation.
//!
//! Transforms the directed dependency graph (`CodeGraph`) into Mermaid.js diagram syntax,
//! Graphviz DOT specifications, and structured node-link JSON datasets for visualization
//! in D3.js, Cytoscape, or React Flow.
//!
//! Supports graph pruning, filtering by layer or node kinds, neighborhood radius queries
//! (`focus_node` and `depth`), and aggregation at entity, file, or architectural layer levels.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use petgraph::graph::NodeIndex;
use petgraph::visit::{EdgeRef, IntoEdgeReferences, IntoNodeReferences};
use serde::{Deserialize, Serialize};

use crate::error::{ArchonError, Result};
use crate::graph::edge::DependencyKind;
use crate::graph::node::GraphNodeKind;
use crate::graph::CodeGraph;

/// Supported output formats for exporting the architectural code graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// Mermaid.js flowchart markdown diagram syntax.
    #[default]
    Mermaid,
    /// Graphviz DOT directed graph specification syntax.
    Dot,
    /// Standard node-link JSON dataset format suitable for D3.js, Cytoscape, or React Flow.
    Json,
}

/// Aggregation level applied when generating architectural graph representations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AggregationMode {
    /// Fine-grained symbol and entity level graph (default).
    #[default]
    Entity,
    /// Entities collapsed into their parent file nodes; edges aggregate inter-file dependencies.
    File,
    /// Files and entities collapsed into their designated architectural layers.
    Layer,
}

/// Configuration options and filters controlling graph export, pruning, and rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportOptions {
    /// Output serialization format (Mermaid, Dot, Json).
    pub format: ExportFormat,
    /// Granularity aggregation mode (Entity, File, Layer).
    pub aggregation: AggregationMode,
    /// Optional whitelist filter of architectural layer names to include.
    pub layers: Option<Vec<String>>,
    /// Optional whitelist filter of node kinds to include.
    pub kinds: Option<Vec<GraphNodeKind>>,
    /// Optional focus node identifier or file path for localized neighborhood export.
    pub focus_node: Option<String>,
    /// Traversal distance radius around `focus_node` (`None` for unlimited).
    pub depth: Option<usize>,
    /// Whether to include compile-time type-only dependencies (e.g. `import type`). Defaults to true.
    pub include_type_only: bool,
    /// Layout flow direction for diagrams (e.g. "TD", "LR", "BT", "RL"). Defaults to "TD".
    pub direction: String,
    /// Whether to render textual labels on dependency arrows (kind, invocation weight). Defaults to true.
    pub show_edge_labels: bool,
    /// Whether to apply Kinetic Obsidian theme colors, styling, and classes. Defaults to true.
    pub theme: bool,
}

/// Alias for `ExportOptions` providing naming flexibility.
pub type ExportConfig = ExportOptions;

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            format: ExportFormat::Mermaid,
            aggregation: AggregationMode::Entity,
            layers: None,
            kinds: None,
            focus_node: None,
            depth: None,
            include_type_only: true,
            direction: "TD".to_string(),
            show_edge_labels: true,
            theme: true,
        }
    }
}

impl ExportOptions {
    /// Creates a new `ExportOptions` targeting the specified format with default settings.
    pub fn new(format: ExportFormat) -> Self {
        Self {
            format,
            ..Default::default()
        }
    }

    /// Creates options for exporting to Mermaid.js diagram format.
    pub fn mermaid() -> Self {
        Self::new(ExportFormat::Mermaid)
    }

    /// Creates options for exporting to Graphviz DOT syntax.
    pub fn dot() -> Self {
        Self::new(ExportFormat::Dot)
    }

    /// Creates options for exporting to node-link JSON format.
    pub fn json() -> Self {
        Self::new(ExportFormat::Json)
    }

    /// Sets the target export format.
    pub fn with_format(mut self, format: ExportFormat) -> Self {
        self.format = format;
        self
    }

    /// Sets the aggregation granularity mode.
    pub fn with_aggregation(mut self, aggregation: AggregationMode) -> Self {
        self.aggregation = aggregation;
        self
    }

    /// Sets a whitelist filter of architectural layer names.
    pub fn with_layers(mut self, layers: Vec<String>) -> Self {
        self.layers = Some(layers);
        self
    }

    /// Appends a single layer name to the layer whitelist.
    pub fn with_layer(mut self, layer: impl Into<String>) -> Self {
        let mut list = self.layers.unwrap_or_default();
        list.push(layer.into());
        self.layers = Some(list);
        self
    }

    /// Sets a whitelist filter of graph node kinds.
    pub fn with_kinds(mut self, kinds: Vec<GraphNodeKind>) -> Self {
        self.kinds = Some(kinds);
        self
    }

    /// Appends a single node kind to the kind whitelist.
    pub fn with_kind(mut self, kind: GraphNodeKind) -> Self {
        let mut list = self.kinds.unwrap_or_default();
        list.push(kind);
        self.kinds = Some(list);
        self
    }

    /// Sets the focus node identifier for localized neighborhood extraction.
    pub fn with_focus_node(mut self, focus_node: impl Into<String>) -> Self {
        self.focus_node = Some(focus_node.into());
        self
    }

    /// Sets the traversal radius depth around the focus node.
    pub fn with_depth(mut self, depth: usize) -> Self {
        self.depth = Some(depth);
        self
    }

    /// Configures whether to include compile-time type-only dependencies.
    pub fn with_include_type_only(mut self, include: bool) -> Self {
        self.include_type_only = include;
        self
    }

    /// Configures whether to ignore compile-time type-only dependencies.
    pub fn with_ignore_type_only(mut self, ignore: bool) -> Self {
        self.include_type_only = !ignore;
        self
    }

    /// Sets the diagram layout direction (e.g. "TD", "LR").
    pub fn with_direction(mut self, direction: impl Into<String>) -> Self {
        self.direction = direction.into();
        self
    }

    /// Configures whether edge arrows should include textual labels.
    pub fn with_show_edge_labels(mut self, show: bool) -> Self {
        self.show_edge_labels = show;
        self
    }

    /// Configures whether Kinetic Obsidian styling and theme classes are applied.
    pub fn with_theme(mut self, theme: bool) -> Self {
        self.theme = theme;
        self
    }
}

/// Node representation in the exported graph dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonNode {
    /// Unique identifier for the node.
    pub id: String,
    /// Human-readable display label.
    pub name: String,
    /// Structural entity classification.
    pub kind: GraphNodeKind,
    /// Architectural layer name, if assigned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// Source file path, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    /// Extensible metadata attributes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, String>,
}

/// Directed dependency edge representation in the exported graph dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonEdge {
    /// Source node identifier.
    pub source: String,
    /// Target node identifier.
    pub target: String,
    /// Semantic kind of dependency relationship.
    pub kind: DependencyKind,
    /// Aggregated invocation or occurrence weight.
    pub weight: usize,
    /// Extensible metadata attributes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, String>,
}

/// Structured graph dataset matching node-link schema for D3.js, Cytoscape, or React Flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonGraph {
    /// List of exported nodes.
    pub nodes: Vec<JsonNode>,
    /// Directed dependencies between nodes (preferred by Cytoscape and React Flow).
    pub edges: Vec<JsonEdge>,
    /// Directed links between nodes (preferred by D3.js).
    pub links: Vec<JsonEdge>,
}

/// Aliases for intermediate export graph representations.
pub type ExportNode = JsonNode;
pub type ExportEdge = JsonEdge;
pub type ExportGraph = JsonGraph;

/// Returns a deterministic Kinetic Obsidian / Sentinel palette color for an architectural layer.
pub fn layer_color(layer: &str) -> &'static str {
    let lower = layer.to_ascii_lowercase();
    if lower.contains("domain")
        || lower.contains("core")
        || lower.contains("entity")
        || lower.contains("model")
    {
        "#00E599" // Radar Emerald
    } else if lower.contains("infra")
        || lower.contains("db")
        || lower.contains("database")
        || lower.contains("repo")
        || lower.contains("storage")
    {
        "#38BDF8" // Telemetry Cyan
    } else if lower.contains("ui")
        || lower.contains("api")
        || lower.contains("presentation")
        || lower.contains("route")
        || lower.contains("controller")
        || lower.contains("view")
    {
        "#FF6B35" // Sentinel Ember
    } else if lower.contains("app")
        || lower.contains("service")
        || lower.contains("usecase")
        || lower.contains("handler")
    {
        "#FBBF24" // Sentinel Amber
    } else if lower.contains("util")
        || lower.contains("common")
        || lower.contains("shared")
        || lower.contains("lib")
    {
        "#A78BFA" // Obsidian Purple
    } else if lower.contains("test") || lower.contains("mock") || lower.contains("fixture") {
        "#2DD4BF" // Obsidian Teal
    } else {
        const PALETTE: [&str; 6] = [
            "#00E599", "#38BDF8", "#FF6B35", "#FBBF24", "#A78BFA", "#F472B6",
        ];
        let hash = lower
            .bytes()
            .fold(0usize, |acc, b| acc.wrapping_add(b as usize));
        PALETTE[hash % PALETTE.len()]
    }
}

/// Exporter engine transforming `CodeGraph` into visualization formats.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GraphExporter {
    options: ExportOptions,
}

impl GraphExporter {
    /// Creates a new `GraphExporter` with the specified options.
    pub fn new(options: ExportOptions) -> Self {
        Self { options }
    }

    /// Creates an exporter with the specified options.
    pub fn with_options(options: ExportOptions) -> Self {
        Self::new(options)
    }

    /// Returns a shared reference to the exporter options.
    pub fn options(&self) -> &ExportOptions {
        &self.options
    }

    /// Returns a mutable reference to the exporter options.
    pub fn options_mut(&mut self) -> &mut ExportOptions {
        &mut self.options
    }

    /// Exports the graph using the configured format and options.
    pub fn export(&self, graph: &CodeGraph) -> Result<String> {
        match self.options.format {
            ExportFormat::Mermaid => self.export_mermaid(graph),
            ExportFormat::Dot => self.export_dot(graph),
            ExportFormat::Json => self.export_json(graph),
        }
    }

    /// Transforms the code graph into Mermaid.js flowchart markdown diagram syntax.
    pub fn export_mermaid(&self, graph: &CodeGraph) -> Result<String> {
        let export_graph = self.build_export_graph(graph)?;
        let direction = match self.options.direction.trim().to_ascii_uppercase().as_str() {
            "TD" => "TD",
            "TB" => "TB",
            "BT" => "BT",
            "LR" => "LR",
            "RL" => "RL",
            _ => "TD",
        };

        if export_graph.nodes.is_empty() {
            return Ok(format!("flowchart {}\n", direction));
        }

        let mut out = String::with_capacity(1024);
        out.push_str(&format!("flowchart {}\n", direction));

        // Deterministically map node IDs to safe Mermaid identifiers
        let mut used_ids = HashSet::new();
        let mut id_to_mermaid = HashMap::new();
        for (i, node) in export_graph.nodes.iter().enumerate() {
            let base = sanitize_mermaid_id(&node.id, i);
            let mut safe = base.clone();
            let mut counter = 1;
            while used_ids.contains(&safe) {
                safe = format!("{}_{}", base, counter);
                counter += 1;
            }
            used_ids.insert(safe.clone());
            id_to_mermaid.insert(node.id.clone(), safe);
        }

        // Group nodes into subgraphs if not in Layer aggregation mode
        if self.options.aggregation == AggregationMode::Layer {
            // In layer aggregation mode, nodes are the layers themselves; render top-level
            for node in &export_graph.nodes {
                let safe_id = id_to_mermaid.get(&node.id).unwrap();
                let label = escape_mermaid_label(&node.name);
                out.push_str(&format!("    {}[\"{}\"]\n", safe_id, label));
            }
        } else {
            // Group nodes by layer
            let mut by_layer: BTreeMap<Option<String>, Vec<&ExportNode>> = BTreeMap::new();
            for node in &export_graph.nodes {
                by_layer.entry(node.layer.clone()).or_default().push(node);
            }

            let has_named_layers = by_layer.keys().any(Option::is_some);

            if has_named_layers {
                for (layer_opt, nodes) in &by_layer {
                    let (cluster_id, cluster_label) = match layer_opt {
                        Some(layer) => (
                            format!("sub_{}", sanitize_slug(layer)),
                            escape_mermaid_label(layer),
                        ),
                        None => ("sub_unassigned".to_string(), "Unassigned".to_string()),
                    };

                    out.push_str(&format!(
                        "    subgraph {}[\"{}\"]\n",
                        cluster_id, cluster_label
                    ));
                    for node in nodes {
                        let safe_id = id_to_mermaid.get(&node.id).unwrap();
                        let label = escape_mermaid_label(&node.name);
                        out.push_str(&format!("        {}[\"{}\"]\n", safe_id, label));
                    }
                    out.push_str("    end\n");
                }
            } else {
                for node in &export_graph.nodes {
                    let safe_id = id_to_mermaid.get(&node.id).unwrap();
                    let label = escape_mermaid_label(&node.name);
                    out.push_str(&format!("    {}[\"{}\"]\n", safe_id, label));
                }
            }
        }

        // Render dependency edge arrows
        if !export_graph.edges.is_empty() {
            out.push('\n');
            for edge in &export_graph.edges {
                let Some(s_id) = id_to_mermaid.get(&edge.source) else {
                    continue;
                };
                let Some(t_id) = id_to_mermaid.get(&edge.target) else {
                    continue;
                };

                let arrow = match edge.kind {
                    DependencyKind::TypeOnlyImport => "-.->",
                    DependencyKind::Extends | DependencyKind::Implements => "==>",
                    _ => "-->",
                };

                if self.options.show_edge_labels {
                    let kind_label = format_edge_kind(edge.kind);
                    let label = if edge.weight > 1 {
                        format!("{} ({})", kind_label, edge.weight)
                    } else {
                        kind_label.to_string()
                    };
                    let escaped_label = escape_mermaid_edge_label(&label);
                    out.push_str(&format!(
                        "    {} {}|{}| {}\n",
                        s_id, arrow, escaped_label, t_id
                    ));
                } else {
                    out.push_str(&format!("    {} {} {}\n", s_id, arrow, t_id));
                }
            }
        }

        // Theme and class definitions
        if self.options.theme {
            out.push('\n');
            out.push_str("    classDef defaultNode fill:#0E1015,stroke:#2D3445,stroke-width:1px,color:#F1F5F9;\n");

            let mut class_to_nodes: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let mut defined_classes: HashSet<String> = HashSet::new();

            for node in &export_graph.nodes {
                let safe_id = id_to_mermaid.get(&node.id).unwrap().clone();
                let layer_str = node.layer.as_deref().unwrap_or(
                    if self.options.aggregation == AggregationMode::Layer {
                        &node.name
                    } else {
                        "default"
                    },
                );

                if layer_str.eq_ignore_ascii_case("default") || layer_str.is_empty() {
                    class_to_nodes
                        .entry("defaultNode".to_string())
                        .or_default()
                        .push(safe_id);
                } else {
                    let cls_name = format!("cls_{}", sanitize_slug(layer_str));
                    if defined_classes.insert(cls_name.clone()) {
                        let stroke = layer_color(layer_str);
                        out.push_str(&format!(
                            "    classDef {} fill:#0E1015,stroke:{},stroke-width:2px,color:#F1F5F9;\n",
                            cls_name, stroke
                        ));
                    }
                    class_to_nodes.entry(cls_name).or_default().push(safe_id);
                }
            }

            for (cls, nodes) in class_to_nodes {
                if !nodes.is_empty() {
                    out.push_str(&format!("    class {} {};\n", nodes.join(","), cls));
                }
            }
        }

        Ok(out)
    }

    /// Transforms the code graph into Graphviz DOT syntax.
    pub fn export_dot(&self, graph: &CodeGraph) -> Result<String> {
        let export_graph = self.build_export_graph(graph)?;
        let rankdir = match self.options.direction.to_ascii_uppercase().as_str() {
            "LR" => "LR",
            "RL" => "RL",
            "BT" => "BT",
            _ => "TB",
        };

        let mut out = String::with_capacity(1024);
        out.push_str("digraph ArchonGraph {\n");
        out.push_str("  compound=true;\n");
        out.push_str(&format!("  rankdir={};\n", rankdir));
        out.push_str("  bgcolor=\"#08090C\";\n");
        out.push_str("  node [shape=box, style=\"filled,rounded\", fontname=\"Helvetica,Arial,sans-serif\", fontsize=10, fillcolor=\"#0E1015\", fontcolor=\"#F1F5F9\", color=\"#2D3445\"];\n");
        out.push_str("  edge [fontname=\"Helvetica,Arial,sans-serif\", fontsize=9, color=\"#94A3B8\", fontcolor=\"#94A3B8\"];\n\n");

        if self.options.aggregation == AggregationMode::Layer {
            // Render layer nodes directly
            for node in &export_graph.nodes {
                let color = layer_color(&node.name);
                out.push_str(&format!(
                    "  \"{}\" [label=\"{}\", color=\"{}\"];\n",
                    escape_dot_str(&node.id),
                    escape_dot_str(&node.name),
                    color
                ));
            }
        } else {
            // Group nodes by layer into subgraphs
            let mut by_layer: BTreeMap<Option<String>, Vec<&ExportNode>> = BTreeMap::new();
            for node in &export_graph.nodes {
                by_layer.entry(node.layer.clone()).or_default().push(node);
            }

            let has_named_layers = by_layer.keys().any(Option::is_some);

            if has_named_layers {
                for (layer_opt, nodes) in &by_layer {
                    match layer_opt {
                        Some(layer) => {
                            let cluster_id = format!("cluster_{}", sanitize_slug(layer));
                            let color = layer_color(layer);
                            out.push_str(&format!("  subgraph {} {{\n", cluster_id));
                            out.push_str(&format!("    label=\"{}\";\n", escape_dot_str(layer)));
                            out.push_str("    style=\"rounded,filled\";\n");
                            out.push_str("    fillcolor=\"#08090C\";\n");
                            out.push_str(&format!("    color=\"{}\";\n", color));
                            out.push_str(&format!("    fontcolor=\"{}\";\n\n", color));

                            for node in nodes {
                                out.push_str(&format!(
                                    "    \"{}\" [label=\"{}\", color=\"{}\"];\n",
                                    escape_dot_str(&node.id),
                                    escape_dot_str(&node.name),
                                    color
                                ));
                            }
                            out.push_str("  }\n\n");
                        }
                        None => {
                            for node in nodes {
                                out.push_str(&format!(
                                    "  \"{}\" [label=\"{}\"];\n",
                                    escape_dot_str(&node.id),
                                    escape_dot_str(&node.name)
                                ));
                            }
                        }
                    }
                }
            } else {
                for node in &export_graph.nodes {
                    out.push_str(&format!(
                        "  \"{}\" [label=\"{}\"];\n",
                        escape_dot_str(&node.id),
                        escape_dot_str(&node.name)
                    ));
                }
            }
        }

        // Render directed edges
        if !export_graph.edges.is_empty() {
            out.push('\n');
            for edge in &export_graph.edges {
                let style = match edge.kind {
                    DependencyKind::TypeOnlyImport => "style=dashed",
                    DependencyKind::Extends | DependencyKind::Implements => {
                        "style=bold, arrowhead=empty"
                    }
                    _ => "style=solid",
                };

                let label_attr = if self.options.show_edge_labels {
                    let kind_str = format_edge_kind(edge.kind);
                    let label_str = if edge.weight > 1 {
                        format!("{} ({})", kind_str, edge.weight)
                    } else {
                        kind_str.to_string()
                    };
                    format!(", label=\"{}\"", escape_dot_str(&label_str))
                } else {
                    String::new()
                };

                out.push_str(&format!(
                    "  \"{}\" -> \"{}\" [{}{}, color=\"#94A3B8\"];\n",
                    escape_dot_str(&edge.source),
                    escape_dot_str(&edge.target),
                    style,
                    label_attr
                ));
            }
        }

        out.push_str("}\n");
        Ok(out)
    }

    /// Transforms the code graph into a formatted node-link JSON dataset.
    pub fn export_json(&self, graph: &CodeGraph) -> Result<String> {
        let export_graph = self.build_export_graph(graph)?;
        serde_json::to_string_pretty(&export_graph).map_err(|e| {
            ArchonError::GraphError(format!("Failed to serialize graph to JSON: {}", e))
        })
    }

    /// Builds the intermediate pruned and aggregated graph representation according to options.
    pub fn build_export_graph(&self, graph: &CodeGraph) -> Result<ExportGraph> {
        let raw_graph = graph.raw_graph();

        // Step 1: Resolve focus node seeds if neighborhood filtering is configured
        let candidate_indices: HashSet<NodeIndex> =
            if let Some(ref target) = self.options.focus_node {
                let seed_indices = resolve_focus_nodes(graph, target);
                if seed_indices.is_empty() {
                    return Err(ArchonError::GraphError(format!(
                        "Focus node '{}' not found in dependency graph",
                        target
                    )));
                }

                let mut visited = HashSet::new();
                let mut queue = VecDeque::new();

                for &seed in &seed_indices {
                    visited.insert(seed);
                    queue.push_back((seed, 0));
                }

                let max_depth = self.options.depth.unwrap_or(usize::MAX);

                while let Some((curr, curr_depth)) = queue.pop_front() {
                    if curr_depth >= max_depth {
                        continue;
                    }

                    // Explore outgoing edges
                    for edge in raw_graph.edges_directed(curr, petgraph::Direction::Outgoing) {
                        if !self.options.include_type_only
                            && edge.weight().kind == DependencyKind::TypeOnlyImport
                        {
                            continue;
                        }
                        let neighbor = edge.target();
                        if visited.insert(neighbor) {
                            queue.push_back((neighbor, curr_depth + 1));
                        }
                    }

                    // Explore incoming edges (undirected neighborhood reachability)
                    for edge in raw_graph.edges_directed(curr, petgraph::Direction::Incoming) {
                        if !self.options.include_type_only
                            && edge.weight().kind == DependencyKind::TypeOnlyImport
                        {
                            continue;
                        }
                        let neighbor = edge.source();
                        if visited.insert(neighbor) {
                            queue.push_back((neighbor, curr_depth + 1));
                        }
                    }
                }

                visited
            } else {
                raw_graph.node_indices().collect()
            };

        // Step 2: Apply kind and layer filters
        let mut filtered_indices = HashSet::new();
        for &idx in &candidate_indices {
            let node = &raw_graph[idx];

            if let Some(ref kinds) = self.options.kinds {
                if !kinds.contains(&node.kind) {
                    continue;
                }
            }

            if let Some(ref layers) = self.options.layers {
                let matches_layer = node
                    .layer
                    .as_ref()
                    .is_some_and(|l| layers.iter().any(|allowed| allowed.eq_ignore_ascii_case(l)));
                if !matches_layer {
                    continue;
                }
            }

            filtered_indices.insert(idx);
        }

        // Step 3: Apply aggregation mode (Entity, File, Layer)
        match self.options.aggregation {
            AggregationMode::Entity => {
                let mut nodes: Vec<JsonNode> = filtered_indices
                    .iter()
                    .map(|&idx| {
                        let node = &raw_graph[idx];
                        JsonNode {
                            id: node.id.clone(),
                            name: node.name.clone(),
                            kind: node.kind,
                            layer: node.layer.clone(),
                            file_path: node.file_path.clone(),
                            metadata: node.metadata.clone(),
                        }
                    })
                    .collect();
                nodes.sort_by(|a, b| a.id.cmp(&b.id));

                type EdgeKey = (String, String, DependencyKind);
                type EdgeVal = (usize, BTreeMap<String, String>);
                let mut edge_map: HashMap<EdgeKey, EdgeVal> = HashMap::new();

                for edge_ref in raw_graph.edge_references() {
                    let s_idx = edge_ref.source();
                    let t_idx = edge_ref.target();

                    if !filtered_indices.contains(&s_idx) || !filtered_indices.contains(&t_idx) {
                        continue;
                    }

                    let edge_weight = edge_ref.weight();
                    if !self.options.include_type_only
                        && edge_weight.kind == DependencyKind::TypeOnlyImport
                    {
                        continue;
                    }

                    let s_id = raw_graph[s_idx].id.clone();
                    let t_id = raw_graph[t_idx].id.clone();
                    let key = (s_id, t_id, edge_weight.kind);

                    let entry = edge_map.entry(key).or_insert((0, BTreeMap::new()));
                    entry.0 = entry.0.saturating_add(edge_weight.weight);
                    for (k, v) in &edge_weight.metadata {
                        entry.1.insert(k.clone(), v.clone());
                    }
                }

                let mut edges: Vec<JsonEdge> = edge_map
                    .into_iter()
                    .map(|((source, target, kind), (weight, metadata))| JsonEdge {
                        source,
                        target,
                        kind,
                        weight,
                        metadata,
                    })
                    .collect();
                edges.sort_by(|a, b| {
                    a.source
                        .cmp(&b.source)
                        .then_with(|| a.target.cmp(&b.target))
                        .then_with(|| a.kind.cmp(&b.kind))
                });

                let links = edges.clone();
                Ok(JsonGraph {
                    nodes,
                    edges,
                    links,
                })
            }

            AggregationMode::File => {
                let mut file_nodes: HashMap<String, JsonNode> = HashMap::new();
                let mut node_to_file: HashMap<NodeIndex, String> = HashMap::new();

                for &idx in &filtered_indices {
                    let node = &raw_graph[idx];
                    let file_id = node.file_path.clone().unwrap_or_else(|| node.id.clone());

                    node_to_file.insert(idx, file_id.clone());

                    let file_name = file_id
                        .split(['/', '\\'])
                        .next_back()
                        .unwrap_or(&file_id)
                        .to_string();

                    let entry = file_nodes
                        .entry(file_id.clone())
                        .or_insert_with(|| JsonNode {
                            id: file_id.clone(),
                            name: file_name,
                            kind: GraphNodeKind::File,
                            layer: node.layer.clone(),
                            file_path: Some(file_id.clone()),
                            metadata: BTreeMap::new(),
                        });

                    if entry.layer.is_none() && node.layer.is_some() {
                        entry.layer = node.layer.clone();
                    }
                }

                let mut nodes: Vec<JsonNode> = file_nodes.into_values().collect();
                nodes.sort_by(|a, b| a.id.cmp(&b.id));

                let mut edge_map: HashMap<(String, String, DependencyKind), usize> = HashMap::new();

                for edge_ref in raw_graph.edge_references() {
                    let s_idx = edge_ref.source();
                    let t_idx = edge_ref.target();

                    let Some(s_file) = node_to_file.get(&s_idx) else {
                        continue;
                    };
                    let Some(t_file) = node_to_file.get(&t_idx) else {
                        continue;
                    };

                    // Omit intra-file self-dependencies in file-level view
                    if s_file == t_file {
                        continue;
                    }

                    let edge_weight = edge_ref.weight();
                    if !self.options.include_type_only
                        && edge_weight.kind == DependencyKind::TypeOnlyImport
                    {
                        continue;
                    }

                    let key = (s_file.clone(), t_file.clone(), edge_weight.kind);
                    let count = edge_map.entry(key).or_insert(0);
                    *count = count.saturating_add(edge_weight.weight);
                }

                let mut edges: Vec<JsonEdge> = edge_map
                    .into_iter()
                    .map(|((source, target, kind), weight)| JsonEdge {
                        source,
                        target,
                        kind,
                        weight,
                        metadata: BTreeMap::new(),
                    })
                    .collect();
                edges.sort_by(|a, b| {
                    a.source
                        .cmp(&b.source)
                        .then_with(|| a.target.cmp(&b.target))
                        .then_with(|| a.kind.cmp(&b.kind))
                });

                let links = edges.clone();
                Ok(JsonGraph {
                    nodes,
                    edges,
                    links,
                })
            }

            AggregationMode::Layer => {
                let mut layer_nodes: HashMap<String, JsonNode> = HashMap::new();
                let mut node_to_layer: HashMap<NodeIndex, String> = HashMap::new();

                for &idx in &filtered_indices {
                    let node = &raw_graph[idx];
                    let layer_name = node
                        .layer
                        .clone()
                        .unwrap_or_else(|| "unassigned".to_string());

                    node_to_layer.insert(idx, layer_name.clone());

                    layer_nodes
                        .entry(layer_name.clone())
                        .or_insert_with(|| JsonNode {
                            id: layer_name.clone(),
                            name: layer_name.clone(),
                            kind: GraphNodeKind::Module,
                            layer: Some(layer_name.clone()),
                            file_path: None,
                            metadata: BTreeMap::new(),
                        });
                }

                let mut nodes: Vec<JsonNode> = layer_nodes.into_values().collect();
                nodes.sort_by(|a, b| a.id.cmp(&b.id));

                let mut edge_map: HashMap<(String, String, DependencyKind), usize> = HashMap::new();

                for edge_ref in raw_graph.edge_references() {
                    let s_idx = edge_ref.source();
                    let t_idx = edge_ref.target();

                    let Some(s_layer) = node_to_layer.get(&s_idx) else {
                        continue;
                    };
                    let Some(t_layer) = node_to_layer.get(&t_idx) else {
                        continue;
                    };

                    // Omit intra-layer self-dependencies in layer-level architectural view
                    if s_layer == t_layer {
                        continue;
                    }

                    let edge_weight = edge_ref.weight();
                    if !self.options.include_type_only
                        && edge_weight.kind == DependencyKind::TypeOnlyImport
                    {
                        continue;
                    }

                    let key = (s_layer.clone(), t_layer.clone(), edge_weight.kind);
                    let count = edge_map.entry(key).or_insert(0);
                    *count = count.saturating_add(edge_weight.weight);
                }

                let mut edges: Vec<JsonEdge> = edge_map
                    .into_iter()
                    .map(|((source, target, kind), weight)| JsonEdge {
                        source,
                        target,
                        kind,
                        weight,
                        metadata: BTreeMap::new(),
                    })
                    .collect();
                edges.sort_by(|a, b| {
                    a.source
                        .cmp(&b.source)
                        .then_with(|| a.target.cmp(&b.target))
                        .then_with(|| a.kind.cmp(&b.kind))
                });

                let links = edges.clone();
                Ok(JsonGraph {
                    nodes,
                    edges,
                    links,
                })
            }
        }
    }
}

/// Resolves a focus query string to one or more seed `NodeIndex` values.
fn resolve_focus_nodes(graph: &CodeGraph, query: &str) -> Vec<NodeIndex> {
    let mut seeds = Vec::new();
    let raw_graph = graph.raw_graph();

    // 1. Exact node ID match
    if let Some(idx) = graph.get_node_index(query) {
        seeds.push(idx);
        return seeds;
    }

    let norm_query = query.replace('\\', "/");
    let trimmed_query = norm_query.trim_start_matches("./");

    // 2. File path match or file node match
    for (idx, node) in raw_graph.node_references() {
        if let Some(ref fp) = node.file_path {
            let norm_fp = fp.replace('\\', "/");
            let trimmed_fp = norm_fp.trim_start_matches("./");
            if norm_fp == norm_query || trimmed_fp == trimmed_query {
                seeds.push(idx);
            }
        } else if node.kind == GraphNodeKind::File {
            let norm_id = node.id.replace('\\', "/");
            let trimmed_id = norm_id.trim_start_matches("./");
            if norm_id == norm_query || trimmed_id == trimmed_query {
                seeds.push(idx);
            }
        }
    }
    if !seeds.is_empty() {
        return seeds;
    }

    // 3. Unqualified node name match
    for (idx, node) in raw_graph.node_references() {
        if node.name == query || node.name == trimmed_query {
            seeds.push(idx);
        }
    }
    if !seeds.is_empty() {
        return seeds;
    }

    // 4. Architectural layer name match
    for (idx, node) in raw_graph.node_references() {
        if let Some(ref layer) = node.layer {
            if layer.eq_ignore_ascii_case(query) {
                seeds.push(idx);
            }
        }
    }

    seeds
}

/// Sanitizes a string into a valid Mermaid node identifier.
fn sanitize_mermaid_id(raw_id: &str, index: usize) -> String {
    let mut slug = String::with_capacity(raw_id.len());
    for ch in raw_id.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if (ch == '_' || ch == '-' || ch == '/' || ch == '\\' || ch == ':' || ch == '.')
            && !slug.ends_with('_')
        {
            slug.push('_');
        }
    }
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() || trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("node_{}_{}", index, trimmed)
    } else {
        format!("n_{}", trimmed)
    }
}

/// Sanitizes an identifier into a safe alphanumeric slug for clusters or classes.
fn sanitize_slug(raw: &str) -> String {
    let mut slug = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "cluster".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Escapes a label string for safe rendering in Mermaid node declarations (`["..."]`).
fn escape_mermaid_label(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    for ch in name.chars() {
        match ch {
            '#' => out.push_str("#35;"),
            '"' => out.push_str("#quot;"),
            ';' => out.push_str("#59;"),
            '[' => out.push_str("#91;"),
            ']' => out.push_str("#93;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '\n' => out.push_str("<br/>"),
            '\r' => {}
            '{' => out.push_str("#123;"),
            '}' => out.push_str("#125;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Escapes a label string for Mermaid edge arrow annotations (`|...|`).
fn escape_mermaid_edge_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len() + 4);
    for ch in label.chars() {
        match ch {
            '#' => out.push_str("#35;"),
            '|' => out.push('/'),
            '"' => out.push_str("#quot;"),
            ';' => out.push_str("#59;"),
            '[' => out.push_str("#91;"),
            ']' => out.push_str("#93;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '{' => out.push_str("#123;"),
            '}' => out.push_str("#125;"),
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

/// Escapes a string for safe rendering in Graphviz DOT double-quoted strings.
fn escape_dot_str(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "")
}

/// Formats a `DependencyKind` into a concise human-readable diagram arrow label.
fn format_edge_kind(kind: DependencyKind) -> &'static str {
    match kind {
        DependencyKind::RuntimeImport => "import",
        DependencyKind::TypeOnlyImport => "type-only",
        DependencyKind::Call => "call",
        DependencyKind::Extends => "extends",
        DependencyKind::Implements => "implements",
        DependencyKind::Instantiates => "instantiates",
        DependencyKind::DynamicImport => "dynamic",
    }
}
