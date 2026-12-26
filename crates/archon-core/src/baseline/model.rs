//! Baseline data structures, violation snapshot models, and comparison results.
//!
//! Provides:
//! - [`BaselineViolation`]: Recorded violation representation with line-shift tolerant fingerprinting.
//! - [`BaselineMetadata`]: Tool metadata, timestamp, and violation counts for a snapshot.
//! - [`BaselineStore`]: Complete snapshot container serializable to/from `archon.todo.json`.
//! - [`BaselineComparison`]: Partitioning of active violations against baseline (baselined, net-new, stale).

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::rules::normalize_path;
use crate::rules::violation::Violation;

/// 64-bit FNV-1a non-cryptographic hash function.
///
/// Guaranteed to produce identical, platform-agnostic output on all targets including `wasm32`.
pub fn fnv1a_hash(bytes: &[u8]) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Returns a canonical rotation-invariant key for a cycle node list (e.g., `"a.ts->b.ts->c.ts->a.ts"`).
fn canonical_cycle_key(cycle: &[String]) -> String {
    if cycle.is_empty() {
        return String::new();
    }

    let normalized: Vec<String> = cycle.iter().map(|n| normalize_path(n)).collect();
    let is_closed = normalized.len() > 1 && normalized.first() == normalized.last();
    let k = if is_closed {
        normalized.len() - 1
    } else {
        normalized.len()
    };

    if k == 0 {
        return String::new();
    }

    let mut min_idx = 0;
    for i in 1..k {
        if normalized[i] < normalized[min_idx] {
            min_idx = i;
        }
    }

    let mut rotated = Vec::with_capacity(k + 1);
    for i in 0..k {
        rotated.push(normalized[(min_idx + i) % k].as_str());
    }
    rotated.push(normalized[min_idx].as_str());
    rotated.join("->")
}

/// Computes a deterministic 64-bit FNV-1a hex fingerprint for a violation signature.
///
/// Incorporates the rule name, normalized source file, normalized target file, and symbol.
/// Intentionally excludes line/column coordinates to achieve line-shift tolerance.
pub fn compute_fingerprint(
    rule: &str,
    source_file: &str,
    target_file: Option<&str>,
    symbol: Option<&str>,
) -> String {
    let mut raw = String::with_capacity(rule.len() + source_file.len() + 32);
    raw.push_str(rule);
    raw.push(':');
    raw.push_str(source_file);
    raw.push(':');
    if let Some(target) = target_file {
        raw.push_str(target);
    }
    raw.push(':');
    if let Some(sym) = symbol {
        raw.push_str(sym);
    }

    let hash = fnv1a_hash(raw.as_bytes());
    format!("{:016x}", hash)
}

