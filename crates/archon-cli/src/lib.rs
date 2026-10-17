//! Archon command-line interface library components, commands, scanners, formatters, and git inspection.

pub mod cli;
pub mod commands;
pub mod formatters;
pub mod git;
pub mod scanner;

pub use formatters::{
    create_formatter, escape_workflow_message, format_workflow_annotation,
    format_workflow_annotations, normalize_file_path, remediation_guidance, render_impact_mermaid,
    render_violations_mermaid, ColorMode, GithubPrFormatter, JsonFormatter, ReportContext,
    ReportFormatter, SarifFormatter, TerminalFormatter,
};
pub use git::{
    get_diff_files, get_repo_root, get_staged_files, is_git_repository,
    is_violation_in_changed_files, normalize_git_path,
};
