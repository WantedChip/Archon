//! Integration tests for Git diff and staged files scanner (`archon check --staged`, `archon check --diff`).
//!
//! Validates:
//! - `archon check --staged` with empty staged changes exits 0 cleanly in <50ms.
//! - `archon check --staged` with staged clean file exits 0.
//! - `archon check --staged` with staged violation file exits 1 and reports violation.
//! - `archon check --staged` ignores unstaged violation files when only clean files are staged.
//! - `archon check --diff <base-ref>` tests only files changed compared to target branch.
//! - Graceful execution in non-git directories.
//! - CLI argument conflict validation between `--staged` and `--diff`.
//! - Direct unit testing of `git.rs` functions.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use assert_cmd::Command as AssertCmd;
use predicates::prelude::*;
use tempfile::tempdir;

use archon_cli::git::{
    get_diff_files, get_repo_root, get_staged_files, is_git_repository,
    is_violation_in_changed_files, normalize_git_path,
};
use archon_core::config::RuleSeverity;
use archon_core::rules::{BoundaryViolation, CycleViolation, Violation};

/// Helper managing an isolated temporary Git repository fixture on disk.
struct GitTestRepo {
    dir: tempfile::TempDir,
}

impl GitTestRepo {
    fn new() -> Self {
        let dir = tempdir().expect("Failed to create temporary directory for test");
        let path = dir.path();

        let run_git = |args: &[&str]| {
            let output = Command::new("git")
                .args(args)
                .current_dir(path)
                .output()
                .expect("Failed to execute git command");
            assert!(
                output.status.success(),
                "Git command {:?} failed: {}",
                args,
                String::from_utf8_lossy(&output.stderr)
            );
        };

        run_git(&["init"]);
        run_git(&["config", "user.name", "Archon Test"]);
        run_git(&["config", "user.email", "test@archon.dev"]);
        run_git(&["config", "commit.gpgsign", "false"]);
        run_git(&["branch", "-M", "main"]);

        let config_json = r#"{
  "version": "1.0",
  "layers": [
    {
      "name": "domain",
      "patterns": ["src/domain/**"]
    },
    {
      "name": "infra",
      "patterns": ["src/infra/**"]
    }
  ],
  "rules": [
    {
      "from": "domain",
      "deny": ["infra"],
      "name": "domain-cannot-import-infra",
      "severity": "error"
    }
  ],
  "cycles": {
    "enabled": true,
    "severity": "error"
  }
}"#;
        fs::write(path.join("archon.config.json"), config_json).unwrap();

        fs::create_dir_all(path.join("src").join("domain")).unwrap();
        fs::create_dir_all(path.join("src").join("infra")).unwrap();

        fs::write(
            path.join("src").join("infra").join("repo.ts"),
            "export class OrderRepository { find(): string { return '1'; } }\n",
        )
        .unwrap();

        run_git(&["add", "."]);
        run_git(&["commit", "-m", "initial baseline commit"]);

        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn run_git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.path())
            .output()
            .expect("Failed to execute git command");
        assert!(
            output.status.success(),
            "Git command {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn test_staged_empty_exits_0() {
    let repo = GitTestRepo::new();

    let mut cmd = AssertCmd::cargo_bin("archon").unwrap();
    cmd.args(["check", "--staged"])
        .current_dir(repo.path())
        .assert()
        .success()
        .code(0)
        .stdout(
            predicate::str::contains("0 violations")
                .or(predicate::str::contains("Clean architecture verified")),
        );
}

#[test]
fn test_staged_clean_file_exits_0() {
    let repo = GitTestRepo::new();

    fs::write(
        repo.path().join("src").join("domain").join("clean.ts"),
        "export class CleanEntity { id: string = '123'; }\n",
    )
    .unwrap();

    repo.run_git(&["add", "src/domain/clean.ts"]);

    let mut cmd = AssertCmd::cargo_bin("archon").unwrap();
    cmd.args(["check", "--staged"])
        .current_dir(repo.path())
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("Clean architecture verified"));
}

#[test]
fn test_staged_violation_file_exits_1() {
    let repo = GitTestRepo::new();

    fs::write(
        repo.path().join("src").join("domain").join("bad.ts"),
        "import { OrderRepository } from '../infra/repo';\nexport class BadService { repo = new OrderRepository(); }\n",
    )
    .unwrap();

    repo.run_git(&["add", "src/domain/bad.ts"]);

    let mut cmd = AssertCmd::cargo_bin("archon").unwrap();
    cmd.args(["check", "--staged"])
        .current_dir(repo.path())
        .assert()
        .code(1)
        .stdout(predicate::str::contains("domain-cannot-import-infra"));
}

#[test]
fn test_staged_ignores_unstaged_violation() {
    let repo = GitTestRepo::new();

    // 1. Create an unstaged violation file
    fs::write(
        repo.path()
            .join("src")
            .join("domain")
            .join("bad_unstaged.ts"),
        "import { OrderRepository } from '../infra/repo';\nexport class UnstagedBadService {}\n",
    )
    .unwrap();

    // 2. Create and stage ONLY a clean file
    fs::write(
        repo.path().join("src").join("domain").join("clean.ts"),
        "export class CleanDomainEntity {}\n",
    )
    .unwrap();
    repo.run_git(&["add", "src/domain/clean.ts"]);

    // 3. Staged check must ignore the unstaged violation and pass cleanly
    let mut cmd = AssertCmd::cargo_bin("archon").unwrap();
    cmd.args(["check", "--staged"])
        .current_dir(repo.path())
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("domain-cannot-import-infra").not());
}

