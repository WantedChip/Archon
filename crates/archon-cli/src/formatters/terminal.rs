//! Kinetic Obsidian styled ANSI terminal reporter.
//!
//! Implements high-density terminal reporting using the Kinetic Obsidian / Sentinel Precision design system:
//! - **Violation Crimson** (`#FF4D4D`): Boundary leaks, cycle traps, error indicators, error squiggles.
//! - **Sentinel Ember** (`#FF6B35`): Architectural rule names, action anchors, break points, suggestions.
//! - **Radar Emerald** (`#00E599`): Clean verification checkmark, throughput metrics.
//! - **Telemetry Cyan** (`#38BDF8`): File paths, exact coordinates, AST inspection details.
//! - **Sentinel Amber** (`#FBBF24`): Warning indicators, baseline notices.
//! - **Muted Slate** (`#4A5568` / `#64748B`): Hairline dividers, line numbers, gutters.
//!
//! Automatically degrades cleanly in non-TTY environments, when `NO_COLOR` is set, or in CI pipes.

use std::fs;
use std::io::IsTerminal;
use std::path::Path;
use std::time::Duration;

use archon_core::config::RuleSeverity;
use archon_core::rules::Violation;

use super::{clamp_to_char_boundary, visual_indent_width, ReportContext, ReportFormatter};

/// Terminal color emission mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorMode {
    /// Automatically determine color support via TTY detection and `NO_COLOR` environment variable.
    #[default]
    Auto,
    /// Force ANSI escape sequences regardless of environment.
    Always,
    /// Strictly disable all ANSI escape codes (pure plain text).
    Never,
}

/// Kinetic Obsidian ANSI terminal reporter.
#[derive(Debug, Clone, Default)]
pub struct TerminalFormatter {
    color_mode: ColorMode,
}

impl TerminalFormatter {
    /// Creates a new `TerminalFormatter` with default [`ColorMode::Auto`] detection.
    pub fn new() -> Self {
        Self {
            color_mode: ColorMode::Auto,
        }
    }

    /// Configures explicit color mode handling.
    pub fn with_color_mode(mut self, mode: ColorMode) -> Self {
        self.color_mode = mode;
        self
    }

    /// Convenience builder to toggle colors on or off.
    pub fn with_color(mut self, enabled: bool) -> Self {
        self.color_mode = if enabled {
            ColorMode::Always
        } else {
            ColorMode::Never
        };
        self
    }

    /// Determines whether ANSI escape codes should be emitted for the current configuration.
    pub fn is_color_enabled(&self) -> bool {
        match self.color_mode {
            ColorMode::Always => true,
            ColorMode::Never => false,
            ColorMode::Auto => {
                // If NO_COLOR is set to anything, color is disabled (https://no-color.org)
                if std::env::var_os("NO_COLOR").is_some() {
                    return false;
                }
                // Honor colored crate's global override or detection
                if !colored::control::SHOULD_COLORIZE.should_colorize() {
                    return false;
                }
                // Check if stdout is an interactive terminal
                std::io::stdout().is_terminal()
            }
        }
    }
}

