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
    ColumnType, ImageSetEntry, ImageSource, MetadataEntry, MetadataSection, Overlay,
    OverlayGeometry, OverlayStyle, PdfMode, Region, TableColumn, TableColumnState, TableConfig,
    TableRow, ViewerCommand, ViewerConfig, ViewerEvent, ViewerId,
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
}

/// How the viewer's webview is hosted — standalone window or embedded child view.
///
/// Determines what the webview is attached to and what cleanup happens on drop.
enum ViewerHost {
    /// Standalone native window (created by [`ViewerManager::open`]).
    Window(vitrine_window::NativeWindow),
    /// Child view embedded in the host app's window (created by
    /// [`ViewerManager::open_embedded`]).
    Embedded(vitrine_window::EmbeddedView),
}

/// Groups the host view/window, webview, and communication handle for one viewer.
///
/// Field declaration order determines drop order: handle first, then webview,
/// then host. The webview must be dropped before the window or view it is
/// attached to.
struct ViewerEntry {
    /// Thread-safe handle for command/event communication.
    handle: vitrine_window::ViewerHandle,
    /// GUI-thread webview component — dropped before `_host`.
    viewer_window: vitrine_window::ViewerWindow,
    /// Platform-native window or embedded view — dropped last to prevent
    /// destruction before the webview is released.
    _host: ViewerHost,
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
    /// Creates a dedicated tokio runtime for the server and starts it on
    /// `127.0.0.1` with an OS-assigned port.
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::Runtime`] if the async runtime cannot start,
    /// or [`VitrineError::Server`] if the HTTP server cannot bind a port.
    pub fn new(config: ServerConfig) -> Result<Self, VitrineError> {
        let runtime = tokio::runtime::Runtime::new().map_err(VitrineError::Runtime)?;
        let server_handle = runtime.block_on(vitrine_server::start(config))?;
        let server_port = server_handle.port();

        Ok(Self {
            viewers: HashMap::new(),
            server_port,
            next_id: 0,
            runtime,
            server_handle: Some(server_handle),
        })
    }

    /// Open a new viewer window and return its unique identifier.
    ///
    /// Creates a platform-native window and attaches a wry webview that loads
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

        let native_window = vitrine_window::create_native_window(
            &config.title,
            config.width,
            config.height,
            config.x,
            config.y,
        )?;

        let (viewer_window, handle) =
            vitrine_window::ViewerWindow::new(&native_window, &config, self.server_port)?;

        self.viewers.insert(
            id,
            ViewerEntry {
                handle,
                viewer_window,
                _host: ViewerHost::Window(native_window),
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

    /// Reposition an open viewer window on screen.
    ///
    /// Coordinates use the platform's native coordinate system (macOS:
    /// bottom-left origin). On unsupported platforms the call is a no-op
    /// on the window side.
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::UnknownViewer`] if `id` does not correspond
    /// to an open window.
    pub fn set_window_position(
        &mut self,
        id: ViewerId,
        x: i32,
        y: i32,
    ) -> Result<(), VitrineError> {
        let entry = self
            .viewers
            .get(&id)
            .ok_or(VitrineError::UnknownViewer(id))?;
        if let ViewerHost::Window(ref window) = entry._host {
            window.set_position(x, y);
        }
        Ok(())
    }

    /// Resize an open viewer window's content area.
    ///
    /// The title bar (if present) is not included in the height. On
    /// unsupported platforms the call is a no-op on the window side.
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::UnknownViewer`] if `id` does not correspond
    /// to an open window.
    pub fn set_window_size(
        &mut self,
        id: ViewerId,
        width: u32,
        height: u32,
    ) -> Result<(), VitrineError> {
        let entry = self
            .viewers
            .get(&id)
            .ok_or(VitrineError::UnknownViewer(id))?;
        if let ViewerHost::Window(ref window) = entry._host {
            window.set_size(width, height);
        }
        Ok(())
    }

    /// Open a viewer embedded as a child view within an existing window.
    ///
    /// The webview renders inside the host window at the position specified
    /// by `config.x`/`config.y` (defaulting to origin) and size
    /// `config.width`/`config.height`. It moves with the parent window
    /// automatically. Use [`set_embedded_frame`] and [`set_embedded_hidden`]
    /// to reposition or show/hide the embedded view.
    ///
    /// Returns the same [`ViewerId`] used for commands and events — all
    /// [`ViewerCommand`]/[`ViewerEvent`] types work identically for
    /// embedded and standalone viewers.
    ///
    /// Must be called on the main thread (from an Iced update handler).
    ///
    /// [`set_embedded_frame`]: ViewerManager::set_embedded_frame
    /// [`set_embedded_hidden`]: ViewerManager::set_embedded_hidden
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::Window`] if the embedded view or webview
    /// cannot be created.
    pub fn open_embedded<W: raw_window_handle::HasWindowHandle>(
        &mut self,
        parent: &W,
        config: ViewerConfig,
    ) -> Result<ViewerId, VitrineError> {
        let id = ViewerId(self.next_id);
        self.next_id += 1;

        let embedded_view = vitrine_window::EmbeddedView::new(
            parent,
            config.x.unwrap_or(0),
            config.y.unwrap_or(0),
            config.width,
            config.height,
        )?;

        let (viewer_window, handle) =
            vitrine_window::ViewerWindow::new(&embedded_view, &config, self.server_port)?;

        self.viewers.insert(
            id,
            ViewerEntry {
                handle,
                viewer_window,
                _host: ViewerHost::Embedded(embedded_view),
            },
        );

        Ok(id)
    }

    /// Reposition and resize an embedded viewer within its parent window.
    ///
    /// Coordinates are relative to the parent content view's origin
    /// (bottom-left on macOS). No-op if the viewer was opened with
    /// [`open`](ViewerManager::open) (standalone window).
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::UnknownViewer`] if `id` does not correspond
    /// to an open viewer.
    pub fn set_embedded_frame(
        &mut self,
        id: ViewerId,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Result<(), VitrineError> {
        let entry = self
            .viewers
            .get(&id)
            .ok_or(VitrineError::UnknownViewer(id))?;
        if let ViewerHost::Embedded(ref view) = entry._host {
            view.set_frame(x, y, width, height);
        }
        Ok(())
    }

    /// Show or hide an embedded viewer.
    ///
    /// When hidden, the webview is invisible but preserves all state
    /// (scroll position, JavaScript state, etc.). No-op if the viewer
    /// was opened with [`open`](ViewerManager::open) (standalone window).
    ///
    /// # Errors
    ///
    /// Returns [`VitrineError::UnknownViewer`] if `id` does not correspond
    /// to an open viewer.
    pub fn set_embedded_hidden(&mut self, id: ViewerId, hidden: bool) -> Result<(), VitrineError> {
        let entry = self
            .viewers
            .get(&id)
            .ok_or(VitrineError::UnknownViewer(id))?;
        if let ViewerHost::Embedded(ref view) = entry._host {
            view.set_hidden(hidden);
        }
        Ok(())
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

    // Window position/size tests require a running ViewerManager, which
    // needs a platform display (macOS) and a running server. Marked
    // #[ignore] for CI environments without a display server.

    #[test]
    #[ignore = "requires platform display and running server"]
    fn set_window_position_unknown_viewer_returns_error() {
        let mut mgr = ViewerManager::new(vitrine_server::ServerConfig {
            image_directory: std::path::PathBuf::from("."),
            cache_dir: None,
        })
        .expect("server should start");

        let bogus_id = ViewerId(9999);
        let result = mgr.set_window_position(bogus_id, 100, 200);
        match result {
            Err(VitrineError::UnknownViewer(id)) => {
                assert_eq!(id, bogus_id, "error should carry the bogus id");
            }
            other => panic!("expected UnknownViewer error, got: {other:?}"),
        }
        mgr.shutdown();
    }

    #[test]
    #[ignore = "requires platform display and running server"]
    fn set_embedded_frame_unknown_viewer_returns_error() {
        let mut mgr = ViewerManager::new(vitrine_server::ServerConfig {
            image_directory: std::path::PathBuf::from("."),
            cache_dir: None,
        })
        .expect("server should start");

        let bogus_id = ViewerId(9999);
        let result = mgr.set_embedded_frame(bogus_id, 0, 0, 400, 300);
        match result {
            Err(VitrineError::UnknownViewer(id)) => {
                assert_eq!(id, bogus_id, "error should carry the bogus id");
            }
            other => panic!("expected UnknownViewer error, got: {other:?}"),
        }
        mgr.shutdown();
    }

    #[test]
    #[ignore = "requires platform display and running server"]
    fn set_embedded_hidden_unknown_viewer_returns_error() {
        let mut mgr = ViewerManager::new(vitrine_server::ServerConfig {
            image_directory: std::path::PathBuf::from("."),
            cache_dir: None,
        })
        .expect("server should start");

        let bogus_id = ViewerId(9999);
        let result = mgr.set_embedded_hidden(bogus_id, true);
        match result {
            Err(VitrineError::UnknownViewer(id)) => {
                assert_eq!(id, bogus_id, "error should carry the bogus id");
            }
            other => panic!("expected UnknownViewer error, got: {other:?}"),
        }
        mgr.shutdown();
    }

    #[test]
    #[ignore = "requires platform display and running server"]
    fn set_window_size_unknown_viewer_returns_error() {
        let mut mgr = ViewerManager::new(vitrine_server::ServerConfig {
            image_directory: std::path::PathBuf::from("."),
            cache_dir: None,
        })
        .expect("server should start");

        let bogus_id = ViewerId(9999);
        let result = mgr.set_window_size(bogus_id, 800, 600);
        match result {
            Err(VitrineError::UnknownViewer(id)) => {
                assert_eq!(id, bogus_id, "error should carry the bogus id");
            }
            other => panic!("expected UnknownViewer error, got: {other:?}"),
        }
        mgr.shutdown();
    }
}
