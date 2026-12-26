//! GitHub Pull Request markdown comment and workflow annotation formatter.
//!
//! Generates authoritative GitHub PR comments with:
//! - Visual status badges and execution telemetry (files scanned, duration, rules evaluated).
//! - Active violation summaries (errors, warnings).
//! - Collapsible `<details><summary>` diagnostic cards with rule names, coordinates, source snippets, squiggles, and remediation guidance.
//! - Mermaid.js architecture diagrams (`flowchart TD` / `LR`) depicting boundary violations and circular dependency loops.
//! - Downstream blast-radius reachability diagrams when impact analysis is active.
//! - GitHub Actions Workflow Command annotations (`::error file={file},line={line},col={col}::{message}`).

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use archon_core::config::RuleSeverity;
use archon_core::rules::Violation;
use archon_core::types::ImpactReport;

use super::{clamp_to_char_boundary, visual_indent_width, ReportContext, ReportFormatter};

/// Formatter generating GitHub PR markdown comments and workflow command annotations.
#[derive(Debug, Clone, Default)]
pub struct GithubPrFormatter {
    /// Optional blast-radius impact report to visualize.
    impact: Option<ImpactReport>,
}

impl GithubPrFormatter {
    /// Creates a new `GithubPrFormatter`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches an impact report for rendering blast-radius reachability diagrams.
    pub fn with_impact(mut self, impact: ImpactReport) -> Self {
        self.impact = Some(impact);
        self
    }
}