/// A recorded architectural violation within a legacy baseline store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineViolation {
    /// Name or identifier of the rule or category that was violated.
    pub rule: String,

    /// Source file path containing the violation (normalized to forward slashes).
    #[serde(rename = "source_file", alias = "from_file")]
    pub source_file: String,

    /// Target file path being imported or referenced, if known.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "target_file",
        alias = "to_file"
    )]
    pub target_file: Option<String>,

    /// Imported symbol or entity name, if known.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "symbol",
        alias = "target_symbol",
        alias = "imported_symbol"
    )]
    pub symbol: Option<String>,

    /// 1-based source line number where the violation occurred, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,

    /// 1-based source column number where the violation occurred, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,

    /// Deterministic content hash incorporating rule, source, target, and symbol for line-shift tolerance.
    #[serde(rename = "fingerprint", alias = "hash", alias = "line_hash")]
    pub fingerprint: String,

    /// Optional explanatory diagnostic message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl BaselineViolation {
    /// Creates a new `BaselineViolation` and automatically computes its fingerprint.
    pub fn new(
        rule: impl Into<String>,
        source_file: impl Into<String>,
        target_file: Option<String>,
        symbol: Option<String>,
        line: Option<usize>,
        column: Option<usize>,
    ) -> Self {
        let rule = rule.into();
        let source_file = normalize_path(&source_file.into());
        let target_file = target_file.map(|t| normalize_path(&t));
        let fingerprint = compute_fingerprint(
            &rule,
            &source_file,
            target_file.as_deref(),
            symbol.as_deref(),
        );

        Self {
            rule,
            source_file,
            target_file,
            symbol,
            line,
            column,
            fingerprint,
            message: None,
        }
    }

    /// Attaches an optional human-readable diagnostic message.
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Overrides the computed fingerprint with an explicit hash value.
    pub fn with_fingerprint(mut self, fingerprint: impl Into<String>) -> Self {
        self.fingerprint = fingerprint.into();
        self
    }

    /// Converts an active `Violation` into a recorded `BaselineViolation`.
    pub fn from_violation(v: &Violation) -> Self {
        match v {
            Violation::Boundary(b) => {
                let rule = b
                    .rule_name
                    .clone()
                    .unwrap_or_else(|| format!("boundary:{}->{}", b.from_layer, b.to_layer));
                let source_file = normalize_path(&b.from_file);
                let target_file = b.to_file.as_ref().map(|f| normalize_path(f));
                let symbol = b.target_symbol.clone();
                let fingerprint = compute_fingerprint(
                    &rule,
                    &source_file,
                    target_file.as_deref(),
                    symbol.as_deref(),
                );

                Self {
                    rule,
                    source_file,
                    target_file,
                    symbol,
                    line: b.line,
                    column: b.column,
                    fingerprint,
                    message: Some(b.message.clone()),
                }
            }
            Violation::PublicApi(p) => {
                let rule = p
                    .rule_name
                    .clone()
                    .unwrap_or_else(|| "public-api".to_string());
                let source_file = normalize_path(&p.from_file);
                let target_file = p.to_file.as_ref().map(|f| normalize_path(f));
                let symbol = p.target_symbol.clone();
                let fingerprint = compute_fingerprint(
                    &rule,
                    &source_file,
                    target_file.as_deref(),
                    symbol.as_deref(),
                );

                Self {
                    rule,
                    source_file,
                    target_file,
                    symbol,
                    line: p.line,
                    column: p.column,
                    fingerprint,
                    message: Some(p.message.clone()),
                }
            }
            Violation::Suppression(s) => {
                let rule = format!("suppression:{}", s.directive);
                let source_file = normalize_path(&s.file);
                let target_file = None;
                let symbol = None;
                let fingerprint = compute_fingerprint(&rule, &source_file, None, None);

                Self {
                    rule,
                    source_file,
                    target_file,
                    symbol,
                    line: Some(s.line),
                    column: s.column,
                    fingerprint,
                    message: Some(s.message.clone()),
                }
            }
            Violation::Cycle(c) => {
                let rule = "cycle".to_string();
                let source_file = normalize_path(c.from_file());
                let target_file = c
                    .steps
                    .first()
                    .and_then(|s| s.to_file.as_ref())
                    .map(|f| normalize_path(f))
                    .or_else(|| c.cycle.get(1).map(|f| normalize_path(f)));
                let cycle_key = canonical_cycle_key(&c.cycle);
                let symbol = None;
                let fingerprint = if cycle_key.is_empty() {
                    compute_fingerprint(
                        &rule,
                        &source_file,
                        target_file.as_deref(),
                        symbol.as_deref(),
                    )
                } else {
                    compute_fingerprint(&rule, "", None, Some(cycle_key.as_str()))
                };

                Self {
                    rule,
                    source_file,
                    target_file,
                    symbol,
                    line: c.line(),
                    column: c.column(),
                    fingerprint,
                    message: Some(c.message.clone()),
                }
            }
        }
    }

    /// Returns the rule name or category.
    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// Returns the source file path.
    pub fn source_file(&self) -> &str {
        &self.source_file
    }

    /// Alias for `source_file()`.
    pub fn from_file(&self) -> &str {
        &self.source_file
    }

    /// Returns the target file path, if known.
    pub fn target_file(&self) -> Option<&str> {
        self.target_file.as_deref()
    }

    /// Alias for `target_file()`.
    pub fn to_file(&self) -> Option<&str> {
        self.target_file.as_deref()
    }

    /// Returns the imported symbol or entity, if known.
    pub fn symbol(&self) -> Option<&str> {
        self.symbol.as_deref()
    }

    /// Alias for `symbol()`.
    pub fn target_symbol(&self) -> Option<&str> {
        self.symbol.as_deref()
    }

    /// Alias for `symbol()`.
    pub fn imported_symbol(&self) -> Option<&str> {
        self.symbol.as_deref()
    }

    /// Returns the 1-based source line number, if available.
    pub fn line(&self) -> Option<usize> {
        self.line
    }

    /// Returns the 1-based source column number, if available.
    pub fn column(&self) -> Option<usize> {
        self.column
    }

    /// Returns the deterministic violation fingerprint.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Returns the optional explanatory message.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }
}

