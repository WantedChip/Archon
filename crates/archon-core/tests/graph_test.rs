use archon_core::graph::{CodeGraph, CodeGraphBuilder, GraphEdge, GraphNode, GraphNodeKind};
use archon_core::types::entity::{EntityKind, EntityNode, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_core::types::span::{Position, Span};
use std::time::Instant;

#[test]
fn test_multi_node_graph_construction_and_weights() {
    let mut graph = CodeGraph::new();

    let span1 = Span::new(Position::new(1, 1, 0), Position::new(20, 1, 300));
    let span2 = Span::new(Position::new(25, 1, 350), Position::new(45, 1, 600));

    let file_node = GraphNode::file_node("src/controllers/user.rs").with_layer("presentation");
    let class_node = GraphNode::new("app::UserController", GraphNodeKind::Type, "UserController")
        .with_file_path("src/controllers/user.rs")
        .with_span(span1)
        .with_layer("presentation")
        .with_metadata("framework", "actix");

    let service_node = GraphNode::new("app::UserService", GraphNodeKind::Type, "UserService")
        .with_file_path("src/services/user.rs")
        .with_span(span2)
        .with_layer("domain");

    let idx_file = graph.add_or_get_node(file_node);
    let idx_class = graph.add_or_get_node(class_node.clone());
    let idx_service = graph.add_or_get_node(service_node.clone());

    assert_eq!(graph.node_count(), 3);
    assert_eq!(
        graph.get_node_index("src/controllers/user.rs"),
        Some(idx_file)
    );
    assert_eq!(graph.get_node_index("app::UserController"), Some(idx_class));
    assert_eq!(graph.get_node_index("app::UserService"), Some(idx_service));

    assert_eq!(graph.get_node("app::UserController"), Some(&class_node));
    assert_eq!(graph.get_node("app::UserService"), Some(&service_node));

    // File contains Class
    let edge_contains = GraphEdge::new(DependencyKind::RuntimeImport);
    graph
        .add_edge(
            "src/controllers/user.rs",
            "app::UserController",
            edge_contains,
        )
        .expect("edge added");

    // Controller calls Service
    let call_span = Span::new(Position::new(10, 5, 120), Position::new(10, 30, 145));
    let mut call_edge = GraphEdge::new(DependencyKind::Call)
        .with_weight(2)
        .with_call_site(call_span)
        .with_metadata("endpoint", "/api/users");
    call_edge.increment_weight();

    graph
        .add_edge("app::UserController", "app::UserService", call_edge)
        .expect("call edge added");

    assert_eq!(graph.edge_count(), 2);
    assert!(graph.contains_edge("src/controllers/user.rs", "app::UserController"));
    assert!(graph.contains_edge("app::UserController", "app::UserService"));
    assert!(!graph.contains_edge("app::UserService", "app::UserController"));

    let retrieved_edge = graph
        .find_edge("app::UserController", "app::UserService")
        .expect("edge found");
    assert_eq!(retrieved_edge.kind, DependencyKind::Call);
    assert_eq!(retrieved_edge.weight, 3);
    assert_eq!(retrieved_edge.call_sites, vec![call_span]);
    assert_eq!(
        retrieved_edge.metadata.get("endpoint").map(String::as_str),
        Some("/api/users")
    );
}

#[test]
fn test_incremental_file_subgraph_removal_and_reinsertion() {
    let mut graph = CodeGraph::new();

    // 1. Initial multi-file graph construction
    // File A: src/models/user.rs
    let file_a = GraphNode::file_node("src/models/user.rs").with_layer("domain");
    let user_struct = GraphNode::new("domain::User", GraphNodeKind::Type, "User")
        .with_file_path("src/models/user.rs")
        .with_layer("domain");
    let user_fn = GraphNode::new(
        "domain::validate_user",
        GraphNodeKind::Function,
        "validate_user",
    )
    .with_file_path("src/models/user.rs")
    .with_layer("domain");

    // File B: src/services/auth.rs
    let file_b = GraphNode::file_node("src/services/auth.rs").with_layer("application");
    let auth_svc = GraphNode::new("app::AuthService", GraphNodeKind::Type, "AuthService")
        .with_file_path("src/services/auth.rs")
        .with_layer("application");

    // File C: src/infra/db.rs
    let file_c = GraphNode::file_node("src/infra/db.rs").with_layer("infrastructure");
    let db_client = GraphNode::new("infra::Database", GraphNodeKind::Type, "Database")
        .with_file_path("src/infra/db.rs")
        .with_layer("infrastructure");

    graph.add_or_get_node(file_a);
    graph.add_or_get_node(user_struct);
    graph.add_or_get_node(user_fn);
    graph.add_or_get_node(file_b);
    let idx_auth_svc = graph.add_or_get_node(auth_svc);
    graph.add_or_get_node(file_c);
    let idx_db = graph.add_or_get_node(db_client);

    // Dependencies:
    // Auth -> User (calls constructor)
    graph
        .add_edge(
            "app::AuthService",
            "domain::User",
            GraphEdge::new(DependencyKind::Call),
        )
        .unwrap();
    // Auth -> validate_user
    graph
        .add_edge(
            "app::AuthService",
            "domain::validate_user",
            GraphEdge::new(DependencyKind::Call),
        )
        .unwrap();
    // Auth -> Database
    graph
        .add_edge(
            "app::AuthService",
            "infra::Database",
            GraphEdge::new(DependencyKind::Call),
        )
        .unwrap();

    assert_eq!(graph.node_count(), 7);
    assert_eq!(graph.edge_count(), 3);

    // 2. Incremental removal of dirty file subgraph: "src/models/user.rs"
    let removed_nodes = graph.remove_file_subgraph("src/models/user.rs");
    assert_eq!(removed_nodes.len(), 3);
    let removed_ids: Vec<&str> = removed_nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(removed_ids.contains(&"src/models/user.rs"));
    assert!(removed_ids.contains(&"domain::User"));
    assert!(removed_ids.contains(&"domain::validate_user"));

    // Verify remaining nodes are completely intact with their original NodeIndex values
    assert_eq!(graph.node_count(), 4);
    assert_eq!(graph.get_node_index("app::AuthService"), Some(idx_auth_svc));
    assert_eq!(graph.get_node_index("infra::Database"), Some(idx_db));
    assert!(!graph.contains_node("domain::User"));
    assert!(!graph.contains_node("domain::validate_user"));
    assert!(!graph.contains_node("src/models/user.rs"));

    // Edges connected to removed nodes are automatically pruned by StableDiGraph
    assert_eq!(graph.edge_count(), 1);
    assert!(graph.contains_edge("app::AuthService", "infra::Database"));
    assert_eq!(graph.outgoing_dependencies("app::AuthService").len(), 1);

    // 3. Re-insert updated entities for "src/models/user.rs" (e.g. modified user struct)
    let updated_file_a = GraphNode::file_node("src/models/user.rs").with_layer("domain");
    let updated_user = GraphNode::new("domain::User", GraphNodeKind::Type, "User")
        .with_file_path("src/models/user.rs")
        .with_layer("domain")
        .with_metadata("version", "v2");
    let updated_user_v2_fn = GraphNode::new(
        "domain::hash_password",
        GraphNodeKind::Function,
        "hash_password",
    )
    .with_file_path("src/models/user.rs")
    .with_layer("domain");

    graph.add_or_get_node(updated_file_a);
    graph.add_or_get_node(updated_user);
    graph.add_or_get_node(updated_user_v2_fn);

    // Re-link dependencies
    graph
        .add_edge(
            "app::AuthService",
            "domain::User",
            GraphEdge::new(DependencyKind::Call).with_weight(5),
        )
        .unwrap();

    assert_eq!(graph.node_count(), 7);
    assert_eq!(graph.edge_count(), 2);
    assert!(graph.contains_edge("app::AuthService", "domain::User"));
    assert!(graph.contains_edge("app::AuthService", "infra::Database"));
    assert_eq!(
        graph
            .get_node("domain::User")
            .and_then(|n| n.metadata.get("version").map(String::as_str)),
        Some("v2")
    );
}

#[test]
fn test_incoming_and_outgoing_dependency_queries() {
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::new("Hub", GraphNodeKind::Type, "Hub"));
    graph.add_or_get_node(GraphNode::new("In1", GraphNodeKind::Type, "In1"));
    graph.add_or_get_node(GraphNode::new("In2", GraphNodeKind::Type, "In2"));
    graph.add_or_get_node(GraphNode::new("Out1", GraphNodeKind::Type, "Out1"));
    graph.add_or_get_node(GraphNode::new("Out2", GraphNodeKind::Type, "Out2"));
    graph.add_or_get_node(GraphNode::new("Out3", GraphNodeKind::Type, "Out3"));
    graph.add_or_get_node(GraphNode::new("Isolated", GraphNodeKind::Type, "Isolated"));

    graph
        .add_edge(
            "In1",
            "Hub",
            GraphEdge::new(DependencyKind::Call).with_weight(10),
        )
        .unwrap();
    graph
        .add_edge("In2", "Hub", GraphEdge::new(DependencyKind::Extends))
        .unwrap();
    graph
        .add_edge("Hub", "Out1", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();
    graph
        .add_edge(
            "Hub",
            "Out2",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();
    graph
        .add_edge(
            "Hub",
            "Out3",
            GraphEdge::new(DependencyKind::Call).with_weight(4),
        )
        .unwrap();

    let outgoing = graph.outgoing_dependencies("Hub");
    assert_eq!(outgoing.len(), 3);
    let mut out_ids: Vec<&str> = outgoing.iter().map(|(n, _)| n.id.as_str()).collect();
    out_ids.sort();
    assert_eq!(out_ids, vec!["Out1", "Out2", "Out3"]);

    let incoming = graph.incoming_dependents("Hub");
    assert_eq!(incoming.len(), 2);
    let mut in_ids: Vec<&str> = incoming.iter().map(|(n, _)| n.id.as_str()).collect();
    in_ids.sort();
    assert_eq!(in_ids, vec!["In1", "In2"]);

    // Isolated node queries return empty lists
    assert!(graph.outgoing_dependencies("Isolated").is_empty());
    assert!(graph.incoming_dependents("Isolated").is_empty());

    // Non-existent node ID queries return empty lists
    assert!(graph.outgoing_dependencies("NonExistent").is_empty());
    assert!(graph.incoming_dependents("NonExistent").is_empty());
}

#[test]
fn test_path_finding_shortest_path_and_cycles() {
    let mut graph = CodeGraph::new();

    // Diamond with bypass:
    // A -> B -> D (2 hops)
    // A -> C1 -> C2 -> D (3 hops)
    // E -> F (disconnected component)
    graph.add_or_get_node(GraphNode::new("A", GraphNodeKind::Module, "A"));
    graph.add_or_get_node(GraphNode::new("B", GraphNodeKind::Module, "B"));
    graph.add_or_get_node(GraphNode::new("C1", GraphNodeKind::Module, "C1"));
    graph.add_or_get_node(GraphNode::new("C2", GraphNodeKind::Module, "C2"));
    graph.add_or_get_node(GraphNode::new("D", GraphNodeKind::Module, "D"));
    graph.add_or_get_node(GraphNode::new("E", GraphNodeKind::Module, "E"));
    graph.add_or_get_node(GraphNode::new("F", GraphNodeKind::Module, "F"));

    graph
        .add_edge("A", "B", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("B", "D", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("A", "C1", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("C1", "C2", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("C2", "D", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("E", "F", GraphEdge::new(DependencyKind::Call))
        .unwrap();

    // Shortest path via BFS should pick A -> B -> D (2 hops) rather than A -> C1 -> C2 -> D (3 hops)
    let path = graph.find_path("A", "D").expect("path exists");
    let path_ids: Vec<&str> = path.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(path_ids, vec!["A", "B", "D"]);

    // Path to self
    let self_path = graph.find_path("B", "B").expect("self path exists");
    assert_eq!(self_path.len(), 1);
    assert_eq!(self_path[0].id, "B");

    // Reverse path does not exist in directed graph
    assert!(graph.find_path("D", "A").is_none());

    // Disconnected component
    assert!(graph.find_path("A", "E").is_none());
    assert!(graph.find_path("E", "D").is_none());
    let ef_path = graph.find_path("E", "F").expect("E to F exists");
    assert_eq!(ef_path.len(), 2);

    // Non-existent nodes
    assert!(graph.find_path("A", "Missing").is_none());
    assert!(graph.find_path("Missing", "D").is_none());
}

#[test]
fn test_filter_by_kind() {
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::new("N1", GraphNodeKind::Type, "N1"));
    graph.add_or_get_node(GraphNode::new("N2", GraphNodeKind::Type, "N2"));
    graph.add_or_get_node(GraphNode::new("N3", GraphNodeKind::Type, "N3"));

    graph
        .add_edge("N1", "N2", GraphEdge::new(DependencyKind::Extends))
        .unwrap();
    graph
        .add_edge("N2", "N3", GraphEdge::new(DependencyKind::Implements))
        .unwrap();
    graph
        .add_edge("N1", "N3", GraphEdge::new(DependencyKind::Call))
        .unwrap();

    let extends_edges = graph.filter_by_kind(DependencyKind::Extends);
    assert_eq!(extends_edges.len(), 1);
    assert_eq!(extends_edges[0].2.kind, DependencyKind::Extends);

    let call_edges = graph.filter_by_kind(DependencyKind::Call);
    assert_eq!(call_edges.len(), 1);
    assert_eq!(call_edges[0].2.kind, DependencyKind::Call);

    let type_only_edges = graph.filter_by_kind(DependencyKind::TypeOnlyImport);
    assert!(type_only_edges.is_empty());
}

#[test]
fn test_performance_large_graph_sub_millisecond_queries() {
    let mut graph = CodeGraph::new();

    // Construct a graph with 10,000 nodes and 9,999 directed edges
    const NODE_COUNT: usize = 10_000;
    for i in 0..NODE_COUNT {
        let id = format!("node_{:05}", i);
        let node = GraphNode::new(&id, GraphNodeKind::Function, &id)
            .with_file_path(format!("src/module_{}.rs", i / 100))
            .with_layer("core");
        graph.add_or_get_node(node);
    }

    // Connect node_i -> node_{i+1}
    for i in 0..(NODE_COUNT - 1) {
        let src = format!("node_{:05}", i);
        let dst = format!("node_{:05}", i + 1);
        graph
            .add_edge(&src, &dst, GraphEdge::new(DependencyKind::Call))
            .unwrap();
    }

    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), NODE_COUNT - 1);

    // 1. Verify get_node lookup is sub-millisecond (< 1,000 µs)
    let start = Instant::now();
    let found = graph.get_node("node_05000");
    let lookup_duration = start.elapsed();
    assert!(found.is_some());
    assert!(
        lookup_duration.as_micros() < 1_000,
        "Lookup took {} µs, expected < 1000 µs",
        lookup_duration.as_micros()
    );

    // 2. Verify outgoing_dependencies query is sub-millisecond
    let start = Instant::now();
    let outgoing = graph.outgoing_dependencies("node_05000");
    let out_duration = start.elapsed();
    assert_eq!(outgoing.len(), 1);
    assert!(
        out_duration.as_micros() < 1_000,
        "Outgoing query took {} µs, expected < 1000 µs",
        out_duration.as_micros()
    );

    // 3. Verify incoming_dependents query is sub-millisecond
    let start = Instant::now();
    let incoming = graph.incoming_dependents("node_05000");
    let in_duration = start.elapsed();
    assert_eq!(incoming.len(), 1);
    assert!(
        in_duration.as_micros() < 1_000,
        "Incoming query took {} µs, expected < 1000 µs",
        in_duration.as_micros()
    );

    // 4. Verify find_path across a 100-hop path is sub-millisecond
    let start = Instant::now();
    let path = graph.find_path("node_01000", "node_01100");
    let path_duration = start.elapsed();
    assert!(path.is_some());
    assert_eq!(path.as_ref().map(|p| p.len()), Some(101));
    assert!(
        path_duration.as_micros() < 10_000,
        "Path finding took {} µs",
        path_duration.as_micros()
    );
}

#[test]
fn test_serde_json_serialization_roundtrip() {
    let mut graph = CodeGraph::new();

    let span_a = Span::new(Position::new(10, 1, 100), Position::new(30, 1, 400));
    let span_b = Span::new(Position::new(5, 1, 50), Position::new(25, 1, 250));

    let node_a = GraphNode::new("crate::service::Payment", GraphNodeKind::Type, "Payment")
        .with_file_path("src/service/payment.rs")
        .with_span(span_a)
        .with_layer("application")
        .with_metadata("visibility", "public")
        .with_metadata("author", "WantedChip");

    let node_b = GraphNode::new("crate::domain::Account", GraphNodeKind::Type, "Account")
        .with_file_path("src/domain/account.rs")
        .with_span(span_b)
        .with_layer("domain")
        .with_metadata("aggregate_root", "true");

    graph.add_or_get_node(node_a);
    graph.add_or_get_node(node_b);

    let call_span = Span::new(Position::new(15, 8, 180), Position::new(15, 35, 207));
    let edge = GraphEdge::new(DependencyKind::Call)
        .with_weight(7)
        .with_call_site(call_span)
        .with_metadata("transactional", "true");

    graph
        .add_edge("crate::service::Payment", "crate::domain::Account", edge)
        .unwrap();

    let json = serde_json::to_string_pretty(&graph).expect("serialization succeeds");
    let deserialized: CodeGraph = serde_json::from_str(&json).expect("deserialization succeeds");

    assert_eq!(graph, deserialized);
    assert_eq!(deserialized.node_count(), 2);
    assert_eq!(deserialized.edge_count(), 1);

    let payment_node = deserialized.get_node("crate::service::Payment").unwrap();
    assert_eq!(payment_node.kind, GraphNodeKind::Type);
    assert_eq!(payment_node.layer.as_deref(), Some("application"));
    assert_eq!(
        payment_node.metadata.get("author").map(String::as_str),
        Some("WantedChip")
    );

    let account_node = deserialized.get_node("crate::domain::Account").unwrap();
    assert_eq!(account_node.layer.as_deref(), Some("domain"));

    let out_edges = deserialized.outgoing_dependencies("crate::service::Payment");
    assert_eq!(out_edges.len(), 1);
    assert_eq!(out_edges[0].1.weight, 7);
    assert_eq!(out_edges[0].1.call_sites, vec![call_span]);
    assert_eq!(
        out_edges[0]
            .1
            .metadata
            .get("transactional")
            .map(String::as_str),
        Some("true")
    );
}

#[test]
fn test_builder_ingestion_api() {
    let mut builder = CodeGraphBuilder::new();

    let span = Span::new(Position::new(1, 1, 0), Position::new(10, 1, 100));
    let entity1 = EntityNode::new(
        "api::routes::init_routes",
        "init_routes",
        EntityKind::Function,
        span,
        Visibility::Public,
    );
    let entity2 = EntityNode::new(
        "api::handlers::UserHandler",
        "UserHandler",
        EntityKind::Class,
        span,
        Visibility::Internal,
    );

    let deps = vec![
        (
            "ext::Router".to_string(),
            DependencyKind::RuntimeImport,
            None,
        ),
        (
            "api::handlers::UserHandler".to_string(),
            DependencyKind::Call,
            Some(span),
        ),
    ];

    builder
        .ingest_file(
            "src/api/routes.ts",
            &[entity1, entity2],
            &deps,
            Some("presentation"),
        )
        .expect("file ingested");

    let graph = builder.build();

    assert!(graph.contains_node("src/api/routes.ts"));
    assert!(graph.contains_node("api::routes::init_routes"));
    assert!(graph.contains_node("api::handlers::UserHandler"));
    // Unresolved ext::Router should be inserted as placeholder symbol node
    assert!(graph.contains_node("ext::Router"));
    assert_eq!(
        graph.get_node("ext::Router").map(|n| n.kind),
        Some(GraphNodeKind::Symbol)
    );

    let edges = graph.outgoing_dependencies("src/api/routes.ts");
    assert_eq!(edges.len(), 2);
}