impl ReportFormatter for GithubPrFormatter {
    fn format_report(&self, context: &ReportContext<'_>) -> anyhow::Result<String> {
        let mut out = String::with_capacity(4096);

        let duration_str = format_duration(context.duration);
        let errors = context.summary.errors;
        let warnings = context.summary.warnings;
        let total_violations = context.violations.len();

        let has_failures = if context.strict {
            errors > 0 || warnings > 0
        } else {
            errors > 0
        };

        // 1. Header & Status Block
        out.push_str("## 🛡️ Archon Architecture Report\n\n");

        if has_failures {
            if context.strict && errors == 0 && warnings > 0 {
                out.push_str(&format!(
                    "> **Status:** ❌ **Failed (Strict Mode)** — {warnings} architectural warning(s) detected.\n\n"
                ));
            } else {
                out.push_str(&format!(
                    "> **Status:** ❌ **Failed** — {total_violations} architectural violation(s) detected ({errors} error(s), {warnings} warning(s)).\n\n"
                ));
            }
        } else if warnings > 0 {
            out.push_str(&format!(
                "> **Status:** ⚠️ **Warning** — {warnings} architectural warning(s) detected.\n\n"
            ));
        } else {
            out.push_str("> **Status:** ✅ **Passed** — No architectural violations detected.\n\n");
        }

        // Telemetry Summary Table
        out.push_str("| Files Scanned | Duration | Rules Evaluated | Errors | Warnings |\n");
        out.push_str("| :---: | :---: | :---: | :---: | :---: |\n");
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n\n",
            context.files_scanned, duration_str, context.rules_count, errors, warnings
        ));

        // Baseline information if present
        if let Some(base) = context.baseline_status {
            let safe_path = base
                .baseline_path
                .replace('`', "\\`")
                .replace(['\r', '\n'], " ");
            out.push_str(&format!(
                "> ℹ️ **Baseline:** {} legacy violation(s) suppressed via `{}` ({} stale).\n\n",
                base.baselined_count, safe_path, base.stale_count
            ));
        }

        // 2. Body: Clean run or Violations
        if context.violations.is_empty() {
            out.push_str(
                "All architectural layer boundaries, public APIs, and circular dependency checks passed cleanly.\n\n",
            );
        } else {
            // Overview Table
            out.push_str("### 🚨 Violations Summary\n\n");
            out.push_str("| Severity | Rule | Location | Description |\n");
            out.push_str("| :--- | :--- | :--- | :--- |\n");

            for v in context.violations {
                let sev_icon = match v.severity() {
                    RuleSeverity::Error => "❌ Error",
                    RuleSeverity::Warn => "⚠️ Warning",
                    RuleSeverity::Info => "ℹ️ Info",
                    RuleSeverity::Off => "Off",
                };

                let rule_str = v.rule_name().unwrap_or("general");
                let rel_file = normalize_file_path(v.file_path(), Some(&context.root));
                let loc_str = match (v.line(), v.column()) {
                    (Some(l), Some(c)) => format!("{rel_file}:{l}:{c}"),
                    (Some(l), None) => format!("{rel_file}:{l}"),
                    _ => rel_file,
                };

                let clean_rule = escape_markdown_table_cell(rule_str);
                let clean_loc = escape_markdown_table_cell(&loc_str);
                let clean_msg = escape_markdown_table_cell(v.message());
                out.push_str(&format!(
                    "| {sev_icon} | `{clean_rule}` | `{clean_loc}` | {clean_msg} |\n"
                ));
            }
            out.push('\n');

            // Detailed Diagnostics with Collapsible Details
            out.push_str("### 🔍 Detailed Diagnostics\n\n");

            for v in context.violations {
                let icon = match v.severity() {
                    RuleSeverity::Error => "❌",
                    RuleSeverity::Warn => "⚠️",
                    RuleSeverity::Info => "ℹ️",
                    RuleSeverity::Off => "⚪",
                };

                let rule_str = v.rule_name().unwrap_or("general");
                let rel_file = normalize_file_path(v.file_path(), Some(&context.root));
                let loc_str = match (v.line(), v.column()) {
                    (Some(l), Some(c)) => format!("{rel_file}:{l}:{c}"),
                    (Some(l), None) => format!("{rel_file}:{l}"),
                    _ => rel_file.clone(),
                };

                let summary_title = escape_html(&format!("{icon} [{rule_str}] {loc_str}"));
                let clean_msg = escape_html(v.message());

                out.push_str("<details>\n");
                out.push_str(&format!(
                    "<summary><b>{summary_title}</b> — {clean_msg}</summary>\n\n"
                ));

                out.push_str(&format!("- **Rule:** `{}`\n", escape_html(rule_str)));
                out.push_str(&format!("- **File:** `{}`\n", escape_html(&rel_file)));
                if let Some(l) = v.line() {
                    if let Some(c) = v.column() {
                        out.push_str(&format!("- **Location:** Line {l}, Column {c}\n"));
                    } else {
                        out.push_str(&format!("- **Location:** Line {l}\n"));
                    }
                }
                out.push_str(&format!("- **Severity:** `{}`\n", v.severity()));
                out.push_str(&format!("- **Message:** {}\n", escape_html(v.message())));

                // Source snippet and squiggles if available
                if let Some(line_num) = v.line() {
                    if let Some(snippet_line) =
                        read_source_line(&context.root, v.file_path(), line_num)
                    {
                        let lang = detect_language(v.file_path());
                        let col_0 = v.column().unwrap_or(1).saturating_sub(1);
                        let indent = " ".repeat(visual_indent_width(&snippet_line, col_0));
                        let width = compute_squiggle_width(v, &snippet_line, col_0);
                        let squiggles = "^".repeat(width.max(1));
                        let snippet_body =
                            format!("{line_num:>4} │ {snippet_line}\n     │ {indent}{squiggles}\n");
                        let fence = markdown_fence_for(&snippet_body);

                        out.push('\n');
                        out.push_str(&fence);
                        out.push_str(lang);
                        out.push('\n');
                        out.push_str(&snippet_body);
                        out.push_str(&fence);
                        out.push('\n');
                    }
                }

                // If cycle steps are available, print detailed path
                if let Violation::Cycle(c) = v {
                    if !c.steps.is_empty() {
                        out.push_str("\n**Cycle Path:**\n");
                        for (idx, step) in c.steps.iter().enumerate() {
                            let from = escape_html(step.from_file.as_deref().unwrap_or("unknown"));
                            let to = escape_html(step.to_file.as_deref().unwrap_or("unknown"));
                            let arrow = if step.kind.is_type_only() {
                                "⇢ (type-only)"
                            } else {
                                "➔"
                            };
                            out.push_str(&format!("{}. `{from}` {arrow} `{to}`\n", idx + 1));
                        }
                    }
                    if let Some(ref bp) = c.break_point {
                        out.push_str(&format!(
                            "\n**Suggested Break Point:** Decouple `{}` ➔ `{}` ({})\n",
                            escape_html(&bp.from),
                            escape_html(&bp.to),
                            escape_html(&bp.reason)
                        ));
                    }
                }

                let remediation = escape_html_tags(&remediation_guidance(v));
                out.push_str(&format!("\n> **💡 Remediation:** {remediation}\n\n"));
                out.push_str("</details>\n\n");
            }

            // 3. Architecture Mermaid Diagram for violations
            let mermaid_diag = render_violations_mermaid(context.violations, Some(&context.root));
            if !mermaid_diag.is_empty() {
                let fence = markdown_fence_for(&mermaid_diag);
                out.push_str("### 🗺️ Architecture Dependency Diagram\n\n");
                out.push_str(&fence);
                out.push_str("mermaid\n");
                out.push_str(&mermaid_diag);
                out.push_str(&fence);
                out.push_str("\n\n");
            }
        }

        // 4. Blast-Radius Downstream Impact Analysis (if active)
        let active_impact = context.impact.or(self.impact.as_ref());
        if let Some(impact) = active_impact {
            out.push_str("### 💥 Blast Radius Impact Analysis\n\n");
            out.push_str(&format!("- **Target Symbol:** `{}`\n", impact.target));
            out.push_str(&format!(
                "- **Direct Consumers:** {}\n",
                impact.direct_consumers.len()
            ));
            out.push_str(&format!(
                "- **Transitive Impact:** {} consumers\n",
                impact.transitive_consumers.len()
            ));
            out.push_str(&format!(
                "- **Affected Files:** {} ({:.1}% of codebase)\n\n",
                impact.affected_files.len(),
                impact.statistics.percentage_of_repo_impacted
            ));

            let impact_mermaid = render_impact_mermaid(impact);
            if !impact_mermaid.is_empty() {
                let fence = markdown_fence_for(&impact_mermaid);
                out.push_str(&fence);
                out.push_str("mermaid\n");
                out.push_str(&impact_mermaid);
                out.push_str(&fence);
                out.push_str("\n\n");
            }
        }

        // 5. Footer
        out.push_str("---\n");
        out.push_str(&format!(
            "*Generated by [Archon Architecture Sentinel](https://github.com/WantedChip/archon) • Evaluated {} rule(s) in {}*\n",
            context.rules_count, duration_str
        ));

        Ok(out)
    }
}

