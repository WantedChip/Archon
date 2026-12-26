//! Inline source code comment annotations and scoped pragma suppression engine.
//!
//! Provides parsing and filtering for:
//! - Single-line suppression directives (`// archon-ignore-line`, `# archon-ignore-line`)
//! - Next-line suppression directives (`// archon-ignore-next-line`, `# archon-ignore-next-line`)
//! - File-level suppression directives (`// archon-ignore-file`, `# archon-ignore-file`)
//! - Mandatory rationale/justification validation when `require_ignore_reason: true`
//! - High-performance $O(1)$ indexed suppression table with sub-millisecond filtering overhead.

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::rules::boundary::normalize_path;
use crate::rules::violation::{SuppressionViolation, Violation};
use crate::types::span::{Position, Span};

/// Directive target kind specifying which line(s) are suppressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectiveKind {
    /// Suppresses violations on the line containing the directive comment (`archon-ignore-line`).
    Line,
    /// Suppresses violations on the line immediately following the directive comment (`archon-ignore-next-line`).
    NextLine,
    /// Suppresses matching violations across the entire file (`archon-ignore-file`).
    File,
}

impl fmt::Display for DirectiveKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line => write!(f, "archon-ignore-line"),
            Self::NextLine => write!(f, "archon-ignore-next-line"),
            Self::File => write!(f, "archon-ignore-file"),
        }
    }
}

/// Target scope of a suppression directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionScope {
    /// Suppression applies to a specific 1-based source line.
    Line(usize),
    /// Suppression applies to all lines within the file.
    File,
}

/// A parsed source code architectural suppression directive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suppression {
    /// Normalized path of the source file where the directive was defined.
    pub file: String,
    /// 1-based line number where the directive comment appeared in source code.
    pub comment_line: usize,
    /// 1-based column number where the directive comment appeared in source code.
    pub comment_column: usize,
    /// The directive keyword used (e.g. "archon-ignore-line", "archon-ignore-next-line", "archon-ignore-file").
    pub directive: String,
    /// Directive kind (Line, NextLine, File).
    pub kind: DirectiveKind,
    /// Target suppression scope (specific line or entire file).
    pub scope: SuppressionScope,
    /// Target rule name or filter string (`None` means wildcard matching all rules).
    pub rule: Option<String>,
    /// Parsed rule names if comma-separated or multiple (empty if wildcard).
    pub rules: Vec<String>,
    /// Optional human-readable rationale or justification reason.
    pub justification: Option<String>,
}

impl Suppression {
    /// Creates a new `Suppression` record.
    pub fn new(
        file: impl Into<String>,
        comment_line: usize,
        directive: impl Into<String>,
        kind: DirectiveKind,
        scope: SuppressionScope,
    ) -> Self {
        let directive_str = directive.into();
        Self {
            file: normalize_path(&file.into()),
            comment_line,
            comment_column: 1,
            directive: directive_str,
            kind,
            scope,
            rule: None,
            rules: Vec::new(),
            justification: None,
        }
    }

    /// Attaches the 1-based comment column.
    pub fn with_column(mut self, column: usize) -> Self {
        self.comment_column = column;
        self
    }

    /// Attaches parsed rule names.
    pub fn with_rules(mut self, rules: Vec<String>) -> Self {
        if !rules.is_empty() {
            self.rule = Some(rules.join(", "));
        }
        self.rules = rules;
        self
    }

    /// Attaches an optional justification rationale.
    pub fn with_justification(mut self, justification: impl Into<String>) -> Self {
        self.justification = Some(justification.into());
        self
    }

    /// Returns true if this directive is a wildcard that suppresses all rules.
    pub fn is_wildcard(&self) -> bool {
        self.rules.is_empty()
            || self
                .rules
                .iter()
                .any(|r| r == "*" || r.eq_ignore_ascii_case("all"))
    }

    /// Returns the target 1-based line number if this suppression applies to a specific line.
    pub fn target_line(&self) -> Option<usize> {
        match self.scope {
            SuppressionScope::Line(line) => Some(line),
            SuppressionScope::File => None,
        }
    }

