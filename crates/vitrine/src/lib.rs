//! Facade API that coordinates viewer windows and the local server behind a single `ViewerManager` entry point for Iced applications
//!
//! See `ARCHITECTURE.md` for the module design and public API contract.

/// Errors produced by this crate.
#[derive(Debug, thiserror::Error)]
pub enum VitrineError {
    // Variants added as tests demand them.
}