/// Formats a single violation into a GitHub Actions workflow command annotation:
/// `::error file={file},line={line},col={col}::{message}` or `::warning ...`
pub fn format_workflow_annotation(violation: &Violation, root: Option<&Path>) -> String {
    let command = match violation.severity() {
        RuleSeverity::Error => "error",
        RuleSeverity::Warn => "warning",
        RuleSeverity::Info => "notice",
        RuleSeverity::Off => return String::new(),
    };

    let raw_file = violation.file_path();
    let file = normalize_file_path(raw_file, root);

    let mut params = Vec::with_capacity(3);
    params.push(format!("file={}", escape_workflow_property(&file)));

    if let Some(line) = violation.line() {
        params.push(format!("line={line}"));
    }
    if let Some(col) = violation.column() {
        params.push(format!("col={col}"));
    }

    let params_str = params.join(",");
    let message = escape_workflow_message(violation.message());

    format!("::{command} {params_str}::{message}")
}

/// Formats a list of violations into GitHub Actions workflow command annotations,
/// with one annotation per line.
pub fn format_workflow_annotations(violations: &[Violation], root: Option<&Path>) -> String {
    let mut out = String::new();
    for v in violations {
        let ann = format_workflow_annotation(v, root);
        if !ann.is_empty() {
            out.push_str(&ann);
            out.push('\n');
        }
    }
    out
}