    /// Returns true if this suppression directive targets the entire file.
    pub fn is_file_level(&self) -> bool {
        self.scope == SuppressionScope::File
    }

    /// Checks whether this suppression directive matches the given architectural violation.
    pub fn matches(&self, violation: &Violation) -> bool {
        // Never suppress a suppression diagnostic itself
        if violation.as_suppression().is_some() {
            return false;
        }

        // File path check
        let file_matches = if let Violation::Cycle(c) = violation {
            normalize_path(violation.file_path()) == self.file
                || c.files.iter().any(|f| normalize_path(f) == self.file)
        } else {
            normalize_path(violation.file_path()) == self.file
        };

        if !file_matches {
            return false;
        }

        // Scope / line check
        match self.scope {
            SuppressionScope::File => {}
            SuppressionScope::Line(target_line) => match violation.line() {
                Some(line) => {
                    if let Violation::Cycle(c) = violation {
                        let step_match = c.steps.iter().any(|s| {
                            s.from_file
                                .as_deref()
                                .is_some_and(|f| normalize_path(f) == self.file)
                                && s.line == Some(target_line)
                        });
                        if !step_match && line != target_line {
                            return false;
                        }
                    } else if line != target_line {
                        return false;
                    }
                }
                None => return false,
            },
        }

        // Rule check
        self.matches_rule(violation)
    }

    /// Checks whether the rule filter in this directive matches the violation.
    pub fn matches_rule(&self, violation: &Violation) -> bool {
        if self.is_wildcard() {
            return true;
        }

        for rule in &self.rules {
            if rule_matches_target(rule, violation) {
                return true;
            }
        }

        false
    }
}

impl fmt::Display for Suppression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rule_desc = self.rule.as_deref().unwrap_or("*");
        let reason_desc = match &self.justification {
            Some(r) => format!(": {}", r),
            None => String::new(),
        };
        match self.scope {
            SuppressionScope::File => {
                write!(
                    f,
                    "{}: [file-level] {} [{}]{}",
                    self.file, self.directive, rule_desc, reason_desc
                )
            }
            SuppressionScope::Line(line) => {
                write!(
                    f,
                    "{}:{}: {} [{}]{}",
                    self.file, line, self.directive, rule_desc, reason_desc
                )
            }
        }
    }
}

/// Checks whether a rule filter string matches a given violation.
fn rule_matches_target(rule: &str, violation: &Violation) -> bool {
    let r = rule.trim();
    if r.is_empty() || r == "*" || r.eq_ignore_ascii_case("all") {
        return true;
    }

    // 1. Direct rule_name match on Violation
    if let Some(rn) = violation.rule_name() {
        if rn.eq_ignore_ascii_case(r) {
            return true;
        }
    }

    // 2. Specific violation variant matches
    match violation {
        Violation::Boundary(b) => {
            if let Some(ref rn) = b.rule_name {
                if rn.eq_ignore_ascii_case(r) {
                    return true;
                }
            }
            if r.eq_ignore_ascii_case("boundary")
                || r.eq_ignore_ascii_case("layer-boundary")
                || r.eq_ignore_ascii_case("boundary-violation")
                || r.eq_ignore_ascii_case("layer")
            {
                return true;
            }
            if b.from_layer.eq_ignore_ascii_case(r) || b.to_layer.eq_ignore_ascii_case(r) {
                return true;
            }
            let arrow = format!("{}->{}", b.from_layer, b.to_layer);
            let dash = format!("{}-to-{}", b.from_layer, b.to_layer);
            if arrow.eq_ignore_ascii_case(r) || dash.eq_ignore_ascii_case(r) {
                return true;
            }
        }
        Violation::PublicApi(p) => {
            if let Some(ref rn) = p.rule_name {
                if rn.eq_ignore_ascii_case(r) {
                    return true;
                }
            }
            if r.eq_ignore_ascii_case("public-api")
                || r.eq_ignore_ascii_case("public_api")
                || r.eq_ignore_ascii_case("publicapi")
                || r.eq_ignore_ascii_case("facade")
                || r.eq_ignore_ascii_case("visibility")
            {
                return true;
            }
            if p.from_package
                .as_deref()
                .is_some_and(|pkg| pkg.eq_ignore_ascii_case(r))
            {
                return true;
            }
            if p.to_package
                .as_deref()
                .is_some_and(|pkg| pkg.eq_ignore_ascii_case(r))
            {
                return true;
            }
        }
        Violation::Suppression(_) => {
            if r.eq_ignore_ascii_case("suppression") {
                return true;
            }
        }
        Violation::Cycle(c) => {
            if r.eq_ignore_ascii_case("cycle")
                || r.eq_ignore_ascii_case("cycles")
                || r.eq_ignore_ascii_case("circular")
                || r.eq_ignore_ascii_case("circular-dependency")
                || r.eq_ignore_ascii_case("circular_dependency")
            {
                return true;
            }
            if c.files.iter().any(|f| f.eq_ignore_ascii_case(r)) {
                return true;
            }
            if c.cycle.iter().any(|node| node.eq_ignore_ascii_case(r)) {
                return true;
            }
        }
    }

    false
}

