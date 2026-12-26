use std::collections::HashSet;

use archon_core::graph::export::{
    layer_color, AggregationMode, ExportFormat, ExportOptions, GraphExporter, JsonGraph,
};
use archon_core::graph::node::{GraphNode, GraphNodeKind};
use archon_core::graph::{CodeGraph, DependencyKind, GraphEdge};

#[test]
fn test_mermaid_export_syntax_and_clusters() {
    let mut graph = CodeGraph::new();

    // Setup domain layer
    let user = GraphNode::new("domain::User", GraphNodeKind::Type, "User")
        .with_file_path("src/domain/user.rs")
        .with_layer("Domain");
    let order = GraphNode::new("domain::Order", GraphNodeKind::Type, "Order")
        .with_file_path("src/domain/order.rs")
        .with_layer("Domain");

    // Setup infrastructure layer
    let repo = GraphNode::new("infra::UserRepo", GraphNodeKind::Type, "UserRepository")
        .with_file_path("src/infra/repo.rs")
        .with_layer("Infrastructure");

    // Setup UI layer
    let controller = GraphNode::new("ui::UserController", GraphNodeKind::Type, "UserController")
        .with_file_path("src/ui/controller.rs")
        .with_layer("UI");

    // Unassigned node
    let helper = GraphNode::new("util::Helper", GraphNodeKind::Function, "format_date")
        .with_file_path("src/util/helper.rs");

    graph.add_or_get_node(user);
    graph.add_or_get_node(order);
    graph.add_or_get_node(repo);
    graph.add_or_get_node(controller);
    graph.add_or_get_node(helper);

    // Dependencies
    graph
        .add_edge(
            "ui::UserController",
            "domain::User",
            GraphEdge::new(DependencyKind::Call).with_weight(3),
        )
        .unwrap();
    graph
        .add_edge(
            "ui::UserController",
            "infra::UserRepo",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "infra::UserRepo",
            "domain::User",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();
    graph
        .add_edge(
            "domain::Order",
            "domain::User",
            GraphEdge::new(DependencyKind::Extends),
        )
        .unwrap();

    let mermaid = graph.to_mermaid().expect("mermaid export succeeds");

    // Diagram header
    assert!(
        mermaid.starts_with("flowchart TD"),
        "Should start with flowchart TD"
    );

    // Subgraphs for layers
    assert!(
        mermaid.contains("subgraph sub_domain[\"Domain\"]"),
        "Should contain Domain subgraph"
    );
    assert!(
        mermaid.contains("subgraph sub_infrastructure[\"Infrastructure\"]"),
        "Should contain Infrastructure subgraph"
    );
    assert!(
        mermaid.contains("subgraph sub_ui[\"UI\"]"),
        "Should contain UI subgraph"
    );
    assert!(
        mermaid.contains("subgraph sub_unassigned[\"Unassigned\"]"),
        "Should contain Unassigned subgraph"
    );

    // Edge arrows and annotations
    assert!(
        mermaid.contains("-->|call (3)|"),
        "Should contain call edge with weight annotation"
    );
    assert!(
        mermaid.contains("-->|import|"),
        "Should contain runtime import edge"
    );
    assert!(
        mermaid.contains("-.->|type-only|"),
        "Should contain dashed type-only edge"
    );
    assert!(
        mermaid.contains("==>|extends|"),
        "Should contain thick extends edge"
    );

    // Kinetic Obsidian class definitions
    assert!(
        mermaid.contains("classDef defaultNode"),
        "Should define defaultNode class"
    );
    assert!(
        mermaid.contains("classDef cls_domain fill:#0E1015,stroke:#00E599"),
        "Should style Domain with Radar Emerald"
    );
    assert!(
        mermaid.contains("classDef cls_infrastructure fill:#0E1015,stroke:#38BDF8"),
        "Should style Infrastructure with Telemetry Cyan"
    );
    assert!(
        mermaid.contains("classDef cls_ui fill:#0E1015,stroke:#FF6B35"),
        "Should style UI with Sentinel Ember"
    );
}

#[test]
fn test_dot_export_syntax_and_clusters() {
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(
        GraphNode::new("app::Model", GraphNodeKind::Type, "Model").with_layer("Domain"),
    );
    graph.add_or_get_node(
        GraphNode::new("app::Database", GraphNodeKind::Type, "Database")
            .with_layer("Infrastructure"),
    );
    graph.add_or_get_node(
        GraphNode::new("app::Routes", GraphNodeKind::Function, "register_routes").with_layer("API"),
    );

    graph
        .add_edge(
            "app::Routes",
            "app::Model",
            GraphEdge::new(DependencyKind::Call).with_weight(2),
        )
        .unwrap();
    graph
        .add_edge(
            "app::Database",
            "app::Model",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();

    let dot = graph.to_dot().expect("dot export succeeds");

    // Syntax validation
    assert!(dot.starts_with("digraph ArchonGraph {"));
    assert!(dot.contains("compound=true;"));
    assert!(dot.contains("rankdir=TB;"));
    assert!(dot.contains("bgcolor=\"#08090C\";"));

    // Clusters
    assert!(dot.contains("subgraph cluster_domain {"));
    assert!(dot.contains("label=\"Domain\";"));
    assert!(dot.contains("color=\"#00E599\";"));

    assert!(dot.contains("subgraph cluster_infrastructure {"));
    assert!(dot.contains("label=\"Infrastructure\";"));
    assert!(dot.contains("color=\"#38BDF8\";"));

    assert!(dot.contains("subgraph cluster_api {"));
    assert!(dot.contains("label=\"API\";"));
    assert!(dot.contains("color=\"#FF6B35\";"));

    // Directed edges
    assert!(dot.contains("\"app::Routes\" -> \"app::Model\" [style=solid, label=\"call (2)\""));
    assert!(dot.contains("\"app::Database\" -> \"app::Model\" [style=dashed, label=\"type-only\""));
    assert!(dot.ends_with("}\n"));
}

#[test]
fn test_json_export_node_link_schema() {
    let mut graph = CodeGraph::new();

    let node1 = GraphNode::new("core::User", GraphNodeKind::Type, "User")
        .with_file_path("src/core/user.rs")
        .with_layer("Core")
        .with_metadata("orm", "diesel");
    let node2 = GraphNode::new("api::Handler", GraphNodeKind::Function, "handle_request")
        .with_file_path("src/api/handler.rs")
        .with_layer("API");

    graph.add_or_get_node(node1);
    graph.add_or_get_node(node2);

    graph
        .add_edge(
            "api::Handler",
            "core::User",
            GraphEdge::new(DependencyKind::Call)
                .with_weight(4)
                .with_metadata("http_method", "GET"),
        )
        .unwrap();

    let json_str = graph.to_json().expect("json export succeeds");

    // Parse into structured JsonGraph
    let json_graph: JsonGraph = serde_json::from_str(&json_str).expect("valid node-link JSON");

    assert_eq!(json_graph.nodes.len(), 2);
    assert_eq!(json_graph.edges.len(), 1);
    assert_eq!(json_graph.links.len(), 1);
    assert_eq!(json_graph.edges, json_graph.links);

    // Verify node attributes
    let user_node = json_graph
        .nodes
        .iter()
        .find(|n| n.id == "core::User")
        .expect("user node exists");
    assert_eq!(user_node.name, "User");
    assert_eq!(user_node.kind, GraphNodeKind::Type);
    assert_eq!(user_node.layer.as_deref(), Some("Core"));
    assert_eq!(user_node.file_path.as_deref(), Some("src/core/user.rs"));
    assert_eq!(
        user_node.metadata.get("orm").map(String::as_str),
        Some("diesel")
    );

    // Verify edge attributes
    let edge = &json_graph.edges[0];
    assert_eq!(edge.source, "api::Handler");
    assert_eq!(edge.target, "core::User");
    assert_eq!(edge.kind, DependencyKind::Call);
    assert_eq!(edge.weight, 4);
    assert_eq!(
        edge.metadata.get("http_method").map(String::as_str),
        Some("GET")
    );
}

#[test]
fn test_subgraph_filtering_large_1000_node_graph() {
    let mut graph = CodeGraph::new();

    // Create 1,200 nodes (300 in each of 4 layers)
    let layers = ["Domain", "Infrastructure", "Application", "UI"];
    let kinds = [
        GraphNodeKind::File,
        GraphNodeKind::Type,
        GraphNodeKind::Function,
        GraphNodeKind::Symbol,
    ];

    for i in 0..1200 {
        let layer = layers[i % layers.len()];
        let kind = kinds[i % kinds.len()];
        let id = format!("node_{}", i);
        let name = format!("Entity_{}", i);
        let file = format!("src/{}/file_{}.rs", layer.to_ascii_lowercase(), i / 4);

        let node = GraphNode::new(&id, kind, &name)
            .with_layer(layer)
            .with_file_path(file);
        graph.add_or_get_node(node);
    }

    // Connect node_0 (Domain, File) to several direct neighbors
    graph
        .add_edge(
            "node_1",
            "node_0",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "node_2",
            "node_0",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "node_0",
            "node_3",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    // 2-hop neighbor: node_3 -> node_4
    graph
        .add_edge(
            "node_3",
            "node_4",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    assert_eq!(graph.node_count(), 1200);

    // 1. Filter by Layer: only Domain (300 nodes out of 1,200)
    let domain_options = ExportOptions::json().with_layer("Domain");
    let domain_json = graph
        .export_json(&domain_options)
        .expect("export domain succeeds");
    let domain_graph: JsonGraph = serde_json::from_str(&domain_json).unwrap();
    assert_eq!(domain_graph.nodes.len(), 300);
    assert!(domain_graph
        .nodes
        .iter()
        .all(|n| n.layer.as_deref() == Some("Domain")));

    // 2. Filter by Node Kind: only File
    let file_options = ExportOptions::json().with_kind(GraphNodeKind::File);
    let file_json = graph
        .export_json(&file_options)
        .expect("export file succeeds");
    let file_graph: JsonGraph = serde_json::from_str(&file_json).unwrap();
    assert_eq!(file_graph.nodes.len(), 300);
    assert!(file_graph
        .nodes
        .iter()
        .all(|n| n.kind == GraphNodeKind::File));

    // 3. Subgraph Neighborhood: Focus on node_0 with depth = 1 (1-hop radius)
    // node_0 is connected to node_1 (incoming), node_2 (incoming), node_3 (outgoing) -> 4 nodes total
    let focus_1_options = ExportOptions::json()
        .with_focus_node("node_0")
        .with_depth(1);
    let focus_1_json = graph
        .export_json(&focus_1_options)
        .expect("export focus depth 1 succeeds");
    let focus_1_graph: JsonGraph = serde_json::from_str(&focus_1_json).unwrap();
    assert_eq!(
        focus_1_graph.nodes.len(),
        4,
        "Depth 1 should prune 1,200 nodes down to exactly 4 nodes"
    );
    let ids: HashSet<&str> = focus_1_graph.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(ids.contains("node_0"));
    assert!(ids.contains("node_1"));
    assert!(ids.contains("node_2"));
    assert!(ids.contains("node_3"));
    assert!(!ids.contains("node_4"), "node_4 is at distance 2");

    // 4. Subgraph Neighborhood: Focus on node_0 with depth = 2 (adds node_4)
    let focus_2_options = ExportOptions::json()
        .with_focus_node("node_0")
        .with_depth(2);
    let focus_2_json = graph
        .export_json(&focus_2_options)
        .expect("export focus depth 2 succeeds");
    let focus_2_graph: JsonGraph = serde_json::from_str(&focus_2_json).unwrap();
    assert_eq!(
        focus_2_graph.nodes.len(),
        5,
        "Depth 2 should include node_4 (5 nodes total)"
    );
    let ids_2: HashSet<&str> = focus_2_graph.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(ids_2.contains("node_4"));
}

#[test]
fn test_aggregation_modes_layer_vs_file_vs_symbol() {
    let mut graph = CodeGraph::new();

    // Domain file 1: user.rs
    graph.add_or_get_node(
        GraphNode::new("src/user.rs", GraphNodeKind::File, "user.rs")
            .with_file_path("src/user.rs")
            .with_layer("Domain"),
    );
    graph.add_or_get_node(
        GraphNode::new("user::User", GraphNodeKind::Type, "User")
            .with_file_path("src/user.rs")
            .with_layer("Domain"),
    );
    graph.add_or_get_node(
        GraphNode::new("user::validate", GraphNodeKind::Function, "validate")
            .with_file_path("src/user.rs")
            .with_layer("Domain"),
    );

    // Domain file 2: order.rs
    graph.add_or_get_node(
        GraphNode::new("src/order.rs", GraphNodeKind::File, "order.rs")
            .with_file_path("src/order.rs")
            .with_layer("Domain"),
    );
    graph.add_or_get_node(
        GraphNode::new("order::Order", GraphNodeKind::Type, "Order")
            .with_file_path("src/order.rs")
            .with_layer("Domain"),
    );

    // API file: controller.rs
    graph.add_or_get_node(
        GraphNode::new("src/controller.rs", GraphNodeKind::File, "controller.rs")
            .with_file_path("src/controller.rs")
            .with_layer("API"),
    );
    graph.add_or_get_node(
        GraphNode::new("ctl::UserController", GraphNodeKind::Type, "UserController")
            .with_file_path("src/controller.rs")
            .with_layer("API"),
    );

    // Intra-file dependency (user.rs: User -> validate)
    graph
        .add_edge(
            "user::User",
            "user::validate",
            GraphEdge::new(DependencyKind::Call).with_weight(1),
        )
        .unwrap();

    // Inter-file dependencies
    // controller.rs -> user.rs (weight 2)
    graph
        .add_edge(
            "ctl::UserController",
            "user::User",
            GraphEdge::new(DependencyKind::Call).with_weight(2),
        )
        .unwrap();
    // controller.rs -> order.rs (weight 1)
    graph
        .add_edge(
            "ctl::UserController",
            "src/order.rs",
            GraphEdge::new(DependencyKind::RuntimeImport).with_weight(1),
        )
        .unwrap();
    // order.rs -> user.rs (weight 3)
    graph
        .add_edge(
            "order::Order",
            "user::User",
            GraphEdge::new(DependencyKind::Call).with_weight(3),
        )
        .unwrap();

    // 1. Symbol/Entity Level Aggregation (default)
    let entity_options = ExportOptions::json().with_aggregation(AggregationMode::Entity);
    let entity_exporter = GraphExporter::new(entity_options);
    let entity_graph = entity_exporter.build_export_graph(&graph).unwrap();
    assert_eq!(entity_graph.nodes.len(), 7, "All 7 entities/files present");
    assert_eq!(entity_graph.edges.len(), 4, "All 4 dependencies present");

    // 2. File Level Aggregation
    let file_options = ExportOptions::json().with_aggregation(AggregationMode::File);
    let file_exporter = GraphExporter::new(file_options);
    let file_graph = file_exporter.build_export_graph(&graph).unwrap();
    assert_eq!(
        file_graph.nodes.len(),
        3,
        "Aggregated to 3 file nodes: user.rs, order.rs, controller.rs"
    );
    // Intra-file edge (User -> validate) is excluded; 3 inter-file edges remain:
    // controller.rs -> user.rs (weight 2)
    // controller.rs -> order.rs (weight 1)
    // order.rs -> user.rs (weight 3)
    assert_eq!(file_graph.edges.len(), 3);
    let ctl_to_user = file_graph
        .edges
        .iter()
        .find(|e| e.source == "src/controller.rs" && e.target == "src/user.rs")
        .expect("controller to user edge exists");
    assert_eq!(ctl_to_user.weight, 2);

    let order_to_user = file_graph
        .edges
        .iter()
        .find(|e| e.source == "src/order.rs" && e.target == "src/user.rs")
        .expect("order to user edge exists");
    assert_eq!(order_to_user.weight, 3);

    // 3. Layer Level Aggregation
    let layer_options = ExportOptions::json().with_aggregation(AggregationMode::Layer);
    let layer_exporter = GraphExporter::new(layer_options);
    let layer_graph = layer_exporter.build_export_graph(&graph).unwrap();
    assert_eq!(
        layer_graph.nodes.len(),
        2,
        "Aggregated to 2 layer nodes: Domain, API"
    );
    // Cross-layer edges: API -> Domain (weight 2 + weight 1 = 3)
    // Intra-layer edge (order.rs -> user.rs, both in Domain) is excluded
    assert_eq!(
        layer_graph.edges.len(),
        2,
        "API -> Domain edges (Call: 2, RuntimeImport: 1)"
    );
    let total_cross_layer_weight: usize = layer_graph
        .edges
        .iter()
        .filter(|e| e.source == "API" && e.target == "Domain")
        .map(|e| e.weight)
        .sum();
    assert_eq!(
        total_cross_layer_weight, 3,
        "Aggregated cross-layer weight is 2 + 1 = 3"
    );

    // Test Mermaid layer export format
    let mermaid_layer = graph
        .export_mermaid(&ExportOptions::mermaid().with_aggregation(AggregationMode::Layer))
        .unwrap();
    assert!(mermaid_layer.contains("[\"Domain\"]"));
    assert!(mermaid_layer.contains("[\"API\"]"));
    assert!(
        !mermaid_layer.contains("subgraph sub_domain"),
        "Layer mode should not wrap layer nodes in subgraphs"
    );
}

#[test]
fn test_escaping_quotes_and_special_characters() {
    let mut graph = CodeGraph::new();

    let node1 = GraphNode::new(
        "app::models/item-v1::User<T>",
        GraphNodeKind::Type,
        "User<T> \"Admin\"",
    )
    .with_file_path("src/models/user-item.ts")
    .with_layer("Domain & Core");

    let node2 = GraphNode::new(
        "app::routes::Handler::[v2]",
        GraphNodeKind::Function,
        "handle \"auth\" (test)",
    )
    .with_layer("API / V2");

    graph.add_or_get_node(node1);
    graph.add_or_get_node(node2);

    graph
        .add_edge(
            "app::routes::Handler::[v2]",
            "app::models/item-v1::User<T>",
            GraphEdge::new(DependencyKind::Call).with_weight(1),
        )
        .unwrap();

    // 1. Mermaid Escaping
    let mermaid = graph.to_mermaid().unwrap();
    assert!(
        mermaid.contains("#quot;Admin#quot;"),
        "Quotes in node label should be escaped to #quot;"
    );
    assert!(
        mermaid.contains("#lt;T#gt;"),
        "Angle brackets in node label should be escaped to #lt; and #gt;"
    );
    assert!(
        mermaid.contains("subgraph sub_domain_core[\"Domain & Core\"]"),
        "Layer label with & should be quoted"
    );

    // 2. DOT Escaping
    let dot = graph.to_dot().unwrap();
    assert!(
        dot.contains("label=\"User<T> \\\"Admin\\\"\""),
        "DOT labels should escape double quotes with backslash"
    );
    assert!(
        dot.contains("label=\"handle \\\"auth\\\" (test)\""),
        "DOT labels should escape quotes"
    );

    // 3. JSON Escaping
    let json = graph.to_json().unwrap();
    let parsed: JsonGraph = serde_json::from_str(&json).expect("valid JSON with escaped quotes");
    assert_eq!(parsed.nodes.len(), 2);
    let n1 = parsed
        .nodes
        .iter()
        .find(|n| n.id == "app::models/item-v1::User<T>")
        .unwrap();
    assert_eq!(n1.name, "User<T> \"Admin\"");
}

#[test]
fn test_codegraph_convenience_methods() {
    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::new("A", GraphNodeKind::Module, "ModuleA"));
    graph.add_or_get_node(GraphNode::new("B", GraphNodeKind::Module, "ModuleB"));
    graph
        .add_edge("A", "B", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();

    // to_mermaid
    let m = graph.to_mermaid().unwrap();
    assert!(m.contains("ModuleA"));
    assert!(m.contains("ModuleB"));

    // to_dot
    let d = graph.to_dot().unwrap();
    assert!(d.contains("\"A\" -> \"B\""));

    // to_json
    let j = graph.to_json().unwrap();
    assert!(j.contains("\"ModuleA\""));

    // export enum
    let dot_str = graph.export(ExportFormat::Dot).unwrap();
    assert!(dot_str.contains("digraph ArchonGraph"));

    // export_with_options
    let opts = ExportOptions::mermaid().with_direction("LR");
    let lr_mermaid = graph.export_with_options(&opts).unwrap();
    assert!(lr_mermaid.contains("flowchart LR"));
}

#[test]
fn test_type_only_filtering() {
    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::new("Client", GraphNodeKind::Type, "Client"));
    graph.add_or_get_node(GraphNode::new("Server", GraphNodeKind::Type, "Server"));
    graph.add_or_get_node(GraphNode::new("Types", GraphNodeKind::Type, "Types"));

    graph
        .add_edge(
            "Client",
            "Server",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "Client",
            "Types",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();

    // With type-only included
    let json_with_types: JsonGraph = serde_json::from_str(
        &graph
            .export_json(&ExportOptions::json().with_include_type_only(true))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(json_with_types.edges.len(), 2);

    // With type-only excluded
    let json_no_types: JsonGraph = serde_json::from_str(
        &graph
            .export_json(&ExportOptions::json().with_ignore_type_only(true))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        json_no_types.edges.len(),
        1,
        "Type-only edge should be excluded"
    );
    assert_eq!(json_no_types.edges[0].target, "Server");
}

#[test]
fn test_empty_graph_export() {
    let graph = CodeGraph::new();

    let mermaid = graph.to_mermaid().unwrap();
    assert_eq!(mermaid, "flowchart TD\n");

    let dot = graph.to_dot().unwrap();
    assert!(dot.contains("digraph ArchonGraph {"));
    assert!(dot.ends_with("}\n"));

    let json_str = graph.to_json().unwrap();
    let json_graph: JsonGraph = serde_json::from_str(&json_str).unwrap();
    assert!(json_graph.nodes.is_empty());
    assert!(json_graph.edges.is_empty());
}

#[test]
fn test_unknown_focus_node_returns_error() {
    let graph = CodeGraph::new();
    let opts = ExportOptions::json().with_focus_node("missing::entity");
    let err = graph.export_json(&opts).unwrap_err();
    assert!(err.to_string().contains("missing::entity"));
}

#[test]
fn test_layer_color_palette() {
    assert_eq!(layer_color("Domain"), "#00E599"); // Emerald
    assert_eq!(layer_color("core"), "#00E599");
    assert_eq!(layer_color("Infrastructure"), "#38BDF8"); // Cyan
    assert_eq!(layer_color("database"), "#38BDF8");
    assert_eq!(layer_color("UI"), "#FF6B35"); // Ember
    assert_eq!(layer_color("api_routes"), "#FF6B35");
    assert_eq!(layer_color("Application"), "#FBBF24"); // Amber
    assert_eq!(layer_color("services"), "#FBBF24");
    assert_eq!(layer_color("common_utils"), "#A78BFA"); // Purple
    assert_eq!(layer_color("mock_fixtures"), "#2DD4BF"); // Teal

    // Deterministic fallback for unknown layer
    let c1 = layer_color("some_custom_layer");
    let c2 = layer_color("some_custom_layer");
    assert_eq!(c1, c2);
    assert!(c1.starts_with('#'));
}

#[test]
fn test_mermaid_direction_allowlist_and_label_injection_hardening() {
    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::new(
        "a",
        GraphNodeKind::Module,
        "A#;[]{}<>\"\n%%{init:{\"theme\":\"dark\"}}%%",
    ));
    graph.add_or_get_node(GraphNode::new("b", GraphNodeKind::Module, "B"));
    graph
        .add_edge("a", "b", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();

    // Invalid direction injection falls back to TD
    let opts = ExportOptions::mermaid().with_direction("LR\nclick A href \"javascript:alert(1)\"");
    let mermaid = graph.export_mermaid(&opts).unwrap();
    assert!(mermaid.starts_with("flowchart TD\n"));
    assert!(!mermaid.contains("javascript:alert"));
    assert!(mermaid.contains("#35;"));
    assert!(mermaid.contains("#59;"));
    assert!(mermaid.contains("#91;"));
    assert!(mermaid.contains("#93;"));
    assert!(mermaid.contains("#123;"));
    assert!(mermaid.contains("#125;"));
    assert!(mermaid.contains("#lt;"));
    assert!(mermaid.contains("#gt;"));
    assert!(mermaid.contains("#quot;"));
}