/// Renders a Mermaid.js flowchart markdown diagram representing architectural boundary leaks
/// or circular dependency loops.
pub fn render_violations_mermaid(violations: &[Violation], root: Option<&Path>) -> String {
    if violations.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(2048);
    out.push_str("flowchart TD\n");

    let mut node_map: BTreeMap<String, String> = BTreeMap::new();
    let mut get_or_create_node = |file_path: &str| -> String {
        let rel = normalize_file_path(file_path, root);
        let count = node_map.len();
        node_map
            .entry(rel)
            .or_insert_with(|| format!("n{count}"))
            .clone()
    };

    // Group boundary violations by layer
    let mut layer_files: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    let mut edges: Vec<(String, String, String, bool)> = Vec::new();
    let mut cycle_subgraphs: Vec<(String, Vec<(String, String)>)> = Vec::new();

    for (v_idx, violation) in violations.iter().enumerate().take(25) {
        match violation {
            Violation::Boundary(b) => {
                let from_node = get_or_create_node(&b.from_file);
                layer_files
                    .entry(b.from_layer.clone())
                    .or_default()
                    .insert(from_node.clone());

                let to_node = if let Some(ref tf) = b.to_file {
                    let to_n = get_or_create_node(tf);
                    layer_files
                        .entry(b.to_layer.clone())
                        .or_default()
                        .insert(to_n.clone());
                    to_n
                } else {
                    let to_layer_n = format!("layer_node_{}", sanitize_id(&b.to_layer));
                    layer_files
                        .entry(b.to_layer.clone())
                        .or_default()
                        .insert(to_layer_n.clone());
                    to_layer_n
                };

                let label = "❌ illegal import";
                edges.push((from_node, to_node, label.to_string(), true));
            }
            Violation::Cycle(c) => {
                let cycle_name = format!("Cycle {}", v_idx + 1);
                let mut cycle_edges = Vec::new();
                for step in &c.steps {
                    let from = step.from_file.as_deref().unwrap_or("unknown");
                    let to = step.to_file.as_deref().unwrap_or("unknown");
                    let fn_id = get_or_create_node(from);
                    let tn_id = get_or_create_node(to);
                    cycle_edges.push((fn_id, tn_id));
                }
                cycle_subgraphs.push((cycle_name, cycle_edges));
            }
            Violation::PublicApi(p) => {
                let from_node = get_or_create_node(&p.from_file);
                let to_node = if let Some(ref tf) = p.to_file {
                    get_or_create_node(tf)
                } else {
                    let facade_n = format!("pkg_{}", v_idx);
                    facade_n
                };
                let label = "❌ private access";
                edges.push((from_node, to_node, label.to_string(), true));
            }
            Violation::Suppression(s) => {
                let node = get_or_create_node(&s.file);
                let _ = node;
            }
        }
    }

    // Render Layer Subgraphs
    for (layer, nodes) in &layer_files {
        let clean_layer_id = sanitize_id(layer);
        let safe_layer = sanitize_mermaid_label(layer);
        out.push_str(&format!(
            "  subgraph sub_{clean_layer_id}[\"Layer: {safe_layer}\"]\n"
        ));
        for node_id in nodes {
            if let Some((path, _)) = node_map.iter().find(|(_, id)| *id == node_id) {
                let safe_path = sanitize_mermaid_label(path);
                out.push_str(&format!("    {node_id}[\"{safe_path}\"]\n"));
            } else {
                out.push_str(&format!("    {node_id}[\"{safe_layer}\"]\n"));
            }
        }
        out.push_str("  end\n");
    }

    // Render Cycle Subgraphs
    for (idx, (title, c_edges)) in cycle_subgraphs.iter().enumerate() {
        let safe_title = sanitize_mermaid_label(title);
        out.push_str(&format!("  subgraph cycle_{idx}[\"{safe_title}\"]\n"));
        for (f, t) in c_edges {
            if let Some((path, _)) = node_map.iter().find(|(_, id)| *id == f) {
                let safe_path = sanitize_mermaid_label(path);
                out.push_str(&format!("    {f}[\"{safe_path}\"]\n"));
            }
            if let Some((path, _)) = node_map.iter().find(|(_, id)| *id == t) {
                let safe_path = sanitize_mermaid_label(path);
                out.push_str(&format!("    {t}[\"{safe_path}\"]\n"));
            }
            out.push_str(&format!("    {f} -- \"❌ loop\" --> {t}\n"));
        }
        out.push_str("  end\n");
    }

    // Render standalone nodes not in subgraphs
    for (path, id) in &node_map {
        let in_layer = layer_files.values().any(|set| set.contains(id));
        let in_cycle = cycle_subgraphs
            .iter()
            .any(|(_, edges)| edges.iter().any(|(f, t)| f == id || t == id));
        if !in_layer && !in_cycle {
            let safe_path = sanitize_mermaid_label(path);
            out.push_str(&format!("  {id}[\"{safe_path}\"]\n"));
        }
    }

    // Render Boundary and Public API edges
    for (from, to, label, is_violation) in edges {
        if is_violation {
            let safe_label = sanitize_mermaid_label(&label);
            out.push_str(&format!("  {from} -- \"{safe_label}\" --> {to}\n"));
        } else {
            out.push_str(&format!("  {from} --> {to}\n"));
        }
    }

    // Styling definitions
    out.push_str(
        "  classDef violationNode fill:#FF4D4D,stroke:#991B1B,stroke-width:2px,color:#FFFFFF;\n",
    );
    out.push_str(
        "  classDef defaultNode fill:#1E222D,stroke:#38BDF8,stroke-width:1px,color:#FFFFFF;\n",
    );

    let violation_ids: Vec<String> = violations
        .iter()
        .filter_map(|v| {
            node_map
                .get(&normalize_file_path(v.file_path(), root))
                .cloned()
        })
        .collect();

    if !violation_ids.is_empty() {
        let joined = violation_ids.join(",");
        out.push_str(&format!("  class {joined} violationNode;\n"));
    }

    out
}

