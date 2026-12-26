//! WebAssembly bridge for in-browser Archon architectural linting and playground execution.
//!
//! Exposes `WasmArchon`, an in-memory virtual workspace capable of polyglot AST parsing,
//! graph construction, architectural rule evaluation, circular dependency detection,
//! downstream blast-radius reachability analysis, and multi-format diagram export.

pub mod bridge;

use std::collections::HashMap;

use archon_core::config::{from_str_auto, ArchonConfig};
use archon_core::graph::{
    CodeGraph, CodeGraphBuilder, CycleDetector, ExportOptions, GraphExporter, ImpactAnalyzer,
};
use archon_core::rules::{normalize_path, RuleEngine};
use archon_core::{DetectedCycle, Violation};
use wasm_bindgen::prelude::*;

use crate::bridge::{
    cycles_to_js, impact_to_js, parse_file_content, to_js_error, violations_to_js, ParsedFile,
};

/// Returns the Archon core version.
#[wasm_bindgen]
pub fn archon_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// In-memory Archon workspace holding a virtual file system, rule engine, and code graph.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct WasmArchon {
    /// In-memory virtual file system storing canonical relative paths and file contents.
    virtual_files: HashMap<String, String>,
    /// Cached per-file parsed entities and resolved dependencies to avoid re-parsing unchanged files.
    parsed_cache: HashMap<String, ParsedFile>,
    /// Active declarative Archon configuration.
    config: Option<ArchonConfig>,
    /// Precomputed architectural rule engine.
    engine: Option<RuleEngine>,
    /// Directed architectural dependency graph.
    graph: CodeGraph,
}