impl ReportFormatter for TerminalFormatter {
    fn format_report(&self, context: &ReportContext<'_>) -> anyhow::Result<String> {
        let theme = Theme::new(self.is_color_enabled());
        let mut out = String::new();

        // 1. Header Bar with telemetry stats
        let duration_str = format_duration(context.duration);
        let header_title = " Archon Architecture Sentinel ";
        let divider_line = "─".repeat(78);
        out.push_str(&theme.muted(&divider_line));
        out.push('\n');
        out.push_str(&theme.primary_bold(header_title));
        out.push('\n');
        out.push_str(&format!(
            "Scan: {} files │ {} edges │ {} rules │ Duration: {}\n",
            theme.bold(&context.files_scanned.to_string()),
            theme.bold(&context.edges_count.to_string()),
            theme.bold(&context.rules_count.to_string()),
            theme.cyan(&duration_str)
        ));
        out.push_str(&theme.muted(&divider_line));
        out.push('\n');

        // 2. Violation Cards
        if !context.violations.is_empty() {
            out.push('\n');
            for (idx, violation) in context.violations.iter().enumerate() {
                format_violation_card(violation, context, &theme, &mut out);
                if idx + 1 < context.violations.len() {
                    out.push('\n');
                }
            }
        }

        // 3. Baseline information notices
        if let Some(base) = context.baseline_status {
            if base.baselined_count > 0 || base.stale_count > 0 {
                out.push('\n');
                let baseline_tag = theme.amber("ℹ Baselined:");
                out.push_str(&format!(
                    "{} {} violation(s) suppressed ({} stale baseline entries can be pruned with `archon baseline prune`)\n",
                    baseline_tag,
                    theme.bold(&base.baselined_count.to_string()),
                    theme.bold(&base.stale_count.to_string())
                ));
            }
        }

        // 4. Clean Run or Failure Summary Footer
        out.push('\n');
        if context.summary.total == 0 {
            let checkmark = theme.emerald_bold("✓");
            let verified = theme.emerald_bold("Clean architecture verified:");
            out.push_str(&format!(
                "{} {} All architectural checks passed cleanly! ({} files scanned in {}, {} edges, {} rules, 0 violations)\n",
                checkmark,
                verified,
                context.files_scanned,
                duration_str,
                context.edges_count,
                context.rules_count
            ));
        } else {
            out.push_str(&theme.muted(&divider_line));
            out.push('\n');
            let strict_suffix = if context.strict && context.summary.warnings > 0 {
                theme.amber(" [strict mode: warnings treated as errors]")
            } else {
                String::new()
            };
            out.push_str(&format!(
                "Checked {} files. Found {} active violation(s) ({} error(s), {} warning(s)) across {} files scanned in {}.{}\n",
                context.files_scanned,
                theme.crimson_bold(&context.summary.total.to_string()),
                theme.crimson(&context.summary.errors.to_string()),
                theme.amber(&context.summary.warnings.to_string()),
                context.files_scanned,
                duration_str,
                strict_suffix
            ));
        }

        Ok(out)
    }
}

/// Formats a single violation card with high-density code context, squiggles, and actionable hints.
fn format_violation_card(
    violation: &Violation,
    context: &ReportContext<'_>,
    theme: &Theme,
    out: &mut String,
) {
    let (indicator, tag) = match violation.severity() {
        RuleSeverity::Error => (theme.crimson_bold("✖ VIOLATION [ERROR]"), "[ERROR]"),
        RuleSeverity::Warn => (theme.amber_bold("▲ WARNING [WARN]"), "[WARN]"),
        RuleSeverity::Info => (theme.cyan_bold("ℹ INFO [INFO]"), "[INFO]"),
        RuleSeverity::Off => ("[-] [OFF]".to_string(), "[OFF]"),
    };
    let _ = tag;

    let rule_name = violation.rule_name().unwrap_or("boundary-rule");
    let rule_badge = theme.ember_bold(&format!("[{rule_name}]"));

    let line = violation.line().unwrap_or(1);
    let col = violation.column().unwrap_or(1);
    let file_path = violation.file_path();
    let location_str = format!("{file_path}:{line}:{col}");
    let loc_styled = theme.cyan(&location_str);

    // Card header
    out.push_str(&format!("{indicator} {rule_badge} in {loc_styled}\n"));

    // Gutter frame
    out.push_str(&format!("  {} {}\n", theme.muted("┌─"), loc_styled));
    out.push_str(&format!("  {}\n", theme.muted("│")));

    // Code snippet and squiggles
    let snippet_opt = read_source_line(&context.root, file_path, line);
    if let Some(ref source_line) = snippet_opt {
        out.push_str(&format!(
            "  {} {}\n",
            theme.muted(&format!("{line:>4} │")),
            source_line
        ));

        // Compute squiggle start and width safely on UTF-8 char boundaries
        let col_0 = col.saturating_sub(1);
        let indent = " ".repeat(visual_indent_width(source_line, col_0));
        let width = compute_squiggle_width(violation, source_line, col_0);
        let squiggles = "^".repeat(width.max(1));
        let squiggles_styled = match violation.severity() {
            RuleSeverity::Error => theme.crimson_bold(&squiggles),
            RuleSeverity::Warn => theme.amber_bold(&squiggles),
            _ => theme.cyan(&squiggles),
        };

        // Target details
        let target_details = format_target_details(violation);
        if target_details.is_empty() {
            out.push_str(&format!(
                "  {} {indent}{squiggles_styled}\n",
                theme.muted("     │")
            ));
        } else {
            out.push_str(&format!(
                "  {} {indent}{squiggles_styled} {}\n",
                theme.muted("     │"),
                theme.muted(&target_details)
            ));
        }
    }

    // Cycle steps details if this is a circular dependency
    if let Some(cycle) = violation.as_cycle() {
        if !cycle.steps.is_empty() {
            out.push_str(&format!("  {}\n", theme.muted("│")));
            out.push_str(&format!(
                "  {} {}\n",
                theme.muted("│"),
                theme.ember(&format!(
                    "Circular dependency loop ({} steps):",
                    cycle.steps.len()
                ))
            ));
            for (step_idx, step) in cycle.steps.iter().enumerate() {
                let from = step.from_file.as_deref().unwrap_or("unknown");
                let to = step.to_file.as_deref().unwrap_or("unknown");
                let step_loc = match (step.line, step.column) {
                    (Some(l), Some(c)) => format!("{from}:{l}:{c}"),
                    (Some(l), None) => format!("{from}:{l}"),
                    _ => from.to_string(),
                };
                let arrow = if step.kind.is_type_only() {
                    "-.->"
                } else {
                    "-->"
                };
                out.push_str(&format!(
                    "  {}   {}. {} {} {}\n",
                    theme.muted("│"),
                    step_idx + 1,
                    theme.cyan(&step_loc),
                    theme.muted(arrow),
                    theme.cyan(to)
                ));
            }
        }
    }

    // Explanations and suggestions
    out.push_str(&format!("  {}\n", theme.muted("│")));
    out.push_str(&format!(
        "  {} {}: {}\n",
        theme.muted("="),
        theme.primary_bold("Note"),
        violation.message()
    ));

    let suggestion = actionable_suggestion(violation);
    out.push_str(&format!(
        "  {} {}: {}\n",
        theme.muted("="),
        theme.ember_bold("Suggestion"),
        theme.secondary(&suggestion)
    ));
}

