//! Handler for `archon check` / `archon scan` architectural rule and cycle verification.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;
use archon_core::baseline::load_baseline;
use archon_core::config::{ArchonConfig, RuleSeverity};
use archon_core::rules::Violation;
use serde::Serialize;

use crate::cli::{CheckFormat, EXIT_ERROR, EXIT_SUCCESS, EXIT_VIOLATIONS};
use crate::scanner::scan_and_build_graph;

/// Options for configuring rule validation execution.
#[derive(Debug, Clone)]
pub struct CheckOptions {
    /// Target path or directory to inspect.
    pub path: PathBuf,
    /// Reporting output format.
    pub format: CheckFormat,
    /// Explicit path to configuration file.
    pub config: Option<PathBuf>,
    /// Explicit path to baseline snapshot file.
    pub baseline: Option<PathBuf>,
    /// Treat warnings as errors.
    pub strict: bool,
    /// Scan only git staged files.
    pub staged: bool,
    /// Scan files changed since git ref.
    pub diff: Option<String>,
    /// Bypass the incremental cache.
    pub no_cache: bool,
}

/// Executes architectural checks across the target repository.
pub fn run(options: CheckOptions) -> Result<i32> {
    let target = &options.path;
    let (config, root) = if let Some(ref cp) = options.config {
        let cfg = match ArchonConfig::from_file(cp) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config '{}': {e}", cp.display());
                return Ok(EXIT_ERROR);
            }
        };
        let r = if target.is_dir() {
            target.to_path_buf()
        } else {
            target
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        };
        (cfg, r)
    } else {
        match ArchonConfig::discover(target) {
            Ok((c, cfg_path)) => {
                let r = cfg_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf();
                (c, r)
            }
            Err(e) => {
                eprintln!(
                    "Error discovering Archon config in '{}': {e}",
                    target.display()
                );
                return Ok(EXIT_ERROR);
            }
        }
    };

    if options.staged {
        tracing::info!("Git staged mode active for check");
    }
    if let Some(ref r) = options.diff {
        tracing::info!("Git diff mode active against '{}'", r);
    }

    let scan_result = match scan_and_build_graph(&root, &config, options.no_cache) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Error scanning repository: {e}");
            return Ok(EXIT_ERROR);
        }
    };

    let mut all_violations = scan_result.engine.evaluate(&scan_result.graph);
    if config.cycles.enabled {
        all_violations.extend(
            scan_result
                .engine
                .check_cycle_violations(&scan_result.graph),
        );
    }

    // Determine baseline configuration
    let baseline_path = if let Some(ref bp) = options.baseline {
        Some(bp.clone())
    } else {
        let candidate = root.join(&config.baseline.path);
        if candidate.exists() {
            Some(candidate)
        } else {
            None
        }
    };

    let (active_violations, baseline_info) = if let Some(ref bp) = baseline_path {
        if !bp.exists() {
            eprintln!("Error: Baseline snapshot file '{}' not found", bp.display());
            return Ok(EXIT_ERROR);
        }

        let baseline = match load_baseline(bp) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("Error loading baseline snapshot '{}': {e}", bp.display());
                return Ok(EXIT_ERROR);
            }
        };

        let comparison = scan_result
            .engine
            .compare_baseline(&all_violations, &baseline);
        let info = BaselineStatus {
            baselined_count: comparison.baselined.len(),
            stale_count: comparison.stale.len(),
            baseline_path: bp.to_string_lossy().to_string(),
        };
        (comparison.net_new, Some(info))
    } else {
        (all_violations, None)
    };

    let summary = scan_result.engine.summary(&active_violations);
    let has_failures = if options.strict {
        summary.errors > 0 || summary.warnings > 0
    } else {
        summary.errors > 0
    };

    match options.format {
        CheckFormat::Text => {
            render_text_output(
                &active_violations,
                &summary,
                scan_result.discovered_files.len(),
                baseline_info.as_ref(),
                options.strict,
            );
        }
        CheckFormat::Json => {
            render_json_output(
                &active_violations,
                &summary,
                scan_result.discovered_files.len(),
                baseline_info.as_ref(),
                has_failures,
            )?;
        }
        CheckFormat::Sarif => {
            render_sarif_output(&active_violations, &config)?;
        }
    }

    if has_failures {
        Ok(EXIT_VIOLATIONS)
    } else {
        Ok(EXIT_SUCCESS)
    }
}

/// Baseline tracking status summary.
#[derive(Debug, Clone, Serialize)]
pub struct BaselineStatus {
    pub baselined_count: usize,
    pub stale_count: usize,
    pub baseline_path: String,
}

