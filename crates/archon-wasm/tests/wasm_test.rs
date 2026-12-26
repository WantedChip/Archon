//! Comprehensive WebAssembly integration tests for `WasmArchon`.
//!
//! Verifies the complete lifecycle of in-memory compilation, polyglot AST parsing,
//! architectural rule evaluation, cycle detection, reachability blast-radius impact analysis,
//! Mermaid/JSON graph exports, and virtual workspace file manipulation.

#[cfg(target_arch = "wasm32")]
use archon_core::types::ImpactReport;
#[cfg(target_arch = "wasm32")]
use archon_core::DetectedCycle;
use archon_core::Violation;
use archon_wasm::{archon_version, WasmArchon};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

const ARCHON_CONFIG: &str = r#"{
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
            "message": "Domain layer must not depend directly on infrastructure"
        },
        {
            "name": "app-cannot-depend-on-infra",
            "from": "application",
            "deny": ["infrastructure"],
            "severity": "warn",
            "message": "Application layer should not directly depend on infrastructure"
        }
    ],
    "cycles": {
        "enabled": true,
        "severity": "error",
        "max_depth": 10
    }
}"#;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_version_and_empty_initialization() {
    assert_eq!(archon_version(), env!("CARGO_PKG_VERSION"));

    let archon = WasmArchon::new();
    assert_eq!(archon.file_count(), 0);
    assert_eq!(archon.node_count(), 0);
    assert_eq!(archon.edge_count(), 0);

    let empty_violations_js = archon.evaluate_rules().expect("empty evaluation failed");
    assert!(archon.evaluate_violations().is_empty());
    #[cfg(target_arch = "wasm32")]
    {
        let violations: Vec<Violation> =
            serde_wasm_bindgen::from_value(empty_violations_js).expect("deserialization failed");
        assert!(violations.is_empty());
    }
    let _ = empty_violations_js;

    let empty_cycles_js = archon.detect_cycles().expect("empty cycle check failed");
    assert!(archon.detect_cycle_loops().is_empty());
    #[cfg(target_arch = "wasm32")]
    {
        let cycles: Vec<DetectedCycle> =
            serde_wasm_bindgen::from_value(empty_cycles_js).expect("deserialization failed");
        assert!(cycles.is_empty());
    }
    let _ = empty_cycles_js;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_invalid_config_returns_error() {
    let mut archon = WasmArchon::new();
    let result = archon.load_config("{ invalid json }");
    assert!(result.is_err(), "Invalid JSON must return an error JsValue");
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_boundary_violation_lifecycle() {
    let mut archon = WasmArchon::new();
    archon
        .load_config(ARCHON_CONFIG)
        .expect("load_config failed");

    // Clean domain entity and repository interface
    archon
        .add_file(
            "src/domain/user.ts",
            r#"
            export interface User {
                id: string;
                name: string;
            }
            export class UserEntity implements User {
                id = '';
                name = '';
            }
            "#,
        )
        .expect("add user.ts failed");

    // Infrastructure database adapter
    archon
        .add_file(
            "src/infra/db.ts",
            r#"
            export class PostgresDatabase {
                connect() {}
            }
            "#,
        )
        .expect("add db.ts failed");

    assert_eq!(archon.file_count(), 2);

    // Initial evaluation has zero violations
    let violations_js = archon.evaluate_rules().expect("evaluate_rules failed");
    assert!(archon.evaluate_violations().is_empty());
    #[cfg(target_arch = "wasm32")]
    {
        let violations: Vec<Violation> =
            serde_wasm_bindgen::from_value(violations_js).expect("deserialization failed");
        assert!(violations.is_empty());
    }
    let _ = violations_js;

    // Inject forbidden domain -> infrastructure import
    archon
        .add_file(
            "src/domain/leaky_service.ts",
            r#"
            import { PostgresDatabase } from '../infra/db';
            export class LeakyDomainService {
                private db = new PostgresDatabase();
            }
            "#,
        )
        .expect("add leaky_service.ts failed");

    assert_eq!(archon.file_count(), 3);

    let violations_js = archon.evaluate_rules().expect("evaluate_rules failed");
    let violations = archon.evaluate_violations();
    assert_eq!(violations.len(), 1);

    #[cfg(target_arch = "wasm32")]
    {
        let violations_from_js: Vec<Violation> =
            serde_wasm_bindgen::from_value(violations_js).expect("deserialization failed");
        assert_eq!(violations_from_js.len(), 1);
    }
    let _ = violations_js;

    match &violations[0] {
        Violation::Boundary(b) => {
            assert_eq!(b.from_layer, "domain");
            assert_eq!(b.to_layer, "infrastructure");
            assert_eq!(b.from_file, "src/domain/leaky_service.ts");
            assert_eq!(b.rule_name.as_deref(), Some("domain-isolation"));
        }
        _ => panic!("Expected BoundaryViolation"),
    }

    // Removing the leaky file clears the violation
    archon
        .remove_file("src/domain/leaky_service.ts")
        .expect("remove_file failed");
    assert_eq!(archon.file_count(), 2);

    let violations_js = archon.evaluate_rules().expect("evaluate_rules failed");
    assert!(
        archon.evaluate_violations().is_empty(),
        "Violations must be empty after removing file"
    );
    #[cfg(target_arch = "wasm32")]
    {
        let violations: Vec<Violation> =
            serde_wasm_bindgen::from_value(violations_js).expect("deserialization failed");
        assert!(violations.is_empty());
    }
    let _ = violations_js;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_circular_dependency_detection() {
    let mut archon = WasmArchon::new();
    archon
        .load_config(ARCHON_CONFIG)
        .expect("load_config failed");

    // Create 3-node cycle: A -> B -> C -> A
    archon
        .add_file(
            "src/app/a.ts",
            "import { b } from './b';\nexport const a = () => b();",
        )
        .expect("add a.ts failed");

    archon
        .add_file(
            "src/app/b.ts",
            "import { c } from './c';\nexport const b = () => c();",
        )
        .expect("add b.ts failed");

    archon
        .add_file(
            "src/app/c.ts",
            "import { a } from './a';\nexport const c = () => a();",
        )
        .expect("add c.ts failed");

    let cycles_js = archon.detect_cycles().expect("detect_cycles failed");
    let cycles = archon.detect_cycle_loops();

    assert_eq!(
        cycles.len(),
        1,
        "Must detect exactly 1 circular dependency loop"
    );
    assert_eq!(cycles[0].length, 3, "Cycle path must have length 3");
    assert!(
        cycles[0].break_point.is_some(),
        "Break point must be suggested"
    );

    #[cfg(target_arch = "wasm32")]
    {
        let cycles_from_js: Vec<DetectedCycle> =
            serde_wasm_bindgen::from_value(cycles_js).expect("deserialization failed");
        assert_eq!(cycles_from_js.len(), 1);
        assert_eq!(cycles_from_js[0].length, 3);
    }
    let _ = cycles_js;

    // Decouple cycle by editing c.ts
    archon
        .add_file("src/app/c.ts", "export const c = () => 'decoupled';")
        .expect("update c.ts failed");

    let cycles_js = archon.detect_cycles().expect("detect_cycles failed");
    assert!(
        archon.detect_cycle_loops().is_empty(),
        "Cycle must be eliminated after decoupling"
    );
    #[cfg(target_arch = "wasm32")]
    {
        let cycles: Vec<DetectedCycle> =
            serde_wasm_bindgen::from_value(cycles_js).expect("deserialization failed");
        assert!(cycles.is_empty());
    }
    let _ = cycles_js;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_downstream_blast_radius_impact() {
    let mut archon = WasmArchon::new();
    archon
        .load_config(ARCHON_CONFIG)
        .expect("load_config failed");

    // domain entity
    archon
        .add_file(
            "src/domain/account.ts",
            "export class Account { balance = 0; }",
        )
        .expect("add account.ts failed");

    // app service importing account
    archon
        .add_file(
            "src/app/account_service.ts",
            "import { Account } from '../domain/account';\nexport class AccountService {}",
        )
        .expect("add account_service.ts failed");

    // app controller importing account_service
    archon
        .add_file(
            "src/app/account_controller.ts",
            "import { AccountService } from './account_service';\nexport class AccountController {}",
        )
        .expect("add account_controller.ts failed");

    // Compute impact of mutating account.ts
    let impact_js = archon
        .compute_impact("src/domain/account.ts")
        .expect("compute_impact failed");
    let report = archon
        .analyze_impact("src/domain/account.ts")
        .expect("analyze_impact failed");

    assert_eq!(report.target, "src/domain/account.ts");
    assert_eq!(report.direct_consumers.len(), 1);
    assert_eq!(report.direct_consumers[0].id, "src/app/account_service.ts");
    assert_eq!(report.transitive_consumers.len(), 1);
    assert_eq!(
        report.transitive_consumers[0].id,
        "src/app/account_controller.ts"
    );
    assert_eq!(report.statistics.direct_consumers_count, 1);
    assert_eq!(report.statistics.transitive_consumers_count, 1);

    #[cfg(target_arch = "wasm32")]
    {
        let report_from_js: ImpactReport =
            serde_wasm_bindgen::from_value(impact_js).expect("deserialization failed");
        assert_eq!(report_from_js.target, "src/domain/account.ts");
        assert_eq!(report_from_js.direct_consumers.len(), 1);
    }
    let _ = impact_js;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_polyglot_python_go_rust_support() {
    let mut archon = WasmArchon::new();
    archon
        .load_config(ARCHON_CONFIG)
        .expect("load_config failed");

    // Python domain & infra
    archon
        .add_file(
            "src/domain/user.py",
            "class User:\n    def __init__(self, name: str):\n        self.name = name\n",
        )
        .expect("add python domain failed");

    archon
        .add_file(
            "src/infra/db.py",
            "class Database:\n    def connect(self):\n        pass\n",
        )
        .expect("add python infra failed");

    // Go application
    archon
        .add_file(
            "src/app/service.go",
            "package app\n\nimport \"src/domain/user\"\n\ntype Service struct {}\n",
        )
        .expect("add go app failed");

    // Rust domain
    archon
        .add_file(
            "src/domain/model.rs",
            "pub struct Model {\n    pub id: u64,\n}\n",
        )
        .expect("add rust domain failed");

    assert_eq!(archon.file_count(), 4);

    let violations_js = archon.evaluate_rules().expect("evaluate_rules failed");
    assert!(
        archon.evaluate_violations().is_empty(),
        "Polyglot workspace should be clean"
    );
    let _ = violations_js;

    // Inject Python domain leak to infra
    archon
        .add_file(
            "src/domain/leaky_user.py",
            "from src.infra.db import Database\nclass LeakyUser:\n    pass\n",
        )
        .expect("add python leak failed");

    let violations_js = archon.evaluate_rules().expect("evaluate_rules failed");
    let violations = archon.evaluate_violations();
    assert_eq!(violations.len(), 1);
    match &violations[0] {
        Violation::Boundary(b) => {
            assert_eq!(b.from_layer, "domain");
            assert_eq!(b.to_layer, "infrastructure");
            assert_eq!(b.from_file, "src/domain/leaky_user.py");
        }
        _ => panic!("Expected BoundaryViolation in Python"),
    }

    #[cfg(target_arch = "wasm32")]
    {
        let violations_from_js: Vec<Violation> =
            serde_wasm_bindgen::from_value(violations_js).expect("deserialization failed");
        assert_eq!(violations_from_js.len(), 1);
    }
    let _ = violations_js;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_diagram_exports() {
    let mut archon = WasmArchon::new();
    archon
        .load_config(ARCHON_CONFIG)
        .expect("load_config failed");

    archon
        .add_file("src/domain/user.ts", "export class User {}")
        .expect("add user.ts failed");

    archon
        .add_file(
            "src/app/service.ts",
            "import { User } from '../domain/user';\nexport class Service {}",
        )
        .expect("add service.ts failed");

    // Mermaid export
    let mermaid_td = archon
        .export_mermaid(Some("TD".to_string()))
        .expect("mermaid TD failed");
    assert!(mermaid_td.starts_with("flowchart TD"));
    assert!(mermaid_td.contains("classDef"));

    let mermaid_lr = archon
        .export_mermaid(Some("LR".to_string()))
        .expect("mermaid LR failed");
    assert!(mermaid_lr.starts_with("flowchart LR"));

    // JSON export
    let json_str = archon.export_graph_json().expect("json export failed");
    assert!(json_str.contains("\"nodes\":"));
    assert!(json_str.contains("\"edges\":"));
    assert!(json_str.contains("\"links\":"));
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn test_wasm_inline_suppression_pragma() {
    let mut archon = WasmArchon::new();
    archon
        .load_config(ARCHON_CONFIG)
        .expect("load_config failed");

    archon
        .add_file("src/infra/db.ts", "export class Database {}")
        .expect("add db.ts failed");

    // File with inline suppression pragma
    archon
        .add_file(
            "src/domain/suppressed.ts",
            r#"
            // archon-ignore-next-line domain-isolation: intentional temporary bridge
            import { Database } from '../infra/db';
            export class SuppressedService {}
            "#,
        )
        .expect("add suppressed.ts failed");

    let violations_js = archon.evaluate_rules().expect("evaluate_rules failed");
    assert!(
        archon.evaluate_violations().is_empty(),
        "Violation must be suppressed by pragma"
    );
    #[cfg(target_arch = "wasm32")]
    {
        let violations: Vec<Violation> =
            serde_wasm_bindgen::from_value(violations_js).expect("deserialization failed");
        assert!(violations.is_empty());
    }
    let _ = violations_js;
}