/// Helper parsing comma-separated rule lists.
fn parse_rule_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(|r| {
            r.trim()
                .trim_matches(|c| c == '[' || c == ']' || c == '(' || c == ')')
                .trim()
        })
        .filter(|r| !r.is_empty() && *r != "*" && !r.eq_ignore_ascii_case("all"))
        .map(|r| r.to_string())
        .collect()
}

/// Parses the directive payload following the directive keyword into rule filters and an optional justification.
///
/// Supports:
/// - Colon delimiter: `[rule]: [justification]` or `: [justification]`
/// - Double-dash delimiter: `[rule] -- [justification]` or `-- [justification]`
/// - Whitespace delimiter: `[rule] [justification]` or `* [justification]`
/// - Naked rule without justification: `[rule]`
fn parse_directive_payload(payload: &str) -> (Vec<String>, Option<String>) {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return (Vec::new(), None);
    }

    // Case 1: Starts with colon (e.g. ": reason" or ":reason")
    if let Some(rest) = trimmed.strip_prefix(':') {
        let reason = rest.trim();
        let just = if reason.is_empty() {
            None
        } else {
            Some(reason.to_string())
        };
        return (Vec::new(), just);
    }

    // Case 2: Starts with double dash (e.g. "-- reason")
    if let Some(rest) = trimmed.strip_prefix("--") {
        let reason = rest.trim();
        let just = if reason.is_empty() {
            None
        } else {
            Some(reason.to_string())
        };
        return (Vec::new(), just);
    }

    // Case 3: Contains colon delimiter in the rule token/list (e.g. "rule: reason",
    // "rule1, rule2: reason", or "*: reason"), ignoring colons inside URLs or justification text.
    if let Some((rule_str, reason_str)) = trimmed.split_once(':') {
        let is_rule_header = rule_str
            .split(',')
            .all(|part| !part.trim().chars().any(char::is_whitespace));
        if is_rule_header {
            let rules = parse_rule_list(rule_str);
            let reason = reason_str.trim();
            let just = if reason.is_empty() {
                None
            } else {
                Some(reason.to_string())
            };
            return (rules, just);
        }
    }

    // Case 4: Contains double dash delimiter (e.g. "rule -- reason" or "* -- reason")
    if let Some((rule_str, reason_str)) = trimmed.split_once("--") {
        let rules = parse_rule_list(rule_str);
        let reason = reason_str.trim();
        let just = if reason.is_empty() {
            None
        } else {
            Some(reason.to_string())
        };
        return (rules, just);
    }

    // Case 5: Whitespace delimiter (e.g. "rule reason" or "* reason")
    if let Some((first_token, rest)) = trimmed.split_once(char::is_whitespace) {
        let first_token = first_token.trim();
        let rest = rest.trim();
        if first_token == "*" || first_token.eq_ignore_ascii_case("all") {
            let just = if rest.is_empty() {
                None
            } else {
                Some(rest.to_string())
            };
            return (Vec::new(), just);
        } else {
            let rules = parse_rule_list(first_token);
            let just = if rest.is_empty() {
                None
            } else {
                Some(rest.to_string())
            };
            return (rules, just);
        }
    }

    // Case 6: Single token without reason (e.g. "rule" or "*")
    let rules = parse_rule_list(trimmed);
    (rules, None)
}

