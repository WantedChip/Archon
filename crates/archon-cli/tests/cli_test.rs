use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_cli_help_and_version() {
    let mut cmd = Command::cargo_bin("archon").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Blazing-fast polyglot architectural linter",
        ))
        .stdout(predicate::str::contains("check"))
        .stdout(predicate::str::contains("baseline"))
        .stdout(predicate::str::contains("impact"))
        .stdout(predicate::str::contains("graph"))
        .stdout(predicate::str::contains("init"))
        .stdout(predicate::str::contains("cache"))
        .stdout(predicate::str::contains("lsp"));

    let mut cmd_version = Command::cargo_bin("archon").unwrap();
    cmd_version
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("archon"));
}

#[test]
fn test_cli_subcommands_help() {
    let subcommands = [
        ("check", "--strict"),
        ("baseline", "record"),
        ("impact", "<SYMBOL>"),
        ("graph", "--format"),
        ("init", "[PATH]"),
        ("cache", "clean"),
    ];

    for (subcmd, expected_term) in subcommands {
        let mut cmd = Command::cargo_bin("archon").unwrap();
        cmd.args([subcmd, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains(expected_term));
    }
}

#[test]
fn test_cli_invalid_arguments_exit_code_2() {
    let mut cmd_invalid_sub = Command::cargo_bin("archon").unwrap();
    cmd_invalid_sub
        .arg("unknown-command-xyz")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("error: unrecognized subcommand"));

    let mut cmd_invalid_format = Command::cargo_bin("archon").unwrap();
    cmd_invalid_format
        .args(["check", "--format", "invalid-format"])
        .assert()
        .code(2);
}

#[test]
fn test_cli_init_scaffolding() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Run archon init
    let mut cmd = Command::cargo_bin("archon").unwrap();
    cmd.args(["init", root.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Successfully initialized Archon configuration",
        ));

    let config_file = root.join("archon.config.json");
    assert!(config_file.exists());

    let content = fs::read_to_string(&config_file).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert!(parsed.get("layers").is_some());
    assert!(parsed.get("rules").is_some());

    // Second init without --force should fail with code 2
    let mut cmd_duplicate = Command::cargo_bin("archon").unwrap();
    cmd_duplicate
        .args(["init", root.to_str().unwrap()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("already exists"));

    // Init with --force should succeed
    let mut cmd_force = Command::cargo_bin("archon").unwrap();
    cmd_force
        .args(["init", root.to_str().unwrap(), "--force"])
        .assert()
        .success();
}