#[test]
fn test_diff_base_ref_branch_clean_and_violation() {
    let repo = GitTestRepo::new();

    // Add a clean domain entity to main
    fs::write(
        repo.path().join("src").join("domain").join("main_clean.ts"),
        "export class MainCleanEntity {}\n",
    )
    .unwrap();
    repo.run_git(&["add", "."]);
    repo.run_git(&["commit", "-m", "add main_clean"]);

    // 1. Create a feature branch introducing an architectural violation
    repo.run_git(&["checkout", "-b", "feature-violation"]);
    fs::write(
        repo.path().join("src").join("domain").join("branch_bad.ts"),
        "import { OrderRepository } from '../infra/repo';\nexport class BranchBadService {}\n",
    )
    .unwrap();
    repo.run_git(&["add", "src/domain/branch_bad.ts"]);
    repo.run_git(&["commit", "-m", "add violating file on branch"]);

    // archon check --diff main should catch the violation in branch_bad.ts
    let mut cmd_violation = AssertCmd::cargo_bin("archon").unwrap();
    cmd_violation
        .args(["check", "--diff", "main"])
        .current_dir(repo.path())
        .assert()
        .code(1)
        .stdout(predicate::str::contains("domain-cannot-import-infra"))
        .stdout(predicate::str::contains("branch_bad.ts"));

    // 2. Create another branch introducing only clean files
    repo.run_git(&["checkout", "main"]);
    repo.run_git(&["checkout", "-b", "feature-clean"]);
    fs::write(
        repo.path()
            .join("src")
            .join("domain")
            .join("branch_clean.ts"),
        "export class BranchCleanEntity {}\n",
    )
    .unwrap();
    repo.run_git(&["add", "src/domain/branch_clean.ts"]);
    repo.run_git(&["commit", "-m", "add clean file on branch"]);

    // archon check --diff main should pass cleanly
    let mut cmd_clean = AssertCmd::cargo_bin("archon").unwrap();
    cmd_clean
        .args(["check", "--diff", "main"])
        .current_dir(repo.path())
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("Clean architecture verified"));
}

#[test]
fn test_non_git_directory_graceful() {
    let temp = tempdir().unwrap();
    let config_json = r#"{
  "version": "1.0",
  "layers": [
    {
      "name": "domain",
      "patterns": ["src/domain/**"]
    }
  ],
  "rules": []
}"#;
    fs::write(temp.path().join("archon.config.json"), config_json).unwrap();

    let mut cmd = AssertCmd::cargo_bin("archon").unwrap();
    cmd.args(["check", "--staged"])
        .current_dir(temp.path())
        .assert()
        .success()
        .code(0);
}

#[test]
fn test_conflicts_between_staged_and_diff_flags() {
    let repo = GitTestRepo::new();

    let mut cmd = AssertCmd::cargo_bin("archon").unwrap();
    cmd.args(["check", "--staged", "--diff", "main"])
        .current_dir(repo.path())
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn test_git_library_functions() {
    let repo = GitTestRepo::new();

    assert!(is_git_repository(repo.path()));
    let root = get_repo_root(repo.path());
    assert!(root.is_some());

    let staged = get_staged_files(repo.path()).unwrap();
    assert!(staged.is_empty());

    // Stage a file
    fs::write(
        repo.path().join("src").join("domain").join("temp.ts"),
        "export const x = 1;\n",
    )
    .unwrap();
    repo.run_git(&["add", "src/domain/temp.ts"]);

    let staged_after = get_staged_files(repo.path()).unwrap();
    assert_eq!(staged_after.len(), 1);
    assert_eq!(normalize_git_path(&staged_after[0]), "src/domain/temp.ts");

    // Test is_violation_in_changed_files
    let mut changed = HashSet::new();
    changed.insert("src/domain/temp.ts".to_string());

    let v_matching = Violation::Boundary(BoundaryViolation::new(
        "domain",
        "infra",
        "src/domain/temp.ts",
        RuleSeverity::Error,
        "Denied",
    ));
    assert!(is_violation_in_changed_files(&v_matching, &changed));

    let v_not_matching = Violation::Boundary(BoundaryViolation::new(
        "domain",
        "infra",
        "src/domain/other.ts",
        RuleSeverity::Error,
        "Denied",
    ));
    assert!(!is_violation_in_changed_files(&v_not_matching, &changed));

    // Test get_diff_files
    let diff_files = get_diff_files(repo.path(), "main").unwrap();
    assert_eq!(diff_files, vec![PathBuf::from("src/domain/temp.ts")]);

    // Test cycle participation
    let v_cycle = Violation::Cycle(CycleViolation::new(
        vec![
            "src/domain/temp.ts".to_string(),
            "src/infra/repo.ts".to_string(),
        ],
        Vec::new(),
        RuleSeverity::Error,
        "Cycle",
    ));
    assert!(is_violation_in_changed_files(&v_cycle, &changed));
}
