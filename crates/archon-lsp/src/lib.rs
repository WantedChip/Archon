//! Archon Language Server Protocol (LSP) library.
//!
//! Provides LanguageServer implementation, in-memory server state,
//! document synchronization, and background scanning routines.

pub mod server;
pub mod state;

pub use server::{create_service, create_service_with_state, serve_stdio, ArchonLanguageServer};
pub use state::{DocumentBuffer, ServerState};
