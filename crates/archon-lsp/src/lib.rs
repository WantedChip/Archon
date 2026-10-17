//! Archon Language Server Protocol (LSP) library.
//!
//! Provides LanguageServer implementation, in-memory server state,
//! document synchronization, and background scanning routines.

pub mod diagnostics;
pub mod server;
pub mod state;

pub use diagnostics::{
    convert_violations_to_diagnostics, coordinates_to_lsp_range, diagnostic_code,
    diagnostics_for_document, format_diagnostic_message, position_to_lsp_position,
    remediation_hint, rule_severity_to_diagnostic_severity, span_to_lsp_range, violation_rule_id,
    violation_to_diagnostic, violation_to_lsp_range,
};
pub use server::{create_service, create_service_with_state, serve_stdio, ArchonLanguageServer};
pub use state::{DocumentBuffer, ServerState};
