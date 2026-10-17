//! Archon Language Server Protocol (LSP) library.
//!
//! Provides LanguageServer implementation, in-memory server state,
//! document synchronization, and background scanning routines.

pub mod code_actions;
pub mod diagnostics;
pub mod hover;
pub mod server;
pub mod state;

pub use code_actions::{
    calculate_public_facade, compute_facade_import_path, compute_relative_path,
    detect_comment_prefix, detect_line_indentation, extract_import_specifier,
    generate_cycle_break_action, generate_facade_reroute_action, generate_inline_ignore_action,
    is_cursor_near_range, CodeActionProvider, ImportSpecifierInfo,
};
pub use diagnostics::{
    convert_violations_to_diagnostics, coordinates_to_lsp_range, diagnostic_code,
    diagnostics_for_document, format_diagnostic_message, position_to_lsp_position,
    remediation_hint, rule_severity_to_diagnostic_severity, span_to_lsp_range, violation_rule_id,
    violation_to_diagnostic, violation_to_lsp_range,
};
pub use hover::{
    check_layer_permission, compute_module_telemetry, extract_word_at_position,
    format_import_hover, format_symbol_hover, resolve_target_module, HoverProvider,
};
pub use server::{create_service, create_service_with_state, serve_stdio, ArchonLanguageServer};
pub use state::{DocumentBuffer, ServerState};