/// Candidate directive keywords ordered by specificity (longer prefixes first).
const DIRECTIVE_CANDIDATES: &[(&str, DirectiveKind)] = &[
    ("archon-ignore-next-line", DirectiveKind::NextLine),
    ("archon_ignore_next_line", DirectiveKind::NextLine),
    ("archon-ignore-file", DirectiveKind::File),
    ("archon_ignore_file", DirectiveKind::File),
    ("archon-ignore-line", DirectiveKind::Line),
    ("archon_ignore_line", DirectiveKind::Line),
    ("archon-ignore", DirectiveKind::Line),
    ("archon_ignore", DirectiveKind::Line),
];

/// Returns the byte index of the first comment start (`//`, `#`, or `/*`) outside quoted strings.
fn comment_start_outside_strings(line: &str) -> Option<usize> {
    let mut in_quote: Option<char> = None;
    let mut escaped = false;
    let mut chars = line.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        if let Some(q) = in_quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                in_quote = None;
            }
            continue;
        }

        match ch {
            '"' | '\'' | '`' => {
                in_quote = Some(ch);
            }
            '#' => return Some(idx),
            '/' => {
                if let Some(&(_, next_ch)) = chars.peek() {
                    if next_ch == '/' || next_ch == '*' {
                        return Some(idx);
                    }
                }
            }
            _ => {}
        }
    }

    None
}

/// Scans a source line for an Archon suppression directive comment.
///
/// Ignores comment markers that appear inside quoted string literals.
/// Returns `(token_start_idx, keyword, kind, remainder_after_keyword)` if found.
fn find_directive(line: &str) -> Option<(usize, &str, DirectiveKind, &str)> {
    let comment_start = comment_start_outside_strings(line)?;
    let comment_slice = &line[comment_start..];
    for &(keyword, kind) in DIRECTIVE_CANDIDATES {
        if let Some(rel_pos) = comment_slice.find(keyword) {
            let pos = comment_start + rel_pos;
            let remainder = &line[pos + keyword.len()..];
            return Some((pos, keyword, kind, remainder));
        }
    }
    None
}

/// High-performance suppression table caching file-level and line-level suppression directives.
///
/// Offers $O(1)$ fast indexing by file path and line number, ensuring sub-millisecond filtering overhead
/// during large repository rule evaluation passes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuppressionTable {
    /// Whether suppression directives strictly require an explicit justification reason.
    pub require_ignore_reason: bool,
    /// Flat list of all registered suppression directives.
    suppressions: Vec<Suppression>,
    /// Any suppression violations produced during parsing (e.g. missing justification).
    suppression_violations: Vec<SuppressionViolation>,
    /// Fast index: file-level suppressions by normalized file path.
    file_suppressions: HashMap<String, Vec<Suppression>>,
    /// Fast index: line-level suppressions by (normalized file path, target line).
    line_suppressions: HashMap<(String, usize), Vec<Suppression>>,
}

impl SuppressionTable {
    /// Creates a new, empty `SuppressionTable`.
    pub fn new(require_ignore_reason: bool) -> Self {
        Self {
            require_ignore_reason,
            suppressions: Vec::new(),
            suppression_violations: Vec::new(),
            file_suppressions: HashMap::new(),
            line_suppressions: HashMap::new(),
        }
    }

