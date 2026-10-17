//! Unit and integration test suite for downstream reachability and blast-radius impact analysis.

use archon_core::graph::edge::{DependencyKind, GraphEdge};
use archon_core::graph::node::{GraphNode, GraphNodeKind};
use archon_core::graph::{CodeGraph, ImpactAnalyzer, ImpactConfig};
use archon_core::types::ImpactReport;

/// Helper to build a clean 3-tier architectural graph:
/// Domain -> Repository -> Service -> Controller (Endpoint)
///                                 -> ServiceTest (Test)
fn build_sample_architecture_graph() -> CodeGraph {
    let mut graph = CodeGraph::new();

    // Domain models
    graph.add_or_get_node(
        GraphNode::new(
            "src/domain/user.ts::UserDTO",
            GraphNodeKind::Type,
            "UserDTO",
        )
        .with_file_path("src/domain/user.ts")
        .with_layer("domain"),
    );
    graph.add_or_get_node(
        GraphNode::new(
            "src/domain/user.ts",
            GraphNodeKind::File,
            "src/domain/user.ts",
        )
        .with_file_path("src/domain/user.ts")
        .with_layer("domain"),
    );

    // Repository layer
    graph.add_or_get_node(
        GraphNode::new(
            "src/repositories/user_repo.ts::UserRepository",
            GraphNodeKind::Type,
            "UserRepository",
        )
        .with_file_path("src/repositories/user_repo.ts")
        .with_layer("infrastructure"),
    );

    // Service layer
    graph.add_or_get_node(
        GraphNode::new(
            "src/services/user_service.ts::UserService",
            GraphNodeKind::Type,
            "UserService",
        )
        .with_file_path("src/services/user_service.ts")
        .with_layer("application"),
    );

    // Presentation / API Endpoint layer
    graph.add_or_get_node(
        GraphNode::new(
            "src/controllers/user_controller.ts::UserController",
            GraphNodeKind::Type,
            "UserController",
        )
        .with_file_path("src/controllers/user_controller.ts")
        .with_layer("api"),
    );

    // Routes
    graph.add_or_get_node(
        GraphNode::new(
            "src/routes/user_routes.ts::UserRoutes",
            GraphNodeKind::Function,
            "UserRoutes",
        )
        .with_file_path("src/routes/user_routes.ts")
        .with_layer("api"),
    );

    // Test suites
    graph.add_or_get_node(
        GraphNode::new(
            "tests/user_service.test.ts::UserServiceTest",
            GraphNodeKind::Function,
            "UserServiceTest",
        )
        .with_file_path("tests/user_service.test.ts")
        .with_layer("test"),
    );
    graph.add_or_get_node(
        GraphNode::new(
            "src/controllers/user_controller.spec.ts::UserControllerSpec",
            GraphNodeKind::Function,
            "UserControllerSpec",
        )
        .with_file_path("src/controllers/user_controller.spec.ts")
        .with_layer("test"),
    );

    // Dependencies (Caller -> Callee)
    // UserRepository imports UserDTO
    graph
        .add_edge(
            "src/repositories/user_repo.ts::UserRepository",
            "src/domain/user.ts::UserDTO",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // UserService imports UserRepository and UserDTO
    graph
        .add_edge(
            "src/services/user_service.ts::UserService",
            "src/repositories/user_repo.ts::UserRepository",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "src/services/user_service.ts::UserService",
            "src/domain/user.ts::UserDTO",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // UserController imports UserService
    graph
        .add_edge(
            "src/controllers/user_controller.ts::UserController",
            "src/services/user_service.ts::UserService",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // UserRoutes imports UserController
    graph
        .add_edge(
            "src/routes/user_routes.ts::UserRoutes",
            "src/controllers/user_controller.ts::UserController",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // UserServiceTest imports UserService
    graph
        .add_edge(
            "tests/user_service.test.ts::UserServiceTest",
            "src/services/user_service.ts::UserService",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // UserControllerSpec imports UserController
    graph
        .add_edge(
            "src/controllers/user_controller.spec.ts::UserControllerSpec",
            "src/controllers/user_controller.ts::UserController",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    graph
}

#[test]
fn test_leaf_node_reachability() {
    let graph = build_sample_architecture_graph();
    let analyzer = ImpactAnalyzer::new();

    // Analyze impact of mutating UserRepository
    let report = analyzer
        .analyze(&graph, "src/repositories/user_repo.ts::UserRepository")
        .expect("analysis succeeds");

    // Immediate callers (depth == 1): UserService
    assert_eq!(report.direct_consumers.len(), 1);
    assert_eq!(
        report.direct_consumers[0].id,
        "src/services/user_service.ts::UserService"
    );
    assert_eq!(report.direct_consumers[0].depth, 1);
    assert!(report.direct_consumers[0].is_direct);

    // Transitive callers (depth > 1): UserController, UserRoutes, UserServiceTest, UserControllerSpec
    assert_eq!(report.transitive_consumers.len(), 4);

    let transitive_ids: Vec<&str> = report
        .transitive_consumers
        .iter()
        .map(|n| n.id.as_str())
        .collect();

    assert!(transitive_ids.contains(&"src/controllers/user_controller.ts::UserController"));
    assert!(transitive_ids.contains(&"src/routes/user_routes.ts::UserRoutes"));
    assert!(transitive_ids.contains(&"tests/user_service.test.ts::UserServiceTest"));
    assert!(transitive_ids.contains(&"src/controllers/user_controller.spec.ts::UserControllerSpec"));

    // Verify propagation depths
    let user_controller = report
        .transitive_consumers
        .iter()
        .find(|n| n.id == "src/controllers/user_controller.ts::UserController")
        .unwrap();
    assert_eq!(user_controller.depth, 2);

    let user_routes = report
        .transitive_consumers
        .iter()
        .find(|n| n.id == "src/routes/user_routes.ts::UserRoutes")
        .unwrap();
    assert_eq!(user_routes.depth, 3);
}

#[test]
fn test_core_domain_model_traces_to_endpoints_and_tests() {
    let graph = build_sample_architecture_graph();
    let analyzer = ImpactAnalyzer::new();

    // Query impact for domain UserDTO
    let report = analyzer
        .analyze(&graph, "src/domain/user.ts::UserDTO")
        .expect("analysis succeeds");

    // Direct consumers: UserRepository and UserService (both directly import UserDTO)
    let direct_ids: Vec<&str> = report
        .direct_consumers
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(direct_ids.len(), 2);
    assert!(direct_ids.contains(&"src/repositories/user_repo.ts::UserRepository"));
    assert!(direct_ids.contains(&"src/services/user_service.ts::UserService"));

    // Categorization into endpoints
    let endpoint_ids: Vec<&str> = report
        .affected_endpoints
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert!(endpoint_ids.contains(&"src/controllers/user_controller.ts::UserController"));
    assert!(endpoint_ids.contains(&"src/routes/user_routes.ts::UserRoutes"));
    assert_eq!(report.statistics.affected_endpoints_count, 2);

    // Categorization into tests
    let test_ids: Vec<&str> = report
        .affected_tests
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert!(test_ids.contains(&"tests/user_service.test.ts::UserServiceTest"));
    assert!(test_ids.contains(&"src/controllers/user_controller.spec.ts::UserControllerSpec"));
    assert_eq!(report.statistics.affected_tests_count, 2);

    // Breadcrumb / Call path verification for UserRoutes
    let routes_path = report.call_path_for("src/routes/user_routes.ts::UserRoutes");
    assert!(routes_path.is_some());
    let path = routes_path.unwrap();
    // Path should start at UserDTO and trace to UserRoutes
    assert_eq!(path.first().unwrap(), "src/domain/user.ts::UserDTO");
    assert_eq!(
        path.last().unwrap(),
        "src/routes/user_routes.ts::UserRoutes"
    );

    // Total affected count
    assert_eq!(report.statistics.total_affected_nodes, 6);
    assert_eq!(report.statistics.max_depth_of_propagation, 3);
}

#[test]
fn test_circular_references_handled_gracefully() {
    let mut graph = CodeGraph::new();

    // Construct a cycle: A -> B -> C -> A
    // Plus external consumers: D -> A, E -> C
    graph.add_or_get_node(GraphNode::new("A", GraphNodeKind::Module, "A"));
    graph.add_or_get_node(GraphNode::new("B", GraphNodeKind::Module, "B"));
    graph.add_or_get_node(GraphNode::new("C", GraphNodeKind::Module, "C"));
    graph.add_or_get_node(GraphNode::new("D", GraphNodeKind::Module, "D"));
    graph.add_or_get_node(GraphNode::new("E", GraphNodeKind::Module, "E"));

    graph
        .add_edge("A", "B", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();
    graph
        .add_edge("B", "C", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();
    graph
        .add_edge("C", "A", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();
    graph
        .add_edge("D", "A", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();
    graph
        .add_edge("E", "C", GraphEdge::new(DependencyKind::RuntimeImport))
        .unwrap();

    let analyzer = ImpactAnalyzer::new();

    // Querying impact of A (mutating A)
    // Who depends on A?
    // C depends on A (C -> A). So C is depth 1.
    // D depends on A (D -> A). So D is depth 1.
    // From C: B depends on C (B -> C). So B is depth 2.
    // E depends on C (E -> C). So E is depth 2.
    // From B: A depends on B (A -> B). But A is target (already visited).
    // Traversal terminates cleanly!
    let report = analyzer.analyze(&graph, "A").expect("handles cycle safely");

    assert_eq!(report.direct_consumers.len(), 2);
    let direct_ids: Vec<&str> = report
        .direct_consumers
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert!(direct_ids.contains(&"C"));
    assert!(direct_ids.contains(&"D"));

    assert_eq!(report.transitive_consumers.len(), 2);
    let transitive_ids: Vec<&str> = report
        .transitive_consumers
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert!(transitive_ids.contains(&"B"));
    assert!(transitive_ids.contains(&"E"));

    assert_eq!(report.statistics.total_affected_nodes, 4);
}

#[test]
fn test_depth_limit_cutoff() {
    let mut graph = CodeGraph::new();

    // Linear chain: E -> D -> C -> B -> A
    // (E calls D, D calls C, C calls B, B calls A)
    graph.add_or_get_node(GraphNode::new("A", GraphNodeKind::Type, "A"));
    graph.add_or_get_node(GraphNode::new("B", GraphNodeKind::Type, "B"));
    graph.add_or_get_node(GraphNode::new("C", GraphNodeKind::Type, "C"));
    graph.add_or_get_node(GraphNode::new("D", GraphNodeKind::Type, "D"));
    graph.add_or_get_node(GraphNode::new("E", GraphNodeKind::Type, "E"));

    graph
        .add_edge("B", "A", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("C", "B", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("D", "C", GraphEdge::new(DependencyKind::Call))
        .unwrap();
    graph
        .add_edge("E", "D", GraphEdge::new(DependencyKind::Call))
        .unwrap();

    // Analyze with max_depth = 2
    let analyzer = ImpactAnalyzer::new().with_max_depth(2);
    let report = analyzer.analyze(&graph, "A").expect("analysis succeeds");

    // B is depth 1 (direct)
    assert_eq!(report.direct_consumers.len(), 1);
    assert_eq!(report.direct_consumers[0].id, "B");

    // C is depth 2 (transitive)
    assert_eq!(report.transitive_consumers.len(), 1);
    assert_eq!(report.transitive_consumers[0].id, "C");

    // D (depth 3) and E (depth 4) must NOT be included
    assert!(!report.contains_node("D"));
    assert!(!report.contains_node("E"));

    assert_eq!(report.statistics.total_affected_nodes, 2);
    assert_eq!(report.statistics.max_depth_of_propagation, 2);
}

#[test]
fn test_type_only_filtering() {
    let mut graph = CodeGraph::new();

    graph.add_or_get_node(GraphNode::new("TypeA", GraphNodeKind::Type, "TypeA"));
    graph.add_or_get_node(GraphNode::new(
        "ConsumerTypeOnly",
        GraphNodeKind::Module,
        "ConsumerTypeOnly",
    ));
    graph.add_or_get_node(GraphNode::new(
        "ConsumerRuntime",
        GraphNodeKind::Module,
        "ConsumerRuntime",
    ));

    // ConsumerTypeOnly imports TypeA as type-only
    graph
        .add_edge(
            "ConsumerTypeOnly",
            "TypeA",
            GraphEdge::new(DependencyKind::TypeOnlyImport),
        )
        .unwrap();

    // ConsumerRuntime imports TypeA at runtime
    graph
        .add_edge(
            "ConsumerRuntime",
            "TypeA",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    // 1. Without filtering: both should be included
    let default_analyzer = ImpactAnalyzer::new();
    let default_report = default_analyzer.analyze(&graph, "TypeA").unwrap();
    assert_eq!(default_report.direct_consumers.len(), 2);
    assert!(default_report.contains_node("ConsumerTypeOnly"));
    assert!(default_report.contains_node("ConsumerRuntime"));

    // 2. With ignore_type_only: only ConsumerRuntime should be included
    let filtered_analyzer = ImpactAnalyzer::new().with_ignore_type_only(true);
    let filtered_report = filtered_analyzer.analyze(&graph, "TypeA").unwrap();
    assert_eq!(filtered_report.direct_consumers.len(), 1);
    assert!(!filtered_report.contains_node("ConsumerTypeOnly"));
    assert!(filtered_report.contains_node("ConsumerRuntime"));
}

#[test]
fn test_percentage_and_summary_metrics() {
    let graph = build_sample_architecture_graph();
    let analyzer = ImpactAnalyzer::new();

    let report = analyzer
        .analyze(&graph, "src/domain/user.ts::UserDTO")
        .unwrap();

    // Total nodes in graph: 8
    // Affected nodes: 6 (UserRepository, UserService, UserController, UserRoutes, UserServiceTest, UserControllerSpec)
    assert_eq!(report.statistics.total_repo_nodes, 8);
    assert_eq!(report.statistics.total_affected_nodes, 6);

    let expected_pct = (6.0 / 8.0) * 100.0; // 75.0%
    assert!((report.statistics.percentage_of_repo_impacted - expected_pct).abs() < 1e-6);

    // Verify affected files count
    // Affected files:
    // 1. src/repositories/user_repo.ts
    // 2. src/services/user_service.ts
    // 3. src/controllers/user_controller.ts
    // 4. src/routes/user_routes.ts
    // 5. tests/user_service.test.ts
    // 6. src/controllers/user_controller.spec.ts
    assert_eq!(report.statistics.total_affected_files, 6);
    assert_eq!(report.affected_files.len(), 6);
    assert!(report.contains_file("src/controllers/user_controller.ts"));
    assert!(report.contains_file("tests/user_service.test.ts"));

    // Summary formatting test
    let summary = report.summary();
    assert!(summary.contains("Blast Radius: 75.0%"));
    assert!(summary.contains("Direct Consumers: 2"));
    assert!(summary.contains("Transitive Consumers: 4"));
}

#[test]
fn test_target_resolution_varieties() {
    let graph = build_sample_architecture_graph();
    let analyzer = ImpactAnalyzer::new();

    // 1. Exact node ID
    let r1 = analyzer.analyze(&graph, "src/domain/user.ts::UserDTO");
    assert!(r1.is_ok());

    // 2. Normalization with Windows backslashes
    let r2 = analyzer.analyze(&graph, "src\\domain\\user.ts::UserDTO");
    assert!(r2.is_ok());

    // 3. Whole file path
    let r3 = analyzer.analyze(&graph, "src/domain/user.ts");
    assert!(r3.is_ok());

    // 4. File path with leading ./
    let r4 = analyzer.analyze(&graph, "./src/domain/user.ts");
    assert!(r4.is_ok());

    // 5. Unqualified symbol name
    let r5 = analyzer.analyze(&graph, "UserDTO");
    assert!(r5.is_ok());

    // 6. Non-existent target returns GraphError
    let r6 = analyzer.analyze(&graph, "NonExistentEntity");
    assert!(r6.is_err());
    let err_msg = r6.unwrap_err().to_string();
    assert!(err_msg.contains("Target entity 'NonExistentEntity' not found"));
}

#[test]
fn test_codegraph_direct_analyze_impact() {
    let graph = build_sample_architecture_graph();

    // Call analyze_impact directly on CodeGraph
    let report = graph
        .analyze_impact("src/domain/user.ts::UserDTO")
        .expect("CodeGraph::analyze_impact succeeds");

    assert_eq!(report.statistics.total_affected_nodes, 6);

    // Call analyze_impact_with_config
    let config = ImpactConfig::new().with_max_depth(1);
    let shallow_report = graph
        .analyze_impact_with_config("src/domain/user.ts::UserDTO", config)
        .expect("CodeGraph::analyze_impact_with_config succeeds");

    assert_eq!(shallow_report.statistics.total_affected_nodes, 2);
}

#[test]
fn test_multi_branch_propagation() {
    let mut graph = CodeGraph::new();

    // Target BaseComponent is used by BranchA and BranchB
    // BranchA is used by EndpointA and TestA
    // BranchB is used by EndpointB and TestB
    graph.add_or_get_node(GraphNode::new(
        "BaseComponent",
        GraphNodeKind::Type,
        "BaseComponent",
    ));
    graph.add_or_get_node(GraphNode::new("BranchA", GraphNodeKind::Type, "BranchA"));
    graph.add_or_get_node(GraphNode::new("BranchB", GraphNodeKind::Type, "BranchB"));
    graph.add_or_get_node(
        GraphNode::new("EndpointA", GraphNodeKind::Function, "EndpointA").with_layer("api"),
    );
    graph.add_or_get_node(
        GraphNode::new("EndpointB", GraphNodeKind::Function, "EndpointB").with_layer("api"),
    );
    graph.add_or_get_node(
        GraphNode::new("TestA", GraphNodeKind::Function, "TestA")
            .with_file_path("tests/branch_a.test.ts"),
    );
    graph.add_or_get_node(
        GraphNode::new("TestB", GraphNodeKind::Function, "TestB")
            .with_file_path("tests/branch_b.test.ts"),
    );

    graph
        .add_edge(
            "BranchA",
            "BaseComponent",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "BranchB",
            "BaseComponent",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "EndpointA",
            "BranchA",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "TestA",
            "BranchA",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "EndpointB",
            "BranchB",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();
    graph
        .add_edge(
            "TestB",
            "BranchB",
            GraphEdge::new(DependencyKind::RuntimeImport),
        )
        .unwrap();

    let report = graph.analyze_impact("BaseComponent").unwrap();

    assert_eq!(report.direct_consumers.len(), 2);
    assert_eq!(report.transitive_consumers.len(), 4);
    assert_eq!(report.affected_endpoints.len(), 2);
    assert_eq!(report.affected_tests.len(), 2);
    assert_eq!(report.statistics.total_affected_nodes, 6);
}

#[test]
fn test_isolated_leaf_with_no_callers() {
    let mut graph = CodeGraph::new();
    graph.add_or_get_node(GraphNode::new("Root", GraphNodeKind::Module, "Root"));
    graph.add_or_get_node(GraphNode::new("Leaf", GraphNodeKind::Module, "Leaf"));

    // Root calls Leaf. Nobody calls Root!
    graph
        .add_edge("Root", "Leaf", GraphEdge::new(DependencyKind::Call))
        .unwrap();

    // Query impact for Root
    let report = graph.analyze_impact("Root").unwrap();
    assert!(report.is_empty());
    assert_eq!(report.statistics.total_affected_nodes, 0);
    assert_eq!(report.statistics.percentage_of_repo_impacted, 0.0);
    assert_eq!(report.statistics.max_depth_of_propagation, 0);
}

#[test]
fn test_serde_roundtrip_impact_report() {
    let graph = build_sample_architecture_graph();
    let report = graph.analyze_impact("src/domain/user.ts::UserDTO").unwrap();

    let json = serde_json::to_string_pretty(&report).expect("serialization succeeds");
    let deserialized: ImpactReport = serde_json::from_str(&json).expect("deserialization succeeds");

    assert_eq!(report, deserialized);
}

#[test]
fn test_impact_performance_large_graph() {
    let mut graph = CodeGraph::new();

    // Construct a large graph with 1,000 nodes and 3,000 directed edges
    // Layer 0 (target): Node_0
    // Each node i has edges to i-1, i-2, etc. (so callers point to lower index)
    for i in 0..1000 {
        let name = format!("Node_{}", i);
        let file = format!("src/module_{}.ts", i / 10);
        let layer = if i > 900 {
            "api"
        } else if i > 800 {
            "test"
        } else {
            "domain"
        };
        graph.add_or_get_node(
            GraphNode::new(name.clone(), GraphNodeKind::Type, name)
                .with_file_path(file)
                .with_layer(layer),
        );
    }

    // Add callers: higher index calls lower index
    for i in 1..1000 {
        let caller = format!("Node_{}", i);
        let callee1 = format!("Node_{}", i / 2);
        let callee2 = format!("Node_{}", (i - 1) / 3);
        let _ = graph.add_edge(
            &caller,
            &callee1,
            GraphEdge::new(DependencyKind::RuntimeImport),
        );
        let _ = graph.add_edge(
            &caller,
            &callee2,
            GraphEdge::new(DependencyKind::RuntimeImport),
        );
    }

    let start = std::time::Instant::now();
    let report = graph.analyze_impact("Node_0").expect("analysis succeeds");
    let duration = start.elapsed();

    // Traversal over large graph must finish sub-50ms (allow 150ms in unoptimized debug build under concurrent test runner)
    let threshold_ms = if cfg!(debug_assertions) { 150 } else { 50 };
    assert!(
        duration.as_millis() < threshold_ms,
        "Traversal took too long: {:?}",
        duration
    );

    assert!(report.statistics.total_affected_nodes > 100);
}