fn render_text_output(
    violations: &[Violation],
    summary: &archon_core::rules::ViolationSummary,
    files_checked: usize,
    baseline_info: Option<&BaselineStatus>,
    strict: bool,
) {
    for v in violations {
        let loc = match (v.line(), v.column()) {
            (Some(l), Some(c)) => format!("{}:{}:{}", v.file_path(), l, c),
            (Some(l), None) => format!("{}:{}", v.file_path(), l),
            (None, _) => v.file_path().to_string(),
        };

        let sev_tag = match v.severity() {
            RuleSeverity::Error => "ERROR",
            RuleSeverity::Warn => "WARN",
            RuleSeverity::Info => "INFO",
            RuleSeverity::Off => "OFF",
        };

        println!("[{sev_tag}] {loc} — {}", v.message());

        if let Some(cycle) = v.as_cycle() {
            if let Some(bp) = cycle.break_point() {
                println!(
                    "        suggested break: {} -> {} ({})",
                    bp.from, bp.to, bp.reason
                );
            }
        }
    }

    if let Some(base) = baseline_info {
        if base.baselined_count > 0 || base.stale_count > 0 {
            println!(
                "Baselined: {} violation(s) suppressed ({} stale baseline entries can be pruned with `archon baseline prune`)",
                base.baselined_count, base.stale_count
            );
        }
    }

    if summary.total == 0 {
        println!("All architectural checks passed cleanly! ({files_checked} files inspected)");
    } else {
        let strict_suffix = if strict && summary.warnings > 0 {
            " [strict mode: warnings treated as errors]"
        } else {
            ""
        };
        println!(
            "Checked {} files. Found {} active violation(s) ({} error(s), {} warning(s)).{}",
            files_checked, summary.total, summary.errors, summary.warnings, strict_suffix
        );
    }
}

#[derive(Serialize)]
struct JsonReport<'a> {
    status: &'static str,
    files_checked: usize,
    summary: &'a archon_core::rules::ViolationSummary,
    violations: Vec<JsonViolation<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    baseline: Option<&'a BaselineStatus>,
}

#[derive(Serialize)]
struct JsonViolation<'a> {
    rule: Option<&'a str>,
    severity: &'static str,
    file: &'a str,
    line: Option<usize>,
    column: Option<usize>,
    message: &'a str,
}

fn render_json_output(
    violations: &[Violation],
    summary: &archon_core::rules::ViolationSummary,
    files_checked: usize,
    baseline: Option<&BaselineStatus>,
    has_failures: bool,
) -> Result<()> {
    let json_violations: Vec<JsonViolation<'_>> = violations
        .iter()
        .map(|v| {
            let sev = match v.severity() {
                RuleSeverity::Error => "error",
                RuleSeverity::Warn => "warn",
                RuleSeverity::Info => "info",
                RuleSeverity::Off => "off",
            };
            JsonViolation {
                rule: v.rule_name(),
                severity: sev,
                file: v.file_path(),
                line: v.line(),
                column: v.column(),
                message: v.message(),
            }
        })
        .collect();

    let report = JsonReport {
        status: if has_failures { "violations" } else { "clean" },
        files_checked,
        summary,
        violations: json_violations,
        baseline,
    };

    let json = serde_json::to_string_pretty(&report)?;
    println!("{json}");
    Ok(())
}

fn render_sarif_output(violations: &[Violation], config: &ArchonConfig) -> Result<()> {
    let mut rules_set = BTreeSet::new();
    let mut results = Vec::new();

    for v in violations {
        let rule_id = v.rule_name().unwrap_or("boundary-rule").to_string();
        rules_set.insert(rule_id.clone());

        let level = match v.severity() {
            RuleSeverity::Error => "error",
            RuleSeverity::Warn => "warning",
            RuleSeverity::Info => "note",
            RuleSeverity::Off => "none",
        };

        let file = v.file_path();
        let line = v.line().unwrap_or(1);
        let column = v.column().unwrap_or(1);

        results.push(serde_json::json!({
            "ruleId": rule_id,
            "level": level,
            "message": {
                "text": v.message()
            },
            "locations": [
                {
                    "physicalLocation": {
                        "artifactLocation": {
                            "uri": file
                        },
                        "region": {
                            "startLine": line,
                            "startColumn": column
                        }
                    }
                }
            ]
        }));
    }

    // Include configured rules
    for r in &config.rules {
        if let Some(ref name) = r.name {
            rules_set.insert(name.clone());
        }
    }

    let sarif_rules: Vec<serde_json::Value> = rules_set
        .into_iter()
        .map(|id| {
            serde_json::json!({
                "id": id,
                "name": id,
                "shortDescription": {
                    "text": format!("Archon architectural rule '{id}'")
                }
            })
        })
        .collect();

    let sarif = serde_json::json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [
            {
                "tool": {
                    "driver": {
                        "name": "Archon",
                        "version": env!("CARGO_PKG_VERSION"),
                        "informationUri": "https://github.com/WantedChip/archon",
                        "rules": sarif_rules
                    }
                },
                "results": results
            }
        ]
    });

    let json = serde_json::to_string_pretty(&sarif)?;
    println!("{json}");
    Ok(())
}