/// Renders a Mermaid downstream blast-radius impact diagram using real parent-child call paths.
pub fn render_impact_mermaid(report: &ImpactReport) -> String {
    let mut out = String::with_capacity(1024);
    out.push_str("flowchart TD\n");

    let target_id = "target_symbol";
    let safe_target = sanitize_mermaid_label(&report.target);
    out.push_str(&format!("  {target_id}[\"🎯 {safe_target}\"]\n"));

    let mut id_to_node: BTreeMap<String, String> = BTreeMap::new();
    id_to_node.insert(report.target.clone(), target_id.to_string());
    if let Some(ref tn) = report.target_node {
        id_to_node.insert(tn.id.clone(), target_id.to_string());
    }

    for (idx, caller) in report.direct_consumers.iter().enumerate().take(15) {
        let c_id = format!("dc_{idx}");
        id_to_node.insert(caller.id.clone(), c_id.clone());
        let safe_name = sanitize_mermaid_label(&caller.name);
        out.push_str(&format!("  {c_id}[\"{safe_name}\"] --> {target_id}\n"));
    }

    let transitive_slice: Vec<_> = report.transitive_consumers.iter().take(15).collect();
    for (idx, caller) in transitive_slice.iter().enumerate() {
        let tc_id = format!("tc_{idx}");
        id_to_node.insert(caller.id.clone(), tc_id);
    }

    let mut extra_idx = 0usize;
    for (idx, caller) in transitive_slice.iter().enumerate() {
        let tc_id = format!("tc_{idx}");
        let safe_name = sanitize_mermaid_label(&caller.name);
        let parent_raw = if caller.call_path.last().map(String::as_str) == Some(caller.id.as_str())
        {
            if caller.call_path.len() >= 2 {
                Some(caller.call_path[caller.call_path.len() - 2].as_str())
            } else {
                None
            }
        } else {
            caller.call_path.last().map(String::as_str)
        };

        if let Some(parent_key) = parent_raw {
            let parent_node_id = if let Some(existing) = id_to_node.get(parent_key) {
                existing.clone()
            } else {
                let p_id = format!("p_{extra_idx}");
                extra_idx += 1;
                let safe_parent = sanitize_mermaid_label(parent_key);
                out.push_str(&format!("  {p_id}[\"{safe_parent}\"]\n"));
                id_to_node.insert(parent_key.to_string(), p_id.clone());
                p_id
            };
            out.push_str(&format!(
                "  {tc_id}[\"{safe_name}\"] -.-> {parent_node_id}\n"
            ));
        } else {
            out.push_str(&format!("  {tc_id}[\"{safe_name}\"]\n"));
        }
    }

    out.push_str(
        "  classDef targetStyle fill:#FF6B35,stroke:#EA580C,stroke-width:2px,color:#FFFFFF;\n",
    );
    out.push_str(
        "  classDef callerStyle fill:#1E222D,stroke:#38BDF8,stroke-width:1px,color:#FFFFFF;\n",
    );
    out.push_str(&format!("  class {target_id} targetStyle;\n"));

    out
}