impl Ord for BaselineViolation {
    fn cmp(&self, other: &Self) -> Ordering {
        self.source_file
            .cmp(&other.source_file)
            .then_with(|| self.line.cmp(&other.line))
            .then_with(|| self.column.cmp(&other.column))
            .then_with(|| self.rule.cmp(&other.rule))
            .then_with(|| self.target_file.cmp(&other.target_file))
            .then_with(|| self.symbol.cmp(&other.symbol))
            .then_with(|| self.fingerprint.cmp(&other.fingerprint))
            .then_with(|| self.message.cmp(&other.message))
    }
}

impl PartialOrd for BaselineViolation {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl From<&Violation> for BaselineViolation {
    fn from(v: &Violation) -> Self {
        Self::from_violation(v)
    }
}

impl From<Violation> for BaselineViolation {
    fn from(v: Violation) -> Self {
        Self::from_violation(&v)
    }
}

impl fmt::Display for BaselineViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loc = match (self.line, self.column) {
            (Some(l), Some(c)) => format!("{}:{}:{}", self.source_file, l, c),
            (Some(l), None) => format!("{}:{}", self.source_file, l),
            (None, _) => self.source_file.clone(),
        };
        let target_str = match (&self.target_file, &self.symbol) {
            (Some(tf), Some(sym)) => format!(" -> {} ({})", tf, sym),
            (Some(tf), None) => format!(" -> {}", tf),
            (None, Some(sym)) => format!(" ({})", sym),
            (None, None) => String::new(),
        };
        write!(
            f,
            "{}: [{}] [fp:{}]{}",
            loc, self.rule, self.fingerprint, target_str
        )
    }
}

/// Metadata recorded alongside baseline violations in `archon.todo.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineMetadata {
    /// Optional ISO-8601 or formatted timestamp when the snapshot was generated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,

    /// Total number of baseline violations recorded in this snapshot.
    pub total_violations: usize,

    /// Archon tool version that generated this baseline snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_version: Option<String>,
}

impl BaselineMetadata {
    /// Creates a new `BaselineMetadata` instance with tool version populated.
    pub fn new(total_violations: usize) -> Self {
        Self {
            timestamp: None,
            total_violations,
            tool_version: Some(env!("CARGO_PKG_VERSION").to_string()),
        }
    }

    /// Attaches an optional timestamp string.
    pub fn with_timestamp(mut self, timestamp: impl Into<String>) -> Self {
        self.timestamp = Some(timestamp.into());
        self
    }

    /// Overrides the recorded tool version.
    pub fn with_tool_version(mut self, version: impl Into<String>) -> Self {
        self.tool_version = Some(version.into());
        self
    }
}

fn default_baseline_version() -> u32 {
    1
}

/// Root snapshot container for legacy baseline violations (`archon.todo.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineStore {
    /// Baseline schema format version (currently `1`).
    #[serde(default = "default_baseline_version")]
    pub version: u32,

    /// Baseline metadata including timestamp and total count.
    pub metadata: BaselineMetadata,

    /// Sorted and deterministic list of recorded baseline violations.
    #[serde(default)]
    pub violations: Vec<BaselineViolation>,
}

impl Default for BaselineStore {
    fn default() -> Self {
        Self::new()
    }
}

impl BaselineStore {
    /// Default filename for the legacy baseline snapshot file.
    pub const DEFAULT_PATH: &str = "archon.todo.json";

    /// Creates an empty `BaselineStore` initialized to version 1.
    pub fn new() -> Self {
        Self {
            version: 1,
            metadata: BaselineMetadata::new(0),
            violations: Vec::new(),
        }
    }

    /// Creates a deterministic, sorted `BaselineStore` from a slice of active violations.
    pub fn from_violations(violations: &[Violation]) -> Self {
        let mut entries: Vec<BaselineViolation> = violations
            .iter()
            .map(BaselineViolation::from_violation)
            .collect();
        entries.sort();

        let total = entries.len();
        Self {
            version: 1,
            metadata: BaselineMetadata::new(total),
            violations: entries,
        }
    }