#[wasm_bindgen]
impl WasmArchon {
    /// Creates a new in-memory `WasmArchon` instance with default configuration.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        let default_config = ArchonConfig::default();
        let engine = RuleEngine::new(default_config.clone()).ok();
        Self {
            virtual_files: HashMap::new(),
            parsed_cache: HashMap::new(),
            config: Some(default_config),
            engine,
            graph: CodeGraph::new(),
        }
    }

    /// Loads and validates an `archon.config.json` or `archon.config.yaml` configuration string.
    ///
    /// Initializes the `RuleEngine`, precomputes boundary constraint matrices,
    /// and refreshes layer classifications across all files in the virtual workspace.
    #[wasm_bindgen]
    pub fn load_config(&mut self, config_str: &str) -> Result<(), JsValue> {
        let config = from_str_auto(config_str).map_err(to_js_error)?;
        let engine = RuleEngine::new(config.clone()).map_err(to_js_error)?;
        self.config = Some(config);
        self.engine = Some(engine);
        self.rebuild_workspace()?;
        Ok(())
    }

    /// Adds or updates a file in the virtual workspace.
    ///
    /// Extracts AST declarations and module import dependencies in-memory (for TypeScript,
    /// JavaScript, Python, Go, and Rust), registers inline suppression comments,
    /// updates the `CodeGraph`, and refreshes architectural layer assignments.
    #[wasm_bindgen]
    pub fn add_file(&mut self, path: &str, content: &str) -> Result<(), JsValue> {
        let norm_path = normalize_path(path);
        let is_new_path = !self.virtual_files.contains_key(&norm_path);
        self.virtual_files
            .insert(norm_path.clone(), content.to_string());
        if let Some(engine) = self.engine.as_mut() {
            engine.replace_file_suppressions(&norm_path, content);
        }
        if is_new_path {
            // A newly added file can change import resolution for previously unresolved imports
            self.parsed_cache.clear();
        } else {
            let parsed = parse_file_content(&norm_path, content, &self.virtual_files);
            self.parsed_cache.insert(norm_path, parsed);
        }
        self.rebuild_workspace()?;
        Ok(())
    }

    /// Removes a file and its associated subgraph from the virtual workspace.
    #[wasm_bindgen]
    pub fn remove_file(&mut self, path: &str) -> Result<(), JsValue> {
        let norm_path = normalize_path(path);
        let removed = self.virtual_files.remove(&norm_path).is_some();
        if let Some(engine) = self.engine.as_mut() {
            engine.remove_file_suppressions(&norm_path);
        }
        if removed {
            self.parsed_cache.remove(&norm_path);
        }
        self.rebuild_workspace()?;
        Ok(())
    }

    /// Evaluates architectural layer boundary rules and public API facade visibility constraints.
    ///
    /// Returns an array of diagnostic violation objects via `serde-wasm-bindgen`.
    #[wasm_bindgen]
    pub fn evaluate_rules(&self) -> Result<JsValue, JsValue> {
        let violations = self.evaluate_violations();
        violations_to_js(&violations)
    }

    /// Detects circular dependency loops using Tarjan's Strongly Connected Components algorithm.
    ///
    /// Returns an array of detected cycle objects with elementary cycle paths, steps,
    /// participating files, and suggested cycle break points.
    #[wasm_bindgen]
    pub fn detect_cycles(&self) -> Result<JsValue, JsValue> {
        let cycles = self.detect_cycle_loops();
        cycles_to_js(&cycles)
    }

    /// Computes downstream blast-radius reachability for a target symbol, file, or component.
    ///
    /// Returns an impact report object detailing direct callers, transitive consumers,
    /// affected endpoints, affected test suites, and quantitative codebase metrics.
    #[wasm_bindgen]
    pub fn compute_impact(&self, symbol: &str) -> Result<JsValue, JsValue> {
        let report = self.analyze_impact(symbol).map_err(to_js_error)?;
        impact_to_js(&report)
    }

    /// Exports the directed dependency graph as a node-link JSON dataset.
    #[wasm_bindgen]
    pub fn export_graph_json(&self) -> Result<String, JsValue> {
        let options = ExportOptions::json();
        let exporter = GraphExporter::new(options);
        exporter.export_json(&self.graph).map_err(to_js_error)
    }

    /// Exports the directed dependency graph as a Mermaid.js flowchart markdown diagram.
    #[wasm_bindgen]
    pub fn export_mermaid(&self, direction: Option<String>) -> Result<String, JsValue> {
        let mut options = ExportOptions::mermaid();
        if let Some(dir) = direction {
            options.direction = dir;
        }
        let exporter = GraphExporter::new(options);
        exporter.export_mermaid(&self.graph).map_err(to_js_error)
    }

    /// Returns the number of files currently loaded in the virtual workspace.
    #[wasm_bindgen]
    pub fn file_count(&self) -> usize {
        self.virtual_files.len()
    }

    /// Returns the total number of vertices (files, symbols, entities) in the code graph.
    #[wasm_bindgen]
    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Returns the total number of dependency edges in the code graph.
    #[wasm_bindgen]
    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Returns an array of normalized file paths currently stored in the virtual workspace.
    #[wasm_bindgen]
    pub fn get_files(&self) -> Result<JsValue, JsValue> {
        let mut files: Vec<String> = self.virtual_files.keys().cloned().collect();
        files.sort();
        crate::bridge::to_js_value(&files)
    }
}

impl Default for WasmArchon {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmArchon {
    /// Internal routine rebuilding the code graph and refreshing suppressions from cached parsed files.
    fn rebuild_workspace(&mut self) -> Result<(), JsValue> {
        let file_count = self.virtual_files.len();
        let mut builder = CodeGraphBuilder::with_capacity(file_count * 4, file_count * 4);

        // Deterministic iteration order by sorting paths
        let mut paths: Vec<String> = self.virtual_files.keys().cloned().collect();
        paths.sort();

        for path in &paths {
            let content = &self.virtual_files[path];

            // Ensure suppression directives exist (e.g. after load_config recreated RuleEngine)
            if let Some(engine) = self.engine.as_mut() {
                engine.replace_file_suppressions(path, content);
            }

            // Reuse cached parse result when unchanged
            let parsed = self
                .parsed_cache
                .entry(path.clone())
                .or_insert_with(|| parse_file_content(path, content, &self.virtual_files));

            builder
                .ingest_file(path, &parsed.entities, &parsed.dependencies, None)
                .map_err(to_js_error)?;
        }

        let mut graph = builder.build();

        // Assign architectural layers based on active configuration
        if let Some(engine) = self.engine.as_ref() {
            engine.assign_layers(&mut graph);
        }

        self.graph = graph;
        Ok(())
    }

