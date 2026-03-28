//! Shared vocabulary of commands, events, overlays, regions, and configuration types serialized across the IPC boundary
//!
//! See `ARCHITECTURE.md` for the module design and public API contract.

/// Errors produced by this crate.
#[derive(Debug, thiserror::Error)]
pub enum VitrineTypesError {
    // Variants added as tests demand them.
}
