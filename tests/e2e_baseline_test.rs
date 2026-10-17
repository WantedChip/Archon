//! End-to-end baseline lifecycle and incremental cache test suite for Archon.
//!
//! Evaluates:
//! - Baseline snapshot recording (`archon baseline record`).
//! - Legacy violation suppression across multi-package repositories (`archon.todo.json`).
//! - Net-new untracked violation detection and failure while baselines are active.
//! - Baseline pruning (`archon baseline prune`) when debt is retired.
//! - Content-hashed incremental cache (`.archon/cache/archon_cache.bin`).
//! - Cold vs warm cache runs producing identical byte-for-byte diagnostic violations.
//! - Incremental dirty file re-parsing under sequential file edits.

use assert_cmd::Command;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

/// Helper resolving fixture root directory path.
fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

/// Helper recursively copying a directory tree into a destination.
fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> std::io::Result<()> {
    fs::create_dir_all(&dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dest_path = dst.as_ref().join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(entry.path(), dest_path)?;
        } else {
            fs::copy(entry.path(), dest_path)?;
        }
    }
    Ok(())
}

#[test]
fn test_baseline_record_and_suppression_lifecycle() {
    let fixture_src = fixture_path("modular_monolith_py");
    let temp = tempdir().expect("create temp dir");
    copy_dir_all(&fixture_src, temp.path()).expect("copy fixture to temp");

    // Ensure baseline file does not exist initially
    let baseline_file = temp.path().join("archon.todo.json");
    if baseline_file.exists() {
        let _ = fs::remove_file(&baseline_file);
    }

    // Step 1: Initial cold check without baseline -> must fail with 1 violation
    let mut cmd_cold = Command::cargo_bin("archon").unwrap();
    let cold_output = cmd_cold
        .args([
            "check",
            temp.path().to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let cold_json: Value = serde_json::from_slice(&cold_output).expect("Valid JSON");
    assert_eq!(cold_json["status"], "violations");
    assert_eq!(cold_json["summary"]["errors"], 1);
    assert_eq!(
        cold_json["violations"][0]["rule"],
        "shared-kernel-isolation"
    );

    // Step 2: Record existing violation into baseline snapshot
    let mut cmd_record = Command::cargo_bin("archon").unwrap();
    cmd_record
        .args([
            "baseline",
            "record",
            temp.path().to_str().unwrap(),
            "--output",
            "archon.todo.json",
        ])
        .assert()
        .success();

    assert!(
        baseline_file.is_file(),
        "Baseline snapshot must be created on disk"
    );

    let baseline_content = fs::read_to_string(&baseline_file).expect("Read baseline file");
    let baseline_store: Value =
        serde_json::from_str(&baseline_content).expect("Valid baseline JSON");
    assert_eq!(baseline_store["version"], 1);
    assert_eq!(baseline_store["metadata"]["total_violations"], 1);
    let violations = baseline_store["violations"]
        .as_array()
        .expect("violations array in baseline store");
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0]["rule"], "shared-kernel-isolation");
    assert!(violations[0]["fingerprint"].as_str().is_some());

    // Step 3: Run check with baseline active -> must succeed with 0 active violations!
    let mut cmd_suppressed = Command::cargo_bin("archon").unwrap();
    let suppressed_output = cmd_suppressed
        .args([
            "check",
            temp.path().to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let suppressed_json: Value = serde_json::from_slice(&suppressed_output).expect("Valid JSON");
    assert_eq!(suppressed_json["status"], "clean");
    assert_eq!(suppressed_json["summary"]["errors"], 0);
    assert_eq!(suppressed_json["violations"].as_array().unwrap().len(), 0);
    assert_eq!(suppressed_json["baseline"]["baselined_count"], 1);
    assert_eq!(suppressed_json["baseline"]["stale_count"], 0);
}

#[test]
fn test_baseline_untracked_new_violation_rejection() {
    let fixture_src = fixture_path("modular_monolith_py");
    let temp = tempdir().expect("create temp dir");
    copy_dir_all(&fixture_src, temp.path()).expect("copy fixture to temp");

    // 1. Record initial baseline
    let mut cmd_record = Command::cargo_bin("archon").unwrap();
    cmd_record
        .args([
            "baseline",
            "record",
            temp.path().to_str().unwrap(),
            "--output",
            "archon.todo.json",
        ])
        .assert()
        .success();

    // 2. Introduce a new net-new violation in packages/orders/orders/api.py
    // Orders is only allowed to depend on shared, so importing billing violates orders-isolation
    let orders_api = temp
        .path()
        .join("packages")
        .join("orders")
        .join("orders")
        .join("api.py");
    let mut content = fs::read_to_string(&orders_api).expect("read api.py");
    content.insert_str(
        0,
        "from packages.billing.billing.pricing import calculate_tax\n",
    );
    fs::write(&orders_api, content).expect("write modified api.py");

    // 3. Check must now FAIL due to the net-new violation, while original remains suppressed
    let mut cmd_check = Command::cargo_bin("archon").unwrap();
    let output = cmd_check
        .args([
            "check",
            temp.path().to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).expect("Valid JSON");
    assert_eq!(parsed["status"], "violations");
    assert_eq!(parsed["summary"]["errors"], 1);

    let active_violations = parsed["violations"].as_array().unwrap();
    assert_eq!(active_violations.len(), 1);
    assert_eq!(active_violations[0]["rule"], "orders-isolation");
    assert_eq!(
        active_violations[0]["file"],
        "packages/orders/orders/api.py"
    );
    assert_eq!(parsed["baseline"]["baselined_count"], 1);
}

#[test]
fn test_baseline_prune_lifecycle() {
    let fixture_src = fixture_path("modular_monolith_py");
    let temp = tempdir().expect("create temp dir");
    copy_dir_all(&fixture_src, temp.path()).expect("copy fixture to temp");

    // 1. Record baseline containing 1 violation
    let mut cmd_record = Command::cargo_bin("archon").unwrap();
    cmd_record
        .args([
            "baseline",
            "record",
            temp.path().to_str().unwrap(),
            "--output",
            "archon.todo.json",
        ])
        .assert()
        .success();

    // 2. Retire technical debt: fix the violation in packages/shared/shared/kernel.py
    let kernel_py = temp
        .path()
        .join("packages")
        .join("shared")
        .join("shared")
        .join("kernel.py");
    let clean_kernel = r#""""Shared kernel entities."""

class BaseEntity:
    def __init__(self, id: str):
        self.id = id
"#;
    fs::write(&kernel_py, clean_kernel).expect("write cleaned kernel.py");

    // 3. Prune stale violations from the baseline
    let mut cmd_prune = Command::cargo_bin("archon").unwrap();
    cmd_prune
        .args([
            "baseline",
            "prune",
            temp.path().to_str().unwrap(),
            "--baseline-path",
            "archon.todo.json",
        ])
        .assert()
        .success();

    // 4. Verify baseline snapshot on disk now has 0 remaining violations
    let baseline_file = temp.path().join("archon.todo.json");
    let pruned_content = fs::read_to_string(&baseline_file).expect("read pruned baseline");
    let pruned_store: Value = serde_json::from_str(&pruned_content).expect("Valid JSON");
    assert_eq!(pruned_store["metadata"]["total_violations"], 0);
    assert_eq!(pruned_store["violations"].as_array().unwrap().len(), 0);

    // 5. Check passes cleanly
    let mut cmd_check = Command::cargo_bin("archon").unwrap();
    cmd_check
        .args(["check", temp.path().to_str().unwrap(), "--format", "json"])
        .assert()
        .success();
}

#[test]
fn test_incremental_cache_cold_vs_warm_byte_for_byte_parity() {
    let fixture_src = fixture_path("polyglot_monorepo");
    let temp = tempdir().expect("create temp dir");
    copy_dir_all(&fixture_src, temp.path()).expect("copy fixture to temp");

    let cache_file = temp
        .path()
        .join(".archon")
        .join("cache")
        .join("archon_cache.bin");

    // Run 1: Cold run without cache
    let mut cmd_cold = Command::cargo_bin("archon").unwrap();
    let cold_output = cmd_cold
        .args([
            "check",
            temp.path().to_str().unwrap(),
            "--format",
            "json",
            "--no-cache",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let cold_json: Value = serde_json::from_slice(&cold_output).expect("Valid cold JSON");
    let cold_violations = &cold_json["violations"];

    // Run 2: First run with cache enabled (builds .archon/cache/archon_cache.bin)
    let mut cmd_cache_build = Command::cargo_bin("archon").unwrap();
    let cache_build_output = cmd_cache_build
        .args(["check", temp.path().to_str().unwrap(), "--format", "json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    assert!(
        cache_file.is_file(),
        "Binary cache file must be written to disk"
    );

    let cache_build_json: Value = serde_json::from_slice(&cache_build_output).expect("Valid JSON");
    let cache_build_violations = &cache_build_json["violations"];
    assert_eq!(
        cold_violations, cache_build_violations,
        "Cache-building run violations must match cold run exactly"
    );

    // Run 3: Warm cache run (reading directly from .archon/cache/archon_cache.bin)
    let mut cmd_warm = Command::cargo_bin("archon").unwrap();
    let warm_output = cmd_warm
        .args(["check", temp.path().to_str().unwrap(), "--format", "json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let warm_json: Value = serde_json::from_slice(&warm_output).expect("Valid warm JSON");
    let warm_violations = &warm_json["violations"];

    // Assert that warm run matches cold run violations byte-for-byte / field-for-field
    assert_eq!(
        cold_violations, warm_violations,
        "Warm run violations must match cold run byte-for-byte in violation diagnostics"
    );
    assert_eq!(cold_json["summary"], warm_json["summary"]);
    assert_eq!(cold_json["status"], warm_json["status"]);
    assert_eq!(cold_json["files_checked"], warm_json["files_checked"]);
}

#[test]
fn test_incremental_cache_invalidation_under_sequential_file_edits() {
    let fixture_src = fixture_path("clean_architecture_ts");
    let temp = tempdir().expect("create temp dir");
    copy_dir_all(&fixture_src, temp.path()).expect("copy fixture to temp");

    let user_ts = temp
        .path()
        .join("src")
        .join("domain")
        .join("entities")
        .join("User.ts");

    // Step 1: Initial run builds cache
    let mut cmd_init = Command::cargo_bin("archon").unwrap();
    cmd_init
        .args(["check", temp.path().to_str().unwrap(), "--format", "json"])
        .assert()
        .code(1);

    // Step 2: Warm check without edits -> succeeds from cache
    let mut cmd_warm = Command::cargo_bin("archon").unwrap();
    let warm_output = cmd_warm
        .args(["check", temp.path().to_str().unwrap(), "--format", "json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let warm_json: Value = serde_json::from_slice(&warm_output).expect("Valid JSON");
    let warm_violations = warm_json["violations"].as_array().unwrap();
    assert!(
        warm_violations
            .iter()
            .any(|v| v["file"] == "src/domain/entities/User.ts" && v["rule"] == "domain-boundary"),
        "User.ts domain-boundary violation must be present"
    );

    // Step 3: Sequential edit: Fix User.ts to decouple it from infrastructure
    let clean_user = r#"export class User {
  constructor(
    public readonly id: string,
    public readonly name: string
  ) {}

  public isValid(): boolean {
    return this.name.length > 0;
  }
}
"#;
    fs::write(&user_ts, clean_user).expect("write clean User.ts");

    // Step 4: Run check -> cache engine detects single dirty file, re-evaluates
    let mut cmd_after_fix = Command::cargo_bin("archon").unwrap();
    let fix_output = cmd_after_fix
        .args([
            "check",
            temp.path().to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .code(1) // Still fails on presentation layer violation
        .get_output()
        .stdout
        .clone();

    let fix_json: Value = serde_json::from_slice(&fix_output).expect("Valid JSON");
    let fix_violations = fix_json["violations"].as_array().unwrap();
    assert!(
        !fix_violations
            .iter()
            .any(|v| v["file"] == "src/domain/entities/User.ts"),
        "User.ts violations must be completely cleared after fixing the file"
    );

    // Step 5: Sequential edit: Re-introduce illegal dependency into User.ts
    let broken_user = r#"import { SqlUserRepository } from '../../infrastructure/database/SqlUserRepository';

export class User {
  constructor(
    public readonly id: string,
    public readonly name: string,
    private readonly repo?: SqlUserRepository
  ) {}
}
"#;
    fs::write(&user_ts, broken_user).expect("write broken User.ts");

    // Step 6: Run check -> cache engine detects dirty file, violation reappears!
    let mut cmd_after_break = Command::cargo_bin("archon").unwrap();
    let break_output = cmd_after_break
        .args(["check", temp.path().to_str().unwrap(), "--format", "json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let break_json: Value = serde_json::from_slice(&break_output).expect("Valid JSON");
    let break_violations = break_json["violations"].as_array().unwrap();
    assert!(
        break_violations
            .iter()
            .any(|v| v["file"] == "src/domain/entities/User.ts" && v["rule"] == "domain-boundary"),
        "User.ts domain-boundary violation must reappear after editing the file"
    );
}