    /// Returns the number of recorded baseline violations.
    pub fn len(&self) -> usize {
        self.violations.len()
    }

    /// Returns true if there are zero recorded violations.
    pub fn is_empty(&self) -> bool {
        self.violations.is_empty()
    }

    /// Sorts the violations deterministically and updates `metadata.total_violations`.
    pub fn sort(&mut self) {
        self.violations.sort();
        self.metadata.total_violations = self.violations.len();
    }

    /// Appends a new violation to the baseline store and re-sorts.
    pub fn add_violation(&mut self, violation: BaselineViolation) {
        self.violations.push(violation);
        self.sort();
    }

    /// Clears all violations from the baseline store.
    pub fn clear(&mut self) {
        self.violations.clear();
        self.metadata.total_violations = 0;
    }
}

impl fmt::Display for BaselineStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "BaselineStore v{} ({} violations)",
            self.version,
            self.violations.len()
        )
    }
}

/// Results of comparing active codebase violations against a `BaselineStore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineComparison {
    /// Active violations present in the baseline (suppressed from failing the check).
    pub baselined: Vec<Violation>,

    /// Newly introduced violations not found in the baseline (failing regressions).
    pub net_new: Vec<Violation>,

    /// Baseline entries that are no longer present in code (resolved / prunable).
    pub stale: Vec<BaselineViolation>,
}

impl BaselineComparison {
    /// Constructs a new `BaselineComparison`.
    pub fn new(
        baselined: Vec<Violation>,
        net_new: Vec<Violation>,
        stale: Vec<BaselineViolation>,
    ) -> Self {
        Self {
            baselined,
            net_new,
            stale,
        }
    }

    /// Returns the number of baselined (suppressed) violations.
    pub fn baselined_count(&self) -> usize {
        self.baselined.len()
    }

    /// Returns the number of net-new (failing) violations.
    pub fn net_new_count(&self) -> usize {
        self.net_new.len()
    }

    /// Returns the number of stale (prunable) violations.
    pub fn stale_count(&self) -> usize {
        self.stale.len()
    }

    /// Returns the total number of active codebase violations (`baselined + net_new`).
    pub fn total_active(&self) -> usize {
        self.baselined.len() + self.net_new.len()
    }

    /// Returns true if there is at least one net-new violation.
    pub fn has_net_new(&self) -> bool {
        !self.net_new.is_empty()
    }

    /// Returns true if there is at least one stale baseline entry.
    pub fn has_stale(&self) -> bool {
        !self.stale.is_empty()
    }

    /// Returns true if there are zero net-new violations (the check passes).
    pub fn is_clean(&self) -> bool {
        self.net_new.is_empty()
    }
}

impl fmt::Display for BaselineComparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Baseline comparison: {} baselined (suppressed), {} net-new (failing), {} stale",
            self.baselined.len(),
            self.net_new.len(),
            self.stale.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleSeverity;
    use crate::rules::violation::CycleViolation;

    #[test]
    fn test_distinct_cycles_with_same_first_edge_have_distinct_fingerprints() {
        let c1 = CycleViolation::new(
            vec![
                "src/a.ts".into(),
                "src/b.ts".into(),
                "src/c.ts".into(),
                "src/a.ts".into(),
            ],
            Vec::new(),
            RuleSeverity::Error,
            "cycle 1",
        );
        let c2 = CycleViolation::new(
            vec![
                "src/a.ts".into(),
                "src/b.ts".into(),
                "src/d.ts".into(),
                "src/a.ts".into(),
            ],
            Vec::new(),
            RuleSeverity::Error,
            "cycle 2",
        );

        let b1 = BaselineViolation::from_violation(&Violation::Cycle(c1));
        let b2 = BaselineViolation::from_violation(&Violation::Cycle(c2));
        assert_ne!(b1.fingerprint, b2.fingerprint);

        // Rotated representation of the same cycle should produce the same fingerprint
        let c1_rotated = CycleViolation::new(
            vec![
                "src/b.ts".into(),
                "src/c.ts".into(),
                "src/a.ts".into(),
                "src/b.ts".into(),
            ],
            Vec::new(),
            RuleSeverity::Error,
            "cycle 1 rotated",
        );
        let b1_rot = BaselineViolation::from_violation(&Violation::Cycle(c1_rotated));
        assert_eq!(b1.fingerprint, b1_rot.fingerprint);
    }
}