    /// Parses all suppression comments from the given source file contents and registers them into the table.
    ///
    /// Validates mandatory justification requirements if `require_ignore_reason: true` is configured.
    pub fn parse_file(&mut self, file: &str, content: &str) {
        let norm_file = normalize_path(file);
        for (idx, line) in content.lines().enumerate() {
            let line_num = idx + 1;
            if let Some((pos, keyword, kind, remainder)) = find_directive(line) {
                let prefix = &line[..pos];
                let comment_col = if let Some(c_idx) = prefix.rfind("//") {
                    c_idx + 1
                } else if let Some(c_idx) = prefix.rfind("/*") {
                    c_idx + 1
                } else if let Some(c_idx) = prefix.rfind('#') {
                    c_idx + 1
                } else {
                    pos + 1
                };

                // Strip trailing block comment close `*/`
                let clean_payload = remainder.trim_end();
                let clean_payload = clean_payload
                    .strip_suffix("*/")
                    .unwrap_or(clean_payload)
                    .trim();

                let (rules, justification) = parse_directive_payload(clean_payload);

                let scope = match kind {
                    DirectiveKind::Line => SuppressionScope::Line(line_num),
                    DirectiveKind::NextLine => SuppressionScope::Line(line_num + 1),
                    DirectiveKind::File => SuppressionScope::File,
                };

                let has_justification = justification
                    .as_deref()
                    .map(|j| !j.trim().is_empty())
                    .unwrap_or(false);

                if self.require_ignore_reason && !has_justification {
                    let violation = SuppressionViolation::new(
                        &norm_file,
                        line_num,
                        keyword,
                        format!(
                            "Suppression directive '{}' requires an explicit justification reason, but none was provided",
                            keyword
                        ),
                    )
                    .with_column(comment_col)
                    .with_span(Span::new(
                        Position::new(line_num, comment_col, 0),
                        Position::new(line_num, comment_col + keyword.len(), 0),
                    ));
                    self.suppression_violations.push(violation);
                }

                let suppression = Suppression {
                    file: norm_file.clone(),
                    comment_line: line_num,
                    comment_column: comment_col,
                    directive: keyword.to_string(),
                    kind,
                    scope,
                    rule: if rules.is_empty() {
                        None
                    } else {
                        Some(rules.join(", "))
                    },
                    rules,
                    justification,
                };

                self.add_suppression(suppression);
            }
        }
    }

    /// Adds a single parsed `Suppression` directive to the table and its fast indexes.
    pub fn add_suppression(&mut self, suppression: Suppression) {
        let norm_file = normalize_path(&suppression.file);
        match suppression.scope {
            SuppressionScope::File => {
                self.file_suppressions
                    .entry(norm_file)
                    .or_default()
                    .push(suppression.clone());
            }
            SuppressionScope::Line(target_line) => {
                self.line_suppressions
                    .entry((norm_file, target_line))
                    .or_default()
                    .push(suppression.clone());
            }
        }
        self.suppressions.push(suppression);
    }

    /// Adds a `SuppressionViolation` to the table.
    pub fn add_suppression_violation(&mut self, violation: SuppressionViolation) {
        self.suppression_violations.push(violation);
    }

    /// Merges another `SuppressionTable` into this one.
    pub fn merge(&mut self, other: SuppressionTable) {
        for s in other.suppressions {
            self.add_suppression(s);
        }
        for sv in other.suppression_violations {
            self.suppression_violations.push(sv);
        }
    }

    /// Removes all suppression directives and suppression violations for the specified file path.
    pub fn remove_file(&mut self, file: &str) {
        let norm_file = normalize_path(file);
        self.file_suppressions.remove(&norm_file);
        self.line_suppressions.retain(|(f, _), _| f != &norm_file);
        self.suppressions.retain(|s| s.file != norm_file);
        self.suppression_violations
            .retain(|sv| sv.file != norm_file);
    }

    /// Clears all suppressions, fast indexes, and recorded suppression violations.
    pub fn clear(&mut self) {
        self.suppressions.clear();
        self.suppression_violations.clear();
        self.file_suppressions.clear();
        self.line_suppressions.clear();
    }

