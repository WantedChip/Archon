//! Legacy baseline snapshot engine and violation suppression for Archon.
//!
//! Provides the primary [`BaselineStore`] and comparison routines to record existing
//! architectural violations into `archon.todo.json` and suppress them during subsequent
//! verification runs, supporting brownfield enterprise adoption.
//!
//! Maintains 100% `wasm32-unknown-unknown` compatibility by gating all OS filesystem
//! operations (`from_file`, `save_to_file`, `load_baseline`, `save_baseline`) behind
//! `#[cfg(not(target_arch = "wasm32"))]`.

pub mod model;

pub use model::{
    compute_fingerprint, fnv1a_hash, BaselineComparison, BaselineMetadata, BaselineStore,
    BaselineViolation,
};

use crate::error::{ArchonError, Result};
use crate::rules::violation::Violation;

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

/// Default baseline snapshot filename.
pub const DEFAULT_BASELINE_PATH: &str = BaselineStore::DEFAULT_PATH;

/// Serializes a `BaselineStore` into a deterministic pretty-printed JSON string.
pub fn to_json_string(baseline: &BaselineStore) -> Result<String> {
    serde_json::to_string_pretty(baseline).map_err(|e| {
        ArchonError::BaselineError(format!("Failed to serialize baseline JSON: {}", e))
    })
}

/// Parses a `BaselineStore` from a JSON string.
pub fn from_json_str(content: &str) -> Result<BaselineStore> {
    serde_json::from_str(content).map_err(|e| {
        ArchonError::BaselineError(format!(
            "Failed to parse baseline JSON (line {}, column {}): {}",
            e.line(),
            e.column(),
            e
        ))
    })
}

/// Creates a new `BaselineStore` from a slice of active violations.
pub fn create_baseline(violations: &[Violation]) -> BaselineStore {
    BaselineStore::from_violations(violations)
}

struct MatchResult {
    active_matched: Vec<bool>,
    baseline_matched: Vec<bool>,
}

fn match_violations(baseline: &BaselineStore, active_violations: &[Violation]) -> MatchResult {
    let mut baseline_matched = vec![false; baseline.violations.len()];
    let mut active_matched = vec![false; active_violations.len()];

    let active_records: Vec<BaselineViolation> = active_violations
        .iter()
        .map(BaselineViolation::from_violation)
        .collect();

    // Pass 1: Exact matches (fingerprint && exact line)
    for (i, active) in active_records.iter().enumerate() {
        if let Some(active_line) = active.line {
            for (j, base) in baseline.violations.iter().enumerate() {
                if !baseline_matched[j]
                    && base.fingerprint == active.fingerprint
                    && base.line == Some(active_line)
                {
                    active_matched[i] = true;
                    baseline_matched[j] = true;
                    break;
                }
            }
        }
    }

    // Pass 2: Line-shift tolerant matches (fingerprint match, selecting closest line distance)
    for (i, active) in active_records.iter().enumerate() {
        if active_matched[i] {
            continue;
        }

        let mut best_match: Option<(usize, usize)> = None;

        for (j, base) in baseline.violations.iter().enumerate() {
            if baseline_matched[j] || base.fingerprint != active.fingerprint {
                continue;
            }

            let dist = match (active.line, base.line) {
                (Some(a), Some(b)) => a.abs_diff(b),
                _ => 0,
            };

            match best_match {
                None => best_match = Some((j, dist)),
                Some((_, best_dist)) if dist < best_dist => {
                    best_match = Some((j, dist));
                }
                _ => {}
            }
        }

        if let Some((j, _)) = best_match {
            active_matched[i] = true;
            baseline_matched[j] = true;
        }
    }

    MatchResult {
        active_matched,
        baseline_matched,
    }
}

/// Compares active violations against a `BaselineStore`.
///
/// Evaluates which active violations match baseline records (`baselined`),
/// which are newly introduced regressions (`net_new`), and which baseline
/// records are no longer present in code (`stale`).
pub fn compare(baseline: &BaselineStore, active_violations: &[Violation]) -> BaselineComparison {
    let match_result = match_violations(baseline, active_violations);

    let mut baselined = Vec::new();
    let mut net_new = Vec::new();
    for (i, &matched) in match_result.active_matched.iter().enumerate() {
        if matched {
            baselined.push(active_violations[i].clone());
        } else {
            net_new.push(active_violations[i].clone());
        }
    }

    let mut stale = Vec::new();
    for (j, &matched) in match_result.baseline_matched.iter().enumerate() {
        if !matched {
            stale.push(baseline.violations[j].clone());
        }
    }

    BaselineComparison {
        baselined,
        net_new,
        stale,
    }
}

/// Prunes stale violations from a `BaselineStore` in-place, returning the removed entries.
///
/// Retains active baselined violations and updates `metadata.total_violations`.
pub fn prune(
    baseline: &mut BaselineStore,
    active_violations: &[Violation],
) -> Vec<BaselineViolation> {
    let match_result = match_violations(baseline, active_violations);

    let mut remaining = Vec::with_capacity(baseline.violations.len());
    let mut pruned = Vec::new();

    for (j, &matched) in match_result.baseline_matched.iter().enumerate() {
        if matched {
            remaining.push(baseline.violations[j].clone());
        } else {
            pruned.push(baseline.violations[j].clone());
        }
    }

    baseline.violations = remaining;
    baseline.metadata.total_violations = baseline.violations.len();
    pruned
}

impl BaselineStore {
    /// Serializes the baseline store into a deterministic pretty-printed JSON string.
    pub fn to_json_string(&self) -> Result<String> {
        to_json_string(self)
    }

    /// Deserializes a baseline store from a JSON string.
    pub fn from_json_str(content: &str) -> Result<Self> {
        from_json_str(content)
    }

    /// Compares active violations against this baseline store.
    pub fn compare(&self, active_violations: &[Violation]) -> BaselineComparison {
        compare(self, active_violations)
    }

    /// Prunes stale violations from this baseline store, updating it in place and returning pruned entries.
    pub fn prune(&mut self, active_violations: &[Violation]) -> Vec<BaselineViolation> {
        prune(self, active_violations)
    }

    /// Filters active violations, returning only net-new violations not suppressed by this baseline.
    pub fn filter_violations(&self, active_violations: &[Violation]) -> Vec<Violation> {
        self.compare(active_violations).net_new
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl BaselineStore {
    /// Loads a baseline store from a JSON file on disk.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        load_baseline(path)
    }

    /// Saves the baseline store to a JSON file on disk.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<()> {
        save_baseline(self, path)
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Loads a baseline store from a JSON file on disk.
pub fn load_baseline(path: impl AsRef<Path>) -> Result<BaselineStore> {
    let path = path.as_ref();
    let content = std::fs::read_to_string(path).map_err(|e| {
        ArchonError::BaselineError(format!(
            "Failed to read baseline file '{}': {}",
            path.display(),
            e
        ))
    })?;
    from_json_str(&content)
}

#[cfg(not(target_arch = "wasm32"))]
/// Saves a baseline store to a JSON file on disk with deterministic pretty formatting.
pub fn save_baseline(baseline: &BaselineStore, path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent).map_err(|e| {
                ArchonError::BaselineError(format!(
                    "Failed to create directory '{}': {}",
                    parent.display(),
                    e
                ))
            })?;
        }
    }
    let json = to_json_string(baseline)?;
    std::fs::write(path, json).map_err(|e| {
        ArchonError::BaselineError(format!(
            "Failed to write baseline file '{}': {}",
            path.display(),
            e
        ))
    })?;
    Ok(())
}