    /// Pure-Rust evaluation routine returning native `Violation` items.
    pub fn evaluate_violations(&self) -> Vec<Violation> {
        match &self.engine {
            Some(engine) => engine.evaluate(&self.graph),
            None => Vec::new(),
        }
    }

    /// Pure-Rust cycle detection routine returning native `DetectedCycle` items.
    pub fn detect_cycle_loops(&self) -> Vec<DetectedCycle> {
        let detector = match &self.config {
            Some(cfg) => CycleDetector::with_config(cfg.cycles.clone()),
            None => CycleDetector::new(),
        };
        detector.detect_cycles(&self.graph)
    }

    /// Pure-Rust downstream blast-radius analysis returning a native `ImpactReport`.
    pub fn analyze_impact(
        &self,
        symbol: &str,
    ) -> archon_core::Result<archon_core::types::ImpactReport> {
        let analyzer = ImpactAnalyzer::new();
        analyzer.analyze(&self.graph, symbol)
    }

    /// Returns a shared reference to the underlying `CodeGraph`.
    pub fn graph(&self) -> &CodeGraph {
        &self.graph
    }

    /// Returns a shared reference to the active `ArchonConfig`, if loaded.
    pub fn config(&self) -> Option<&ArchonConfig> {
        self.config.as_ref()
    }

    /// Returns a shared reference to the active `RuleEngine`, if initialized.
    pub fn engine(&self) -> Option<&RuleEngine> {
        self.engine.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use archon_core::Violation;

    const SAMPLE_CONFIG: &str = r#"{
        "version": "1.0",
        "layers": [
            { "name": "domain", "patterns": ["**/domain/**", "src/domain/**"] },
            { "name": "application", "patterns": ["**/app/**", "src/app/**"] },
            { "name": "infrastructure", "patterns": ["**/infra/**", "src/infra/**"] }
        ],
        "rules": [
            {
                "name": "domain-isolation",
                "from": "domain",
                "deny": ["infrastructure"],
                "severity": "error",
                "message": "Domain layer must not depend on infrastructure"
            }
        ],
        "cycles": {
            "enabled": true,
            "severity": "error",
            "max_depth": 10
        }
    }"#;

