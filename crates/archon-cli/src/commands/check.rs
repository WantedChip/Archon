//! Handler for `archon check` / `archon scan` architectural rule and cycle verification.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;
use archon_core::baseline::load_baseline;
use archon_core::config::ArchonConfig;

use crate::cli::{CheckFormat, EXIT_ERROR, EXIT_SUCCESS, EXIT_VIOLATIONS};
pub use crate::formatters::BaselineStatus;
use crate::formatters::{create_formatter, ReportContext};
use crate::git::{
    get_diff_files, get_staged_files, is_violation_in_changed_files, normalize_git_path,
};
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
    /// Output GitHub workflow command annotations.
    pub github_annotations: bool,
    /// Scan only git staged files.
    pub staged: bool,
    /// Scan files changed since git ref.
    pub diff: Option<String>,
    /// Bypass the incremental cache.
    pub no_cache: bool,
}

/// Executes architectural checks across the target repository.
pub fn run(options: CheckOptions) -> Result<i32> {
    let start_time = Instant::now();
    let target = &options.path;
    let (config, root) = if let Some(ref cp) = options.config {
        let cfg = match ArchonConfig::from_file(cp) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config '{}': {e}", cp.display());
                return Ok(EXIT_ERROR);
            }
        };
        let r = if target == Path::new(".") {
            cp.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| target.to_path_buf())
        } else if target.is_dir() {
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

    // Check git staged or diff filters
    let changed_files_filter: Option<HashSet<String>> = if options.staged {
        tracing::info!("Git staged mode active for check");
        let staged_paths = match get_staged_files(&root) {
            Ok(paths) => paths,
            Err(e) => {
                eprintln!("Error querying git staged files: {e}");
                return Ok(EXIT_ERROR);
            }
        };

        if staged_paths.is_empty() {
            tracing::info!("No staged files found in git repository");
            let duration = start_time.elapsed();
            let summary = archon_core::rules::ViolationSummary::default();
            let context = ReportContext {
                violations: &[],
                summary: &summary,
                files_scanned: 0,
                edges_count: 0,
                rules_count: config.rules.len()
                    + if config.cycles.enabled { 1 } else { 0 }
                    + if config.public_api.enabled { 1 } else { 0 },
                duration,
                baseline_status: None,
                config: &config,
                root: root.clone(),
                strict: options.strict,
                impact: None,
            };

            let formatter = create_formatter(options.format);
            let output = formatter.format_report(&context)?;
            print!("{output}");
            if !output.ends_with('\n') {
                println!();
            }
            return Ok(EXIT_SUCCESS);
        }

        let set: HashSet<String> = staged_paths.into_iter().map(normalize_git_path).collect();
        Some(set)
    } else if let Some(ref base_ref) = options.diff {
        tracing::info!("Git diff mode active against '{base_ref}'");
        let diff_paths = match get_diff_files(&root, base_ref) {
            Ok(paths) => paths,
            Err(e) => {
                eprintln!("Error querying git diff against '{base_ref}': {e}");
                return Ok(EXIT_ERROR);
            }
        };

        if diff_paths.is_empty() {
            tracing::info!("No changed files found in git diff against '{base_ref}'");
            let duration = start_time.elapsed();
            let summary = archon_core::rules::ViolationSummary::default();
            let context = ReportContext {
                violations: &[],
                summary: &summary,
                files_scanned: 0,
                edges_count: 0,
                rules_count: config.rules.len()
                    + if config.cycles.enabled { 1 } else { 0 }
                    + if config.public_api.enabled { 1 } else { 0 },
                duration,
                baseline_status: None,
                config: &config,
                root: root.clone(),
                strict: options.strict,
                impact: None,
            };

            let formatter = create_formatter(options.format);
            let output = formatter.format_report(&context)?;
            print!("{output}");
            if !output.ends_with('\n') {
                println!();
            }
            return Ok(EXIT_SUCCESS);
        }

        let set: HashSet<String> = diff_paths.into_iter().map(normalize_git_path).collect();
        Some(set)
    } else {
        None
    };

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

    // Determine baseline configuration (explicit --baseline always honored; otherwise respect config.baseline.enabled)
    let baseline_path = if let Some(ref bp) = options.baseline {
        Some(bp.clone())
    } else if config.baseline.enabled {
        let candidate = root.join(&config.baseline.path);
        if candidate.exists() {
            Some(candidate)
        } else {
            None
        }
    } else {
        None
    };

    // Compare against baseline on UNFILTERED violations first so stale_count reflects the entire repo,
    // then apply changed_files_filter to reported/net-new violations.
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
        let mut net_new = comparison.net_new;
        if let Some(ref filter_files) = changed_files_filter {
            net_new.retain(|v| is_violation_in_changed_files(v, filter_files));
        }
        (net_new, Some(info))
    } else {
        if let Some(ref filter_files) = changed_files_filter {
            all_violations.retain(|v| is_violation_in_changed_files(v, filter_files));
        }
        (all_violations, None)
    };

    let summary = scan_result.engine.summary(&active_violations);
    let has_failures = if baseline_info.is_some() && !config.baseline.fail_on_untracked {
        false
    } else if options.strict {
        summary.errors > 0 || summary.warnings > 0
    } else {
        summary.errors > 0
    };

    let duration = start_time.elapsed();
    let edges_count = scan_result.graph.edge_count();
    let rules_count = config.rules.len()
        + if config.cycles.enabled { 1 } else { 0 }
        + if config.public_api.enabled { 1 } else { 0 };

    let files_scanned = if let Some(ref filter_files) = changed_files_filter {
        filter_files.len()
    } else {
        scan_result.discovered_files.len()
    };

    let context = ReportContext {
        violations: &active_violations,
        summary: &summary,
        files_scanned,
        edges_count,
        rules_count,
        duration,
        baseline_status: baseline_info.as_ref(),
        config: &config,
        root: root.clone(),
        strict: options.strict,
        impact: None,
    };

    let formatter = create_formatter(options.format);
    let output = formatter.format_report(&context)?;
    print!("{output}");
    if !output.ends_with('\n') {
        println!();
    }

    if options.github_annotations {
        for violation in &active_violations {
            let annotation = crate::formatters::format_workflow_annotation(violation, Some(&root));
            if !annotation.is_empty() {
                eprintln!("{annotation}");
            }
        }
    }

    if has_failures {
        Ok(EXIT_VIOLATIONS)
    } else {
        Ok(EXIT_SUCCESS)
    }
}
