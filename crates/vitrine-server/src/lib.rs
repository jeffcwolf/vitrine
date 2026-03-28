//! Local IIIF-compliant HTTP server handling tile generation, tile caching, PDF rasterization, and asset serving
//!
//! See `ARCHITECTURE.md` for the module design and public API contract.

/// Errors produced by this crate.
#[derive(Debug, thiserror::Error)]
pub enum VitrineServerError {
    // Variants added as tests demand them.
}