    /// Checks whether an architectural violation is suppressed by any active directive.
    pub fn is_suppressed(&self, violation: &Violation) -> bool {
        // Never suppress a suppression diagnostic itself
        if violation.as_suppression().is_some() {
            return false;
        }

        if let Violation::Cycle(c) = violation {
            let mut candidate_files: Vec<String> = Vec::with_capacity(c.files.len() + 1);
            let primary = normalize_path(violation.file_path());
            candidate_files.push(primary.clone());
            for f in &c.files {
                let nf = normalize_path(f);
                if !candidate_files.contains(&nf) {
                    candidate_files.push(nf);
                }
            }

            // 1. File-level suppressions on any participating file
            for nf in &candidate_files {
                if let Some(file_supps) = self.file_suppressions.get(nf) {
                    for s in file_supps {
                        if s.matches_rule(violation) {
                            return true;
                        }
                    }
                }
            }

            // 2. Line-level suppressions on any participating cycle step or primary location
            for step in &c.steps {
                if let (Some(ref step_file), Some(step_line)) = (&step.from_file, step.line) {
                    let nf = normalize_path(step_file);
                    if let Some(line_supps) = self.line_suppressions.get(&(nf, step_line)) {
                        for s in line_supps {
                            if s.matches_rule(violation) {
                                return true;
                            }
                        }
                    }
                }
            }
            if let Some(line) = violation.line() {
                if let Some(line_supps) = self.line_suppressions.get(&(primary, line)) {
                    for s in line_supps {
                        if s.matches_rule(violation) {
                            return true;
                        }
                    }
                }
            }

            return false;
        }

        let norm_file = normalize_path(violation.file_path());

        // 1. Fast check: file-level suppressions
        if let Some(file_supps) = self.file_suppressions.get(&norm_file) {
            for s in file_supps {
                if s.matches_rule(violation) {
                    return true;
                }
            }
        }

        // 2. Fast check: line-level suppressions
        if let Some(line) = violation.line() {
            if let Some(line_supps) = self.line_suppressions.get(&(norm_file, line)) {
                for s in line_supps {
                    if s.matches_rule(violation) {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Partitions a vector of violations into `(active_violations, suppressed_violations)`.
    ///
    /// Any suppression violations (e.g. missing justification) are included in `active_violations`.
    pub fn partition(&self, violations: Vec<Violation>) -> (Vec<Violation>, Vec<Violation>) {
        let mut active = Vec::with_capacity(violations.len());
        let mut suppressed = Vec::new();

        for v in violations {
            if self.is_suppressed(&v) {
                suppressed.push(v);
            } else {
                active.push(v);
            }
        }

        // Append any suppression violations (e.g. missing justification) to active diagnostics
        for sv in &self.suppression_violations {
            let wrapped = Violation::from(sv.clone());
            if !active.contains(&wrapped) {
                active.push(wrapped);
            }
        }

        (active, suppressed)
    }

    /// Filters a vector of violations, returning only active (unsuppressed) violations and suppression diagnostics.
    pub fn filter(&self, violations: Vec<Violation>) -> Vec<Violation> {
        let (active, _) = self.partition(violations);
        active
    }

    /// Returns a shared slice of all registered `Suppression` directives.
    pub fn suppressions(&self) -> &[Suppression] {
        &self.suppressions
    }

    /// Returns a shared slice of all recorded `SuppressionViolation` diagnostics.
    pub fn suppression_violations(&self) -> &[SuppressionViolation] {
        &self.suppression_violations
    }

    /// Returns the total count of registered suppression directives.
    pub fn len(&self) -> usize {
        self.suppressions.len()
    }

    /// Returns true if no suppression directives are registered.
    pub fn is_empty(&self) -> bool {
        self.suppressions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleSeverity;
    use crate::rules::violation::BoundaryViolation;

    #[test]
    fn test_payload_parsing_variations() {
        // Colon delimiter
        let (rules, reason) = parse_directive_payload("boundary: allowed exception");
        assert_eq!(rules, vec!["boundary"]);
        assert_eq!(reason.as_deref(), Some("allowed exception"));

        let (rules, reason) = parse_directive_payload(": reason only");
        assert!(rules.is_empty());
        assert_eq!(reason.as_deref(), Some("reason only"));

        let (rules, reason) = parse_directive_payload("*: reason for all");
        assert!(rules.is_empty());
        assert_eq!(reason.as_deref(), Some("reason for all"));

        // Double dash delimiter
        let (rules, reason) = parse_directive_payload("boundary -- legacy code");
        assert_eq!(rules, vec!["boundary"]);
        assert_eq!(reason.as_deref(), Some("legacy code"));

        let (rules, reason) = parse_directive_payload("-- legacy code without rule");
        assert!(rules.is_empty());
        assert_eq!(reason.as_deref(), Some("legacy code without rule"));

        // Whitespace delimiter
        let (rules, reason) = parse_directive_payload("boundary whitespace justification");
        assert_eq!(rules, vec!["boundary"]);
        assert_eq!(reason.as_deref(), Some("whitespace justification"));

        let (rules, reason) = parse_directive_payload("* wildcard reason");
        assert!(rules.is_empty());
        assert_eq!(reason.as_deref(), Some("wildcard reason"));

        // Naked rule
        let (rules, reason) = parse_directive_payload("boundary");
        assert_eq!(rules, vec!["boundary"]);
        assert_eq!(reason, None);

        // Multiple comma-separated rules
        let (rules, reason) = parse_directive_payload("boundary, public-api: dual rule exception");
        assert_eq!(rules, vec!["boundary", "public-api"]);
        assert_eq!(reason.as_deref(), Some("dual rule exception"));

        // Empty
        let (rules, reason) = parse_directive_payload("");
        assert!(rules.is_empty());
        assert_eq!(reason, None);
    }

    #[test]
    fn test_suppression_table_line_and_next_line() {
        let mut table = SuppressionTable::new(false);
        let src = r#"
import { bad1 } from './bad'; // archon-ignore-line boundary: line 2 exception
// archon-ignore-line boundary: standalone line 3 must NOT suppress line 4
import { bad2 } from './bad';
// archon-ignore-next-line: line 6 exception
import { bad3 } from './bad';
import { bad4 } from './bad';
"#;
        table.parse_file("src/test.ts", src);
        assert_eq!(table.len(), 3);

        let v2: Violation = BoundaryViolation::new(
            "app",
            "infra",
            "src/test.ts",
            RuleSeverity::Error,
            "disallowed",
        )
        .with_coordinates(2, 1)
        .into();

        let v4: Violation = BoundaryViolation::new(
            "app",
            "infra",
            "src/test.ts",
            RuleSeverity::Error,
            "disallowed",
        )
        .with_coordinates(4, 1)
        .into();

        let v6: Violation = BoundaryViolation::new(
            "app",
            "infra",
            "src/test.ts",
            RuleSeverity::Error,
            "disallowed",
        )
        .with_coordinates(6, 1)
        .into();

        let v7: Violation = BoundaryViolation::new(
            "app",
            "infra",
            "src/test.ts",
            RuleSeverity::Error,
            "disallowed",
        )
        .with_coordinates(7, 1)
        .into();

        assert!(table.is_suppressed(&v2));
        assert!(!table.is_suppressed(&v4));
        assert!(table.is_suppressed(&v6));
        assert!(!table.is_suppressed(&v7));
    }

    #[test]
    fn test_suppression_table_file_level() {
        let mut table = SuppressionTable::new(false);
        let src = r#"// archon-ignore-file boundary: legacy module
import { a } from './bad';
import { b } from './bad';
"#;
        table.parse_file("src/legacy.ts", src);
        assert_eq!(table.len(), 1);

        let v10: Violation = BoundaryViolation::new(
            "app",
            "infra",
            "src/legacy.ts",
            RuleSeverity::Error,
            "disallowed",
        )
        .with_coordinates(10, 1)
        .into();

        let other_file: Violation = BoundaryViolation::new(
            "app",
            "infra",
            "src/other.ts",
            RuleSeverity::Error,
            "disallowed",
        )
        .with_coordinates(10, 1)
        .into();

        assert!(table.is_suppressed(&v10));
        assert!(!table.is_suppressed(&other_file));
    }

    #[test]
    fn test_suppression_table_mandatory_reason() {
        let mut table = SuppressionTable::new(true);
        let src = r#"
// archon-ignore-line
import { a } from './bad';
// archon-ignore-next-line: valid reason provided
import { b } from './bad';
"#;
        table.parse_file("src/test.ts", src);
        assert_eq!(table.suppression_violations().len(), 1);
        assert_eq!(table.suppression_violations()[0].line, 2);
        assert!(table.suppression_violations()[0]
            .message
            .contains("requires an explicit justification"));
    }

    #[test]
    fn test_comment_markers_in_strings_and_urls_in_justification() {
        // String literal containing comment markers must not trigger directive detection
        assert!(find_directive(r#"const s = "// archon-ignore-line";"#).is_none());
        assert!(find_directive(r#"const s = '/* archon-ignore-file */';"#).is_none());
        assert!(find_directive(r##"const s = "# archon-ignore-line";"##).is_none());
        // Escaped quote inside string must stay inside string
        assert!(find_directive(r#"const s = "a \" // archon-ignore-line";"#).is_none());
        // Real trailing comment after string containing comment marker must still work
        assert!(
            find_directive(r#"const s = "a // fake"; // archon-ignore-line boundary"#).is_some()
        );

        // URL colon in justification must not be treated as rule delimiter
        let (rules, reason) = parse_directive_payload("boundary see https://example.com");
        assert_eq!(rules, vec!["boundary"]);
        assert_eq!(reason.as_deref(), Some("see https://example.com"));

        let (rules, reason) = parse_directive_payload("* see https://example.com/docs");
        assert!(rules.is_empty());
        assert_eq!(reason.as_deref(), Some("see https://example.com/docs"));
    }

    #[test]
    fn test_remove_file_clears_only_target_file() {
        let mut table = SuppressionTable::new(true);
        table.parse_file(
            "src/a.ts",
            "// archon-ignore-file boundary: legacy\nimport x from './x'; // archon-ignore-line\n",
        );
        table.parse_file("src/b.ts", "// archon-ignore-file boundary: keep\n");
        assert_eq!(table.suppression_violations().len(), 1);
        table.remove_file("src/a.ts");
        assert_eq!(table.len(), 1);
        assert_eq!(table.suppressions()[0].file, "src/b.ts");
        assert!(table.suppression_violations().is_empty());
    }

    #[test]
    fn test_cycle_suppression_matches_participating_files_and_steps() {
        use crate::graph::CycleStep;
        use crate::rules::violation::CycleViolation;
        use crate::types::relation::DependencyKind;

        let mut table = SuppressionTable::new(false);
        table.parse_file("src/b.ts", "// archon-ignore-file cycle: approved cycle\n");

        let cycle = CycleViolation::new(
            vec!["src/a.ts".into(), "src/b.ts".into(), "src/a.ts".into()],
            vec![
                CycleStep {
                    from: "src/a.ts".into(),
                    to: "src/b.ts".into(),
                    from_file: Some("src/a.ts".into()),
                    to_file: Some("src/b.ts".into()),
                    kind: DependencyKind::RuntimeImport,
                    weight: 1,
                    span: None,
                    line: Some(1),
                    column: Some(1),
                },
                CycleStep {
                    from: "src/b.ts".into(),
                    to: "src/a.ts".into(),
                    from_file: Some("src/b.ts".into()),
                    to_file: Some("src/a.ts".into()),
                    kind: DependencyKind::RuntimeImport,
                    weight: 1,
                    span: None,
                    line: Some(5),
                    column: Some(1),
                },
            ],
            RuleSeverity::Error,
            "cycle",
        );
        assert!(table.is_suppressed(&Violation::Cycle(cycle.clone())));

        let mut line_table = SuppressionTable::new(false);
        line_table.parse_file(
            "src/b.ts",
            "\n\n\n\nimport { a } from './a'; // archon-ignore-line cycle: step 2\n",
        );
        assert!(line_table.is_suppressed(&Violation::Cycle(cycle)));
    }
}
