//! Archon command-line interface library components, commands, scanners, formatters, and git inspection.

pub mod cli;
pub mod commands;
pub mod formatters;
pub mod git;
pub mod scanner;

pub use git::{
    get_diff_files, get_repo_root, get_staged_files, is_git_repository,
    is_violation_in_changed_files, normalize_git_path,
};