/// Generates clear, actionable guidance on how to fix or refactor a violation.
pub fn remediation_guidance(violation: &Violation) -> String {
    match violation {
        Violation::Boundary(b) => {
            format!(
                "Invert dependency using an interface/port in '{}', or move dependent logic to layer '{}'",
                b.from_layer, b.to_layer
            )
        }
        Violation::PublicApi(p) => {
            if let Some(ref facade) = p.expected_facade {
                format!("Import through the designated public facade '{facade}' instead of accessing internal modules directly")
            } else {
                "Expose this symbol through a public facade or mark it public in package configuration".to_string()
            }
        }
        Violation::Suppression(s) => {
            format!(
                "Provide an explicit justification reason for '{}' (e.g. '// archon-ignore-line: <reason>') or remove the directive",
                s.directive
            )
        }
        Violation::Cycle(c) => {
            if let Some(ref bp) = c.break_point {
                format!(
                    "Break circular dependency by decoupling {} -> {} ({})",
                    bp.from, bp.to, bp.reason
                )
            } else {
                "Extract shared types/interfaces to a common module to break the circular dependency cycle".to_string()
            }
        }
    }
}

/// Normalizes a file path relative to root, converting Windows backslashes to forward slashes.
pub fn normalize_file_path(path_str: &str, root: Option<&Path>) -> String {
    let p = Path::new(path_str);
    let rel = if let Some(r) = root {
        p.strip_prefix(r).unwrap_or(p)
    } else {
        p
    };
    let s = rel.to_string_lossy().replace('\\', "/");
    let trimmed = s.strip_prefix("./").unwrap_or(&s);
    trimmed.to_string()
}

/// Escapes special workflow command property values (`file=`, `title=`, etc.)
/// according to GitHub Actions runner specifications.
pub fn escape_workflow_property(val: &str) -> String {
    val.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
        .replace(':', "%3A")
        .replace(',', "%2C")
}

