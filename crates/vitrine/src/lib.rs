//! Facade API that coordinates viewer windows and the local server behind
//! a single [`ViewerManager`] entry point for Iced applications.
//!
//! The consuming application adds `vitrine` to its `Cargo.toml` and uses
//! [`ViewerManager`] to open, control, and close viewer windows. All shared
//! types are re-exported so the consuming app does not need separate
//! dependencies on `vitrine-types` or `vitrine-server`.
//!
//! See `ARCHITECTURE.md` §vitrine for the full design rationale.

use std::collections::HashMap;

// Re-export types that consuming applications need. The Iced app should
// only depend on `vitrine` — these re-exports provide the full vocabulary.
pub use vitrine_server::ServerConfig;
pub use vitrine_types::{
    ImageSource, Overlay, OverlayGeometry, OverlayStyle, PdfMode, Region, ViewerCommand,
    ViewerConfig, ViewerEvent, ViewerId,
};

/// Top-level manager that coordinates viewer windows and the local server.
///
/// Owns the local HTTP server and all open viewer windows. Routes commands
/// to viewers by [`ViewerId`] and aggregates events from all viewers into
/// a single polling interface.
///
/// Created on the main thread via [`ViewerManager::new`]. All methods are
/// synchronous and non-blocking except [`ViewerManager::shutdown`].
pub struct ViewerManager {
    viewers: HashMap<ViewerId, ViewerEntry>,
    server_port: u16,
    next_id: u64,
    runtime: tokio::runtime::Runtime,
    server_handle: Option<vitrine_server::ServerHandle>,
    /// Used solely for creating native windows — never run. Iced's winit
    /// event loop pumps the platform event system, which dispatches events
    /// to all windows including tao-created ones.
    event_loop: tao::event_loop::EventLoop<()>,
}

/// Groups the native window, webview, and communication handle for one viewer.
///
/// Field declaration order determines drop order: handle first, then webview,
/// then native window. The webview must be dropped before the window it is
/// attached to.
struct ViewerEntry {
    /// Thread-safe handle for command/event communication.
    handle: vitrine_window::ViewerHandle,
    /// GUI-thread webview component — dropped before `_window`.
    viewer_window: vitrine_window::ViewerWindow,
    /// Kept alive to prevent native window destruction — dropped last.
    _window: tao::window::Window,
}