    #[test]
    fn test_archon_version() {
        assert_eq!(archon_version(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn test_wasm_archon_initialization() {
        let archon = WasmArchon::new();
        assert_eq!(archon.file_count(), 0);
        assert_eq!(archon.node_count(), 0);
        assert_eq!(archon.edge_count(), 0);
        assert!(archon.evaluate_rules().is_ok());
        assert!(archon.detect_cycles().is_ok());
    }

    #[test]
    fn test_wasm_archon_lifecycle_and_boundary_evaluation() {
        let mut archon = WasmArchon::new();
        archon
            .load_config(SAMPLE_CONFIG)
            .expect("load_config failed");

        // Clean domain entity
        archon
            .add_file(
                "src/domain/user.ts",
                "export interface User { id: string; name: string; }\nexport class UserEntity implements User { id = ''; name = ''; }",
            )
            .expect("add_file domain failed");

        // Infrastructure file
        archon
            .add_file(
                "src/infra/db.ts",
                "export class DatabaseConnection { connect() {} }",
            )
            .expect("add_file infra failed");

        // No violations yet
        assert!(archon.evaluate_rules().is_ok());
        let violations = archon.evaluate_violations();
        assert!(violations.is_empty());

        // Now inject an illegal domain -> infra import
        archon
            .add_file(
                "src/domain/service.ts",
                "import { DatabaseConnection } from '../infra/db';\nexport class DomainService {}",
            )
            .expect("add_file with leak failed");

        assert!(archon.evaluate_rules().is_ok());
        let violations = archon.evaluate_violations();
        assert_eq!(violations.len(), 1);

        match &violations[0] {
            Violation::Boundary(b) => {
                assert_eq!(b.from_layer, "domain");
                assert_eq!(b.to_layer, "infrastructure");
                assert_eq!(b.from_file, "src/domain/service.ts");
            }
            _ => panic!("Expected BoundaryViolation"),
        }

        // Test file removal clears the violation
        archon
            .remove_file("src/domain/service.ts")
            .expect("remove_file failed");
        assert!(archon.evaluate_rules().is_ok());
        let violations = archon.evaluate_violations();
        assert!(violations.is_empty());
    }

    #[test]
    fn test_wasm_archon_cycle_detection() {
        let mut archon = WasmArchon::new();
        archon
            .load_config(SAMPLE_CONFIG)
            .expect("load_config failed");

        archon
            .add_file(
                "src/app/a.ts",
                "import { B } from './b';\nexport class A {}",
            )
            .expect("add_file a failed");

        archon
            .add_file(
                "src/app/b.ts",
                "import { A } from './a';\nexport class B {}",
            )
            .expect("add_file b failed");

        assert!(archon.detect_cycles().is_ok());
        let cycles = archon.detect_cycle_loops();

        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].length, 2);
        assert!(cycles[0].nodes.contains(&"src/app/a.ts".to_string()));
        assert!(cycles[0].nodes.contains(&"src/app/b.ts".to_string()));
    }

    #[test]
    fn test_wasm_archon_impact_analysis() {
        let mut archon = WasmArchon::new();
        archon
            .load_config(SAMPLE_CONFIG)
            .expect("load_config failed");

        archon
            .add_file("src/domain/user.ts", "export class User { id = ''; }")
            .expect("add user failed");

        archon
            .add_file(
                "src/app/user_service.ts",
                "import { User } from '../domain/user';\nexport class UserService {}",
            )
            .expect("add user_service failed");

        assert!(archon.compute_impact("src/domain/user.ts").is_ok());
        let report = archon
            .analyze_impact("src/domain/user.ts")
            .expect("analyze_impact failed");

        assert_eq!(report.target, "src/domain/user.ts");
        assert_eq!(report.direct_consumers.len(), 1);
        assert_eq!(report.direct_consumers[0].id, "src/app/user_service.ts");
    }

    #[test]
    fn test_wasm_archon_export_mermaid_and_json() {
        let mut archon = WasmArchon::new();
        archon
            .load_config(SAMPLE_CONFIG)
            .expect("load_config failed");

        archon
            .add_file("src/domain/user.ts", "export class User {}")
            .expect("add user failed");

        let mermaid = archon
            .export_mermaid(Some("LR".to_string()))
            .expect("export_mermaid failed");
        assert!(mermaid.starts_with("flowchart LR"));

        let json = archon
            .export_graph_json()
            .expect("export_graph_json failed");
        assert!(json.contains("\"nodes\":"));
        assert!(json.contains("\"edges\":"));
    }

    #[test]
    fn test_wasm_archon_inline_suppression() {
        let mut archon = WasmArchon::new();
        archon
            .load_config(SAMPLE_CONFIG)
            .expect("load_config failed");

        archon
            .add_file("src/infra/db.ts", "export class Database {}")
            .expect("add db failed");

        // Suppressed leak
        archon
            .add_file(
                "src/domain/suppressed.ts",
                "// archon-ignore-next-line domain-isolation: temporary migration\nimport { Database } from '../infra/db';\nexport class SuppressedService {}",
            )
            .expect("add suppressed failed");

        assert!(archon.evaluate_rules().is_ok());
        let violations = archon.evaluate_violations();
        assert!(violations.is_empty(), "Violation should be suppressed");
    }

    #[test]
    fn test_wasm_archon_load_yaml_config() {
        let yaml_config = r#"
version: "1"
layers:
  - name: domain
    patterns: ["src/domain/**"]
  - name: infra
    patterns: ["src/infra/**"]
rules:
  - name: domain-isolation
    from: domain
    deny: ["infra"]
    severity: error
"#;
        let mut archon = WasmArchon::new();
        archon
            .load_config(yaml_config)
            .expect("YAML load_config failed");
        archon
            .add_file("src/infra/db.ts", "export class Db {}")
            .unwrap();
        archon
            .add_file(
                "src/domain/svc.ts",
                "import { Db } from '../infra/db';\nexport class Svc {}",
            )
            .unwrap();
        assert_eq!(archon.evaluate_violations().len(), 1);
    }
}