/// Escapes special workflow command message characters according to GitHub Actions runner specifications.
pub fn escape_workflow_message(msg: &str) -> String {
    msg.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes HTML special characters for safe interpolation inside `<details>` / `<summary>` blocks.
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Escapes HTML tag metacharacters (`&`, `<`, `>`) while preserving single quotes for readability.
fn escape_html_tags(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Escapes content for safe placement inside a Markdown table cell.
fn escape_markdown_table_cell(text: &str) -> String {
    escape_html(text)
        .replace('|', "\\|")
        .replace("\r\n", " ")
        .replace(['\r', '\n'], " ")
}

/// Returns a Markdown backtick fence at least one backtick longer than any run in `content` (minimum 3).
fn markdown_fence_for(content: &str) -> String {
    let mut max_run = 0usize;
    let mut cur_run = 0usize;
    for ch in content.chars() {
        if ch == '`' {
            cur_run += 1;
            if cur_run > max_run {
                max_run = cur_run;
            }
        } else {
            cur_run = 0;
        }
    }
    "`".repeat(max_run.max(2) + 1)
}

/// Sanitizes arbitrary text for safe interpolation inside a quoted Mermaid label (`["..."]`).
fn sanitize_mermaid_label(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("#quot;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '#' => out.push_str("#35;"),
            ';' => out.push_str("#59;"),
            '[' => out.push_str("#91;"),
            ']' => out.push_str("#93;"),
            '{' => out.push_str("#123;"),
            '}' => out.push_str("#125;"),
            '%' => out.push_str("#37;"),
            '\r' | '\n' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Sanitizes a string identifier for use as a Mermaid node ID.
fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Attempts to read the source code line for a given file and 1-based line number.
fn read_source_line(root: &Path, file_path: &str, line_1: usize) -> Option<String> {
    if line_1 == 0 {
        return None;
    }
    let full_path = if Path::new(file_path).is_absolute() {
        PathBuf::from(file_path)
    } else {
        root.join(file_path)
    };
    let content = fs::read_to_string(&full_path).ok()?;
    content.lines().nth(line_1 - 1).map(|l| l.to_string())
}

/// Detects syntax highlighting language based on file extension.
fn detect_language(file_path: &str) -> &'static str {
    let path = Path::new(file_path);
    match path.extension().and_then(|ext| ext.to_str()).unwrap_or("") {
        "ts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "py" | "pyi" => "python",
        "go" => "go",
        "rs" => "rust",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        _ => "text",
    }
}

/// Computes the horizontal width in characters for the code squiggle indicator.
fn compute_squiggle_width(violation: &Violation, line_str: &str, col_0: usize) -> usize {
    if let Some(span) = violation.span() {
        if span.start.line == span.end.line && span.end.column > span.start.column {
            let start_b = clamp_to_char_boundary(line_str, span.start.column.saturating_sub(1));
            let end_b = clamp_to_char_boundary(line_str, span.end.column.saturating_sub(1));
            if end_b > start_b {
                return line_str[start_b..end_b].chars().count().max(1);
            }
            return (span.end.column - span.start.column).max(1);
        }
    }

    let safe_col = clamp_to_char_boundary(line_str, col_0);
    let remainder = &line_str[safe_col..];

    let target_sym = match violation {
        Violation::Boundary(b) => b.target_symbol.as_deref(),
        Violation::PublicApi(p) => p.target_symbol.as_deref(),
        _ => None,
    };
    if let Some(sym) = target_sym {
        if remainder.contains(sym) {
            return sym.chars().count().max(1);
        }
    }

    let target_file = match violation {
        Violation::Boundary(b) => b.to_file.as_deref(),
        Violation::PublicApi(p) => p.to_file.as_deref(),
        _ => None,
    };
    if let Some(tf) = target_file {
        if remainder.contains(tf) {
            return tf.chars().count().max(1);
        }
    }

    let word_len = remainder
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != ';' && *c != ',' && *c != '(' && *c != '{')
        .count();
    if word_len > 0 {
        word_len
    } else {
        4
    }
}

/// Formats duration into a human-readable telemetry string.
fn format_duration(duration: Duration) -> String {
    let millis = duration.as_millis();
    if millis < 1 {
        "<1ms".to_string()
    } else if millis < 1000 {
        format!("{millis}ms")
    } else {
        format!("{:.2}s", duration.as_secs_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use archon_core::graph::GraphNodeKind;
    use archon_core::rules::BoundaryViolation;
    use archon_core::types::ImpactedNode;

    #[test]
    fn test_escape_workflow_property_vs_message() {
        assert_eq!(
            escape_workflow_property("src/a:b,c%d\r\ne.ts"),
            "src/a%3Ab%2Cc%25d%0D%0Ae.ts"
        );
        assert_eq!(
            escape_workflow_message("msg: a,b 100%\r\nline2"),
            "msg: a,b 100%25%0D%0Aline2"
        );

        let v: Violation = BoundaryViolation::new(
            "domain",
            "infra",
            "src/a:b,c.ts",
            RuleSeverity::Error,
            "bad: dep, 100%\nnext",
        )
        .into();
        let ann = format_workflow_annotation(&v, None);
        assert_eq!(
            ann,
            "::error file=src/a%3Ab%2Cc.ts::bad: dep, 100%25%0Anext"
        );
    }

    #[test]
    fn test_markdown_fence_dynamic_sizing() {
        assert_eq!(markdown_fence_for("no backticks"), "```");
        assert_eq!(markdown_fence_for("has ``` fence"), "````");
        assert_eq!(markdown_fence_for("has ```` fence"), "`````");
    }

    #[test]
    fn test_html_and_mermaid_sanitization() {
        assert_eq!(
            escape_html("<script>\"'&</script>"),
            "&lt;script&gt;&quot;&#39;&amp;&lt;/script&gt;"
        );
        let sanitized = sanitize_mermaid_label("a\"b<c>d#e;f[g]{h}%%i\nj");
        assert!(!sanitized.contains('"'));
        assert!(!sanitized.contains('<'));
        assert!(!sanitized.contains('>'));
        assert!(!sanitized.contains("e;f"));
        assert!(sanitized.contains("#59;"));
        assert!(!sanitized.contains('['));
        assert!(!sanitized.contains(']'));
        assert!(!sanitized.contains('{'));
        assert!(!sanitized.contains('}'));
        assert!(!sanitized.contains('\n'));
        assert!(!sanitized.contains("%%"));
    }

    #[test]
    fn test_render_impact_mermaid_uses_real_call_paths() {
        let mut report = ImpactReport::new("target.ts::Target");
        report.direct_consumers.push(ImpactedNode::new(
            "a.ts::A",
            "A",
            GraphNodeKind::Function,
            1,
            vec!["target.ts::Target".to_string(), "a.ts::A".to_string()],
        ));
        report.direct_consumers.push(ImpactedNode::new(
            "b.ts::B",
            "B",
            GraphNodeKind::Function,
            1,
            vec!["target.ts::Target".to_string(), "b.ts::B".to_string()],
        ));
        report.transitive_consumers.push(ImpactedNode::new(
            "c.ts::C",
            "C",
            GraphNodeKind::Function,
            2,
            vec![
                "target.ts::Target".to_string(),
                "b.ts::B".to_string(),
                "c.ts::C".to_string(),
            ],
        ));
        let mermaid = render_impact_mermaid(&report);
        // Must connect C -> B (dc_1), NOT C -> A (dc_0) via modulo 0 % 2
        assert!(mermaid.contains("tc_0[\"C\"] -.-> dc_1"));
        assert!(!mermaid.contains("tc_0[\"C\"] -.-> dc_0"));
    }

    #[test]
    fn test_utf8_squiggle_width_no_panic() {
        let line = "const s = \"日本語🚀\"; import x from './infra';";
        let v: Violation = BoundaryViolation::new(
            "domain",
            "infra",
            "src/domain/utf8.ts",
            RuleSeverity::Error,
            "Denied",
        )
        .with_target_symbol("日本語")
        .into();

        for col_0 in 0..=line.len() + 2 {
            assert!(compute_squiggle_width(&v, line, col_0) >= 1);
        }
    }
}
