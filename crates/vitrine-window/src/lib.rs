//! Wry webview lifecycle management, IPC bridge serialization, and embedded HTML/JS asset delivery
//!
//! See `ARCHITECTURE.md` for the module design and public API contract.

/// Errors produced by this crate.
#[derive(Debug, thiserror::Error)]
pub enum VitrineWindowError {
    // Variants added as tests demand them.
}