/// Errors from the Vitrine facade.
///
/// Each variant wraps the error from the subsystem that failed, providing
/// enough context to diagnose without reading source code.
#[derive(Debug, thiserror::Error)]
pub enum VitrineError {
    /// The local HTTP server failed to start or encountered an error.
    #[error("server error: {0}")]
    Server(#[from] vitrine_server::ServerError),

    /// A viewer window could not be created or a command could not be sent.
    #[error("window error: {0}")]
    Window(#[from] vitrine_window::WindowError),

    /// The specified [`ViewerId`] does not correspond to an open window.
    #[error("unknown viewer: {0:?}")]
    UnknownViewer(ViewerId),

    /// The internal async runtime could not be created.
    #[error("runtime initialization failed: {0}")]
    Runtime(std::io::Error),
}

impl ViewerManager {
    /// Start the local HTTP server and prepare for opening viewer windows.
    ///
    /// Creates a dedicated tokio runtime for the server, starts it on
    /// `127.0.0.1` with an OS-assigned port, and initializes the platform
    /// event loop for native window creation.
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::Runtime`] if the async runtime cannot start,
    /// or [`VitrineError::Server`] if the HTTP server cannot bind a port.
    pub fn new(config: ServerConfig) -> Result<Self, VitrineError> {
        let runtime = tokio::runtime::Runtime::new().map_err(VitrineError::Runtime)?;
        let server_handle = runtime.block_on(vitrine_server::start(config))?;
        let server_port = server_handle.port();
        let event_loop = tao::event_loop::EventLoop::new();

        Ok(Self {
            viewers: HashMap::new(),
            server_port,
            next_id: 0,
            runtime,
            server_handle: Some(server_handle),
            event_loop,
        })
    }

    /// Open a new viewer window and return its unique identifier.
    ///
    /// Creates a native window via tao and attaches a wry webview that loads
    /// the viewer HTML from the local server. The window is ready to receive
    /// commands once [`ViewerEvent::Ready`] arrives via [`Self::poll_events`].
    ///
    /// Must be called on the main thread (from an Iced update handler).
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::Window`] if the native window or webview
    /// cannot be created.
    pub fn open(&mut self, config: ViewerConfig) -> Result<ViewerId, VitrineError> {
        let id = ViewerId(self.next_id);
        self.next_id += 1;

        let window = tao::window::WindowBuilder::new()
            .with_title(&config.title)
            .with_inner_size(tao::dpi::LogicalSize::new(config.width, config.height))
            .build(&self.event_loop)
            .map_err(|e| {
                VitrineError::Window(vitrine_window::WindowError::WebviewCreation(e.to_string()))
            })?;

        let (viewer_window, handle) =
            vitrine_window::ViewerWindow::new(&window, &config, self.server_port)?;

        self.viewers.insert(
            id,
            ViewerEntry {
                handle,
                viewer_window,
                _window: window,
            },
        );

        Ok(id)
    }

    /// Send a command to a specific viewer window.
    ///
    /// Queues the command and immediately flushes it to the webview's
    /// JavaScript layer. Non-blocking.
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::UnknownViewer`] if `id` does not match an
    /// open window, or [`VitrineError::Window`] if the command fails.
    pub fn send(&self, id: ViewerId, command: ViewerCommand) -> Result<(), VitrineError> {
        let entry = self
            .viewers
            .get(&id)
            .ok_or(VitrineError::UnknownViewer(id))?;
        entry.handle.send(command)?;
        // Flush immediately so the command reaches the webview without
        // waiting for the next poll_events() call.
        entry.viewer_window.process_commands();
        Ok(())
    }

    /// Drain all pending events from all viewer windows.
    ///
    /// Each event is paired with the [`ViewerId`] of the source window.
    /// Also flushes any pending commands to all viewers.
    /// Non-blocking; returns an empty `Vec` if nothing is pending.
    pub fn poll_events(&self) -> Vec<(ViewerId, ViewerEvent)> {
        let mut all_events = Vec::new();
        for (&id, entry) in &self.viewers {
            entry.viewer_window.process_commands();
            for event in entry.handle.poll_events() {
                all_events.push((id, event));
            }
        }
        all_events
    }

    /// Close a specific viewer window.
    ///
    /// Removes the viewer from the manager. The webview and native window
    /// are dropped, and the [`ViewerId`] becomes invalid.
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::UnknownViewer`] if `id` does not match an
    /// open window.
    pub fn close(&mut self, id: ViewerId) -> Result<(), VitrineError> {
        self.viewers
            .remove(&id)
            .ok_or(VitrineError::UnknownViewer(id))?;
        Ok(())
    }

    /// Shut down the viewer subsystem: close all windows and stop the server.
    ///
    /// Consumes the manager. All viewer windows are closed, then the HTTP
    /// server is stopped gracefully.
    pub fn shutdown(mut self) {
        self.viewers.clear();
        if let Some(handle) = self.server_handle.take() {
            self.runtime.block_on(handle.shutdown());
        }
    }

    /// The port the local HTTP server is listening on.
    pub fn server_port(&self) -> u16 {
        self.server_port
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vitrine_error_display_unknown_viewer() {
        let err = VitrineError::UnknownViewer(ViewerId(42));
        assert_eq!(err.to_string(), "unknown viewer: ViewerId(42)");
    }

    #[test]
    fn vitrine_error_display_runtime() {
        let io_err = std::io::Error::new(std::io::ErrorKind::Other, "test error");
        let err = VitrineError::Runtime(io_err);
        let msg = err.to_string();
        assert!(
            msg.contains("runtime initialization failed"),
            "expected prefix in: {msg}"
        );
        assert!(msg.contains("test error"), "expected cause in: {msg}");
    }

    #[test]
    fn vitrine_error_from_server_error() {
        let server_err = vitrine_server::ServerError::Bind(std::io::Error::new(
            std::io::ErrorKind::AddrInUse,
            "port in use",
        ));
        let err: VitrineError = server_err.into();
        assert!(
            matches!(err, VitrineError::Server(_)),
            "expected Server variant, got: {err:?}"
        );
        let msg = err.to_string();
        assert!(msg.contains("server error"), "got: {msg}");
    }

    #[test]
    fn vitrine_error_from_window_error() {
        let window_err = vitrine_window::WindowError::Closed;
        let err: VitrineError = window_err.into();
        assert!(
            matches!(err, VitrineError::Window(_)),
            "expected Window variant, got: {err:?}"
        );
        let msg = err.to_string();
        assert!(msg.contains("window error"), "got: {msg}");
    }
}
