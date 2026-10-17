//! Git diff discovery, staged files scanner, and repository inspection.
//!
//! Provides lightweight `git` CLI process execution for detecting staged files
//! (`git diff --cached`) and branch diffs (`git diff <base-ref>...HEAD`), with
//! path normalization and graceful fallback for non-git environments or empty diffs.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Result;
use archon_core::rules::Violation;

/// Checks whether the given directory is inside a Git repository work tree.
pub fn is_git_repository(repo_root: &Path) -> bool {
    let output = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(repo_root)
        .output();

    match output {
        Ok(out) => out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true",
        Err(_) => false,
    }
}

/// Discovers the absolute root directory of the surrounding Git repository.
pub fn get_repo_root(path: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(path)
        .output()
        .ok()?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    None
}

/// Normalizes a path into a forward-slash string without leading `./` or `/`.
pub fn normalize_git_path(path: impl AsRef<Path>) -> String {
    let s = path.as_ref().to_string_lossy().replace('\\', "/");
    let trimmed = s.trim_start_matches("./");
    let trimmed = trimmed.strip_prefix('/').unwrap_or(trimmed);
    trimmed.to_string()
}

/// Parses null-byte separated (`-z`) output from git diff commands.
fn parse_git_nul_output(bytes: &[u8]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for chunk in bytes.split(|&b| b == 0) {
        if chunk.is_empty() {
            continue;
        }
        let s = String::from_utf8_lossy(chunk).trim().to_string();
        if s.is_empty() {
            continue;
        }
        let normalized = normalize_git_path(&s);
        if !normalized.starts_with("../") && !normalized.is_empty() {
            files.push(PathBuf::from(normalized));
        }
    }
    files.sort();
    files.dedup();
    files
}

/// Retrieves list of staged files in the Git index relative to `repo_root`.
///
/// Executes `git diff --name-only --cached -z --relative`. Gracefully returns an empty list
/// if the directory is not inside a Git repository or if `git` is not installed.
pub fn get_staged_files(repo_root: &Path) -> Result<Vec<PathBuf>> {
    if !is_git_repository(repo_root) {
        return Ok(Vec::new());
    }

    let output = match Command::new("git")
        .args(["diff", "--name-only", "--cached", "-z", "--relative"])
        .current_dir(repo_root)
        .output()
    {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!("git executable not found in PATH: {e}");
            return Ok(Vec::new());
        }
        Err(e) => return Err(e.into()),
    };

    if !output.status.success() {
        // Fallback without --relative in case git version lacks support
        let output_fallback = Command::new("git")
            .args(["diff", "--name-only", "--cached", "-z"])
            .current_dir(repo_root)
            .output();

        if let Ok(out2) = output_fallback {
            if out2.status.success() {
                return Ok(parse_git_nul_output(&out2.stdout));
            }
        }
        return Ok(Vec::new());
    }

    Ok(parse_git_nul_output(&output.stdout))
}

/// Retrieves list of modified files between current branch/HEAD and `base_ref`.
///
/// Computes changed files using `git diff --name-only -z --relative <base-ref>...HEAD`
/// alongside any uncommitted working tree or staged changes. Gracefully handles non-git
/// environments or empty diffs.
pub fn get_diff_files(repo_root: &Path, base_ref: &str) -> Result<Vec<PathBuf>> {
    let base = base_ref.trim();
    if base.is_empty() {
        return Ok(Vec::new());
    }

    if !is_git_repository(repo_root) {
        return Ok(Vec::new());
    }

    let mut all_files = Vec::new();

    // 1. Calculate committed changes on this branch since diverging from base_ref
    let diff_arg = if base.contains("..") {
        base.to_string()
    } else {
        format!("{base}...HEAD")
    };

    let branch_output = match Command::new("git")
        .args(["diff", "--name-only", "-z", "--relative", &diff_arg])
        .current_dir(repo_root)
        .output()
    {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!("git executable not found in PATH: {e}");
            return Ok(Vec::new());
        }
        Err(e) => return Err(e.into()),
    };

    if branch_output.status.success() {
        all_files.extend(parse_git_nul_output(&branch_output.stdout));
    } else {
        // Fallback: direct diff against base_ref without triple-dot
        let direct_output = Command::new("git")
            .args(["diff", "--name-only", "-z", "--relative", base])
            .current_dir(repo_root)
            .output();

        if let Ok(out) = direct_output {
            if out.status.success() {
                all_files.extend(parse_git_nul_output(&out.stdout));
            } else {
                let stderr = String::from_utf8_lossy(&out.stderr);
                anyhow::bail!("git diff against '{base}' failed: {}", stderr.trim());
            }
        }
    }

    // 2. Also capture uncommitted working tree modifications
    if let Ok(wt_output) = Command::new("git")
        .args(["diff", "--name-only", "-z", "--relative"])
        .current_dir(repo_root)
        .output()
    {
        if wt_output.status.success() {
            all_files.extend(parse_git_nul_output(&wt_output.stdout));
        }
    }

    // 3. Also capture staged modifications
    if let Ok(staged_output) = Command::new("git")
        .args(["diff", "--name-only", "--cached", "-z", "--relative"])
        .current_dir(repo_root)
        .output()
    {
        if staged_output.status.success() {
            all_files.extend(parse_git_nul_output(&staged_output.stdout));
        }
    }

    all_files.sort();
    all_files.dedup();
    Ok(all_files)
}

/// Checks whether an architectural violation originates from, or participates in,
/// any of the specified changed files.
pub fn is_violation_in_changed_files(v: &Violation, changed_files: &HashSet<String>) -> bool {
    match v {
        Violation::Boundary(b) => {
            let from = normalize_git_path(&b.from_file);
            changed_files.contains(&from)
        }
        Violation::PublicApi(p) => {
            let from = normalize_git_path(&p.from_file);
            changed_files.contains(&from)
        }
        Violation::Suppression(s) => {
            let file = normalize_git_path(&s.file);
            changed_files.contains(&file)
        }
        Violation::Cycle(c) => {
            c.files
                .iter()
                .any(|f| changed_files.contains(&normalize_git_path(f)))
                || {
                    let from = normalize_git_path(c.from_file());
                    changed_files.contains(&from)
                }
        }
    }
}