#[test]
fn test_cli_check_clean_and_violations() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Write archon.config.json
    let config = serde_json::json!({
        "layers": [
            { "name": "domain", "patterns": ["src/domain/**"] },
            { "name": "infra", "patterns": ["src/infra/**"] }
        ],
        "rules": [
            {
                "from": "domain",
                "deny": ["infra"],
                "name": "DomainCannotDependOnInfra",
                "severity": "error"
            }
        ]
    });
    fs::write(
        root.join("archon.config.json"),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();

    let domain_dir = root.join("src").join("domain");
    let infra_dir = root.join("src").join("infra");
    fs::create_dir_all(&domain_dir).unwrap();
    fs::create_dir_all(&infra_dir).unwrap();

    // Clean files: infra imports domain (allowed)
    fs::write(domain_dir.join("entity.ts"), "export class User {}").unwrap();
    fs::write(
        infra_dir.join("repo.ts"),
        "import { User } from '../domain/entity';\nexport class Repo {}",
    )
    .unwrap();

    // Clean check should return exit code 0
    let mut cmd_clean = Command::cargo_bin("archon").unwrap();
    cmd_clean
        .args(["check", root.to_str().unwrap()])
        .assert()
        .code(0)
        .stdout(predicate::str::contains(
            "All architectural checks passed cleanly!",
        ));

    // Introduce violation: domain imports infra
    fs::write(
        domain_dir.join("service.ts"),
        "import { Repo } from '../infra/repo';\nexport class Service {}",
    )
    .unwrap();

    // Violation check should return exit code 1
    let mut cmd_violation = Command::cargo_bin("archon").unwrap();
    cmd_violation
        .args(["check", root.to_str().unwrap()])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("[ERROR]"))
        .stdout(predicate::str::contains("src/domain/service.ts"));

    // Check with --format json
    let mut cmd_json = Command::cargo_bin("archon").unwrap();
    let output = cmd_json
        .args(["check", root.to_str().unwrap(), "--format", "json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let json_val: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(json_val["status"], "violations");
    assert!(!json_val["violations"].as_array().unwrap().is_empty());

    // Check with --format sarif
    let mut cmd_sarif = Command::cargo_bin("archon").unwrap();
    let sarif_output = cmd_sarif
        .args(["check", root.to_str().unwrap(), "--format", "sarif"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();

    let sarif_val: serde_json::Value = serde_json::from_slice(&sarif_output).unwrap();
    assert_eq!(sarif_val["version"], "2.1.0");
    assert!(!sarif_val["runs"].as_array().unwrap().is_empty());
}

#[test]
fn test_cli_check_missing_or_invalid_config_exit_code_2() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Check when no config exists
    let mut cmd_no_config = Command::cargo_bin("archon").unwrap();
    cmd_no_config
        .args(["check", root.to_str().unwrap()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Error discovering Archon config"));

    // Check with non-existent explicit config path
    let mut cmd_bad_path = Command::cargo_bin("archon").unwrap();
    cmd_bad_path
        .args([
            "check",
            root.to_str().unwrap(),
            "--config",
            "non_existent.config.json",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Error loading config"));

    // Check with corrupted/invalid config JSON
    let bad_config = root.join("bad.config.json");
    fs::write(&bad_config, "{ invalid json ").unwrap();
    let mut cmd_corrupt = Command::cargo_bin("archon").unwrap();
    cmd_corrupt
        .args([
            "check",
            root.to_str().unwrap(),
            "--config",
            bad_config.to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Error loading config"));
}

#[test]
fn test_cli_baseline_record_and_prune() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Write config
    let config = serde_json::json!({
        "layers": [
            { "name": "domain", "patterns": ["src/domain/**"] },
            { "name": "infra", "patterns": ["src/infra/**"] }
        ],
        "rules": [
            { "from": "domain", "deny": ["infra"], "severity": "error" }
        ]
    });
    fs::write(
        root.join("archon.config.json"),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();

    let domain_dir = root.join("src").join("domain");
    let infra_dir = root.join("src").join("infra");
    fs::create_dir_all(&domain_dir).unwrap();
    fs::create_dir_all(&infra_dir).unwrap();

    fs::write(domain_dir.join("user.ts"), "export class User {}").unwrap();
    fs::write(infra_dir.join("repo.ts"), "export class Repo {}").unwrap();
    // Disallowed import
    fs::write(
        domain_dir.join("violating.ts"),
        "import { Repo } from '../infra/repo';",
    )
    .unwrap();

    // Verify check fails initially
    let mut cmd_check1 = Command::cargo_bin("archon").unwrap();
    cmd_check1
        .args(["check", root.to_str().unwrap()])
        .assert()
        .code(1);

    // Record baseline snapshot
    let baseline_file = root.join("archon.todo.json");
    let mut cmd_record = Command::cargo_bin("archon").unwrap();
    cmd_record
        .args([
            "baseline",
            "record",
            root.to_str().unwrap(),
            "--output",
            baseline_file.to_str().unwrap(),
        ])
        .assert()
        .code(0)
        .stdout(predicate::str::contains(
            "Recorded 1 violation(s) into baseline snapshot",
        ));

    assert!(baseline_file.exists());

    // Subsequent check should now pass with exit code 0 because violation is baselined
    let mut cmd_check2 = Command::cargo_bin("archon").unwrap();
    cmd_check2
        .args([
            "check",
            root.to_str().unwrap(),
            "--baseline",
            baseline_file.to_str().unwrap(),
        ])
        .assert()
        .code(0)
        .stdout(predicate::str::contains(
            "Baselined: 1 violation(s) suppressed",
        ))
        .stdout(predicate::str::contains(
            "All architectural checks passed cleanly!",
        ));

    // Now resolve the violation by removing violating.ts
    fs::remove_file(domain_dir.join("violating.ts")).unwrap();

    // Prune the baseline
    let mut cmd_prune = Command::cargo_bin("archon").unwrap();
    cmd_prune
        .args([
            "baseline",
            "prune",
            root.to_str().unwrap(),
            "--path",
            baseline_file.to_str().unwrap(),
        ])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("Pruned 1 stale violation(s)"));

    // Verify pruned baseline has 0 violations remaining
    let pruned_content = fs::read_to_string(&baseline_file).unwrap();
    let pruned_json: serde_json::Value = serde_json::from_str(&pruned_content).unwrap();
    assert_eq!(pruned_json["violations"].as_array().unwrap().len(), 0);
}

#[test]
fn test_cli_impact_analysis() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("user.ts"), "export class User {}").unwrap();
    fs::write(
        src.join("repo.ts"),
        "import { User } from './user';\nexport class Repo {}",
    )
    .unwrap();

    // Text output
    let mut cmd_text = Command::cargo_bin("archon").unwrap();
    cmd_text
        .args(["impact", "src/user.ts", root.to_str().unwrap()])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("Impact Report for 'src/user.ts'"))
        .stdout(predicate::str::contains("Direct Consumers: 1"));

    // JSON output
    let mut cmd_json = Command::cargo_bin("archon").unwrap();
    let out = cmd_json
        .args([
            "impact",
            "src/user.ts",
            root.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();

    let json_val: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(json_val["target"], "src/user.ts");
    assert_eq!(json_val["statistics"]["direct_consumers_count"], 1);
}

#[test]
fn test_cli_graph_export() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.ts"), "import { b } from './b';").unwrap();
    fs::write(src.join("b.ts"), "export const b = 42;").unwrap();

    // Mermaid format (default)
    let mut cmd_mermaid = Command::cargo_bin("archon").unwrap();
    cmd_mermaid
        .args(["graph", root.to_str().unwrap()])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("flowchart TD"));

    // DOT format
    let mut cmd_dot = Command::cargo_bin("archon").unwrap();
    cmd_dot
        .args(["graph", root.to_str().unwrap(), "--format", "dot"])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("digraph"));

    // JSON format
    let mut cmd_json = Command::cargo_bin("archon").unwrap();
    let out = cmd_json
        .args(["graph", root.to_str().unwrap(), "--format", "json"])
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();

    let json_val: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert!(json_val.get("nodes").is_some());
    assert!(json_val.get("edges").is_some());

    // Export to file
    let out_file = root.join("diagram.mmd");
    let mut cmd_file = Command::cargo_bin("archon").unwrap();
    cmd_file
        .args([
            "graph",
            root.to_str().unwrap(),
            "--output",
            out_file.to_str().unwrap(),
        ])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("Exported architecture graph to"));

    assert!(out_file.exists());
    let file_content = fs::read_to_string(&out_file).unwrap();
    assert!(file_content.contains("flowchart TD"));
}

#[test]
fn test_cli_cache_clean() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let cache_dir = root.join(".archon").join("cache");
    fs::create_dir_all(&cache_dir).unwrap();
    let cache_file = cache_dir.join("archon_cache.bin");
    fs::write(&cache_file, b"test-cache-data").unwrap();
    assert!(cache_file.exists());

    let mut cmd = Command::cargo_bin("archon").unwrap();
    cmd.args(["cache", "clean", root.to_str().unwrap()])
        .assert()
        .code(0)
        .stdout(predicate::str::contains(
            "Successfully cleaned Archon cache",
        ));

    assert!(!cache_dir.exists());
}

#[test]
fn test_cli_lsp_command() {
    let mut cmd = Command::cargo_bin("archon").unwrap();
    cmd.arg("lsp")
        .assert()
        .code(0)
        .stderr(predicate::str::contains("daemon starting over stdio"));
}