/// Computes the horizontal width in characters for the code squiggle indicator.
fn compute_squiggle_width(violation: &Violation, line_str: &str, col_0: usize) -> usize {
    // 1. If explicit span exists and is single-line, use span width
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

    // 2. If target symbol name is known and appears in line, use symbol length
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

    // 3. If target file is known and appears in line, use target file specifier length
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

    // 4. Fallback to word width or 4 characters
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

/// Generates concise target / dependency details for the squiggle line annotation.
fn format_target_details(violation: &Violation) -> String {
    match violation {
        Violation::Boundary(b) => {
            let to_file = b.to_file.as_deref().unwrap_or("unknown");
            match &b.target_symbol {
                Some(sym) => {
                    format!("symbol: '{sym}' from '{to_file}' (layer '{}')", b.to_layer)
                }
                None => format!("target: '{to_file}' (layer '{}')", b.to_layer),
            }
        }
        Violation::PublicApi(p) => {
            let to_file = p.to_file.as_deref().unwrap_or("unknown");
            match (&p.target_symbol, &p.expected_facade) {
                (Some(sym), Some(facade)) => {
                    format!("private '{sym}' from '{to_file}' [facade: '{facade}']")
                }
                (Some(sym), None) => format!("private '{sym}' from '{to_file}'"),
                (None, Some(facade)) => format!("deep import of '{to_file}' [facade: '{facade}']"),
                (None, None) => format!("deep import of '{to_file}'"),
            }
        }
        Violation::Suppression(s) => {
            format!("directive: '{}'", s.directive)
        }
        Violation::Cycle(c) => match &c.break_point {
            Some(bp) => format!("suggested break: {} -> {} ({})", bp.from, bp.to, bp.reason),
            None => "circular dependency step".to_string(),
        },
    }
}

/// Generates clear, actionable guidance on how to fix or refactor the violation.
fn actionable_suggestion(violation: &Violation) -> String {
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

/// Attempts to read the source code line for a given file and 1-based line number.
fn read_source_line(root: &Path, file_path: &str, line_1: usize) -> Option<String> {
    if line_1 == 0 {
        return None;
    }
    let candidate = root.join(file_path);
    let path = if candidate.exists() {
        candidate
    } else {
        let p = Path::new(file_path);
        if p.exists() {
            p.to_path_buf()
        } else {
            return None;
        }
    };

    let content = fs::read_to_string(&path).ok()?;
    let line_str = content.lines().nth(line_1 - 1)?;
    Some(line_str.to_string())
}

/// Formats a duration into standard microseconds, milliseconds, or seconds.
fn format_duration(d: Duration) -> String {
    let micros = d.as_micros();
    if micros < 1000 {
        format!("{micros}µs")
    } else if micros < 1_000_000 {
        format!("{:.2}ms", d.as_secs_f64() * 1000.0)
    } else {
        format!("{:.2}s", d.as_secs_f64())
    }
}

/// High-contrast Kinetic Obsidian ANSI theme encoder.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    enabled: bool,
}

impl Theme {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    /// Violation Crimson (`#FF4D4D`).
    pub fn crimson(&self, text: &str) -> String {
        self.rgb(255, 77, 77, text)
    }

    /// Violation Crimson Bold (`#FF4D4D`).
    pub fn crimson_bold(&self, text: &str) -> String {
        self.rgb_bold(255, 77, 77, text)
    }

    /// Sentinel Ember (`#FF6B35`).
    pub fn ember(&self, text: &str) -> String {
        self.rgb(255, 107, 53, text)
    }

    /// Sentinel Ember Bold (`#FF6B35`).
    pub fn ember_bold(&self, text: &str) -> String {
        self.rgb_bold(255, 107, 53, text)
    }

    /// Radar Emerald (`#00E599`).
    pub fn emerald(&self, text: &str) -> String {
        self.rgb(0, 229, 153, text)
    }

    /// Radar Emerald Bold (`#00E599`).
    pub fn emerald_bold(&self, text: &str) -> String {
        self.rgb_bold(0, 229, 153, text)
    }

    /// Telemetry Cyan (`#38BDF8`).
    pub fn cyan(&self, text: &str) -> String {
        self.rgb(56, 189, 248, text)
    }

    /// Telemetry Cyan Bold (`#38BDF8`).
    pub fn cyan_bold(&self, text: &str) -> String {
        self.rgb_bold(56, 189, 248, text)
    }

    /// Sentinel Amber (`#FBBF24`).
    pub fn amber(&self, text: &str) -> String {
        self.rgb(251, 191, 36, text)
    }

    /// Sentinel Amber Bold (`#FBBF24`).
    pub fn amber_bold(&self, text: &str) -> String {
        self.rgb_bold(251, 191, 36, text)
    }

    /// Muted Slate (`#64748B`).
    pub fn muted(&self, text: &str) -> String {
        self.rgb(100, 116, 139, text)
    }

    /// Primary Headline/Text (`#F1F5F9`).
    pub fn primary_bold(&self, text: &str) -> String {
        self.rgb_bold(241, 245, 249, text)
    }

    /// Secondary Body/Annotation (`#94A3B8`).
    pub fn secondary(&self, text: &str) -> String {
        self.rgb(148, 163, 184, text)
    }

    /// Standard bold formatting.
    pub fn bold(&self, text: &str) -> String {
        if self.enabled {
            format!("\x1b[1m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn rgb(&self, r: u8, g: u8, b: u8, text: &str) -> String {
        if self.enabled {
            format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn rgb_bold(&self, r: u8, g: u8, b: u8, text: &str) -> String {
        if self.enabled {
            format!("\x1b[1;38;2;{r};{g};{b}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use archon_core::rules::BoundaryViolation;
    use archon_core::types::{Position, Span};

    #[test]
    fn test_utf8_squiggle_and_indent_no_panic() {
        let lines = [
            "const msg = \"日本語テスト\"; import { x } from './infra';",
            "const café = 'résumé'; import { y } from './infra';",
            "const rocket = \"🚀🔥✨\"; import { z } from './infra';",
        ];

        let v: Violation = BoundaryViolation::new(
            "domain",
            "infra",
            "src/domain/utf8.ts",
            RuleSeverity::Error,
            "Denied",
        )
        .with_target_symbol("日本語")
        .into();

        for line in lines {
            for col_0 in 0..=line.len() + 2 {
                let _ = visual_indent_width(line, col_0);
                let w = compute_squiggle_width(&v, line, col_0);
                assert!(w >= 1);
            }
        }

        // Visual indent counts characters, not UTF-8 bytes
        let emoji_line = "🚀x";
        assert_eq!(visual_indent_width(emoji_line, 4), 1);
        assert_eq!(visual_indent_width(emoji_line, 2), 0); // clamped inside emoji

        let v_span: Violation = BoundaryViolation::new(
            "domain",
            "infra",
            "src/domain/utf8.ts",
            RuleSeverity::Error,
            "Denied",
        )
        .with_span(Span::new(Position::new(1, 2, 1), Position::new(1, 5, 4)))
        .into();
        assert!(compute_squiggle_width(&v_span, emoji_line, 1) >= 1);
    }
}
