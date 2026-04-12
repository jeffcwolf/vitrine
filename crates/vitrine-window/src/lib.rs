//! Wry webview lifecycle management, IPC bridge serialization, and embedded
//! HTML/JS asset delivery.
//!
//! This crate owns the [`wry::WebView`] but **not** the platform event loop.
//! The caller creates a window (using tao, winit, or any windowing library)
//! and passes its handle to [`ViewerWindow::new`]. The caller retains ownership
//! of the event loop and is responsible for driving it.
//!
//! Communication with the webview happens through two structs:
//!
//! - [`ViewerWindow`] — lives on the GUI thread, holds the `WebView`, and
//!   processes queued commands via [`ViewerWindow::process_commands`].
//! - [`ViewerHandle`] — thread-safe handle for sending commands and receiving
//!   events from any thread.
//!
//! See `ARCHITECTURE.md` §vitrine-window and ADR-003 for design rationale.

use crossbeam_channel::{Receiver, Sender};
use vitrine_types::{ViewerCommand, ViewerConfig, ViewerEvent};

mod native_window;
pub use native_window::EmbeddedView;
pub use native_window::NativeWindow;
pub use native_window::create_native_window;

// ---------------------------------------------------------------------------
// Embedded assets — compiled into the binary from the `assets/` directory.
// The server serves these over HTTP; they are embedded here so the crate
// can verify their presence at compile time and for potential future use
// in custom-protocol fallback.
// ---------------------------------------------------------------------------

/// The main viewer HTML page, loaded by the webview on startup.
pub(crate) const VIEWER_HTML: &str = include_str!("../../../assets/viewer.html");

/// The IPC bridge JavaScript, mediating Rust↔JS communication.
pub(crate) const BRIDGE_JS: &str = include_str!("../../../assets/bridge.js");

/// The viewer stylesheet.
pub(crate) const VIEWER_CSS: &str = include_str!("../../../assets/viewer.css");

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Errors from viewer window operations.
///
/// Covers the failure modes of the webview lifecycle: creation,
/// communication with a closed window, command serialization, and
/// script evaluation.
#[derive(Debug, thiserror::Error)]
pub enum WindowError {
    /// The native webview could not be created (e.g., WebView2 not installed
    /// on Windows, or missing webkit2gtk on Linux).
    #[error("Webview creation failed: {0}")]
    WebviewCreation(String),

    /// The window has already been closed; commands can no longer be sent.
    #[error("Window has been closed")]
    Closed,

    /// Failed to serialize a [`ViewerCommand`] to JSON for dispatch.
    #[error("Command serialization failed: {0}")]
    Serialization(#[from] serde_json::Error),

    /// The JavaScript `evaluate_script` call failed.
    #[error("Script evaluation failed: {0}")]
    ScriptEvaluation(String),
}

// ---------------------------------------------------------------------------
// IPC formatting helpers — pure functions, fully testable without a window.
// ---------------------------------------------------------------------------

/// Wrap a [`ViewerCommand`] as a JavaScript expression that calls
/// `handleCommand(...)` in the webview.
///
/// Returns the script string ready for `webview.evaluate_script()`.
pub(crate) fn wrap_command_as_script(command: &ViewerCommand) -> Result<String, WindowError> {
    let json = serde_json::to_string(command)?;
    Ok(format!("handleCommand({json})"))
}

/// Parse a raw IPC message string (from `window.ipc.postMessage`) into a
/// [`ViewerEvent`].
///
/// Returns `None` if the message is not valid JSON or does not match any
/// known event variant. The caller should convert `None` into an
/// `Error` event rather than panicking.
pub(crate) fn parse_ipc_message(raw: &str) -> Option<ViewerEvent> {
    serde_json::from_str(raw).ok()
}

// ---------------------------------------------------------------------------
// ViewerWindow — the GUI-thread owner of the WebView.
// ---------------------------------------------------------------------------

/// The GUI-thread side of a viewer webview.
///
/// Holds the [`wry::WebView`] and a command receiver. **Not `Send`** — this
/// struct must remain on the thread that created it, which must be the
/// platform GUI thread.
///
/// Created by [`ViewerWindow::new`], which also returns a [`ViewerHandle`]
/// for cross-thread communication.
pub struct ViewerWindow {
    /// The wry webview instance attached to the caller's window.
    webview: wry::WebView,
    /// Receives serialized command scripts queued by [`ViewerHandle::send`].
    command_rx: Receiver<String>,
}

impl ViewerWindow {
    /// Attach a webview to an existing window and set up IPC channels.
    ///
    /// `window` must implement `HasWindowHandle` (satisfied by tao, winit,
    /// or any raw-window-handle 0.6 compatible windowing library).
    /// `server_port` is the port of the running local server, used to
    /// construct the initial URL for the webview.
    ///
    /// Returns `(ViewerWindow, ViewerHandle)`: the GUI-thread component
    /// and a thread-safe handle for sending commands and receiving events.
    ///
    /// # Errors
    ///
    /// Returns [`WindowError::WebviewCreation`] if the native webview
    /// cannot be created.
    pub fn new<W>(
        window: &W,
        config: &ViewerConfig,
        server_port: u16,
    ) -> Result<(Self, ViewerHandle), WindowError>
    where
        W: raw_window_handle::HasWindowHandle,
    {
        use wry::WebViewBuilder;

        let (command_tx, command_rx) = crossbeam_channel::unbounded::<String>();
        let (event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let url = format!("http://127.0.0.1:{server_port}/assets/viewer.html");

        let webview = WebViewBuilder::new()
            .with_url(&url)
            .with_ipc_handler(move |msg: wry::http::Request<String>| {
                let body = msg.body();
                match parse_ipc_message(body) {
                    Some(event) => {
                        let _ = event_tx.send(event);
                    }
                    None => {
                        let _ = event_tx.send(ViewerEvent::Error {
                            message: format!("Malformed IPC message: {body}"),
                        });
                    }
                }
            })
            .with_devtools(config.dev_tools)
            .build(window)
            .map_err(|e| WindowError::WebviewCreation(e.to_string()))?;

        let viewer = Self {
            webview,
            command_rx,
        };

        let handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: false,
        };

        Ok((viewer, handle))
    }

    /// Attach a webview as a child view within an existing window.
    ///
    /// Unlike [`new`](Self::new) which creates a full-window webview,
    /// this creates a positioned child webview using
    /// `wry::WebViewBuilder::build_as_child`. The webview appears at the
    /// position and size specified in `config` rather than filling the
    /// entire window.
    ///
    /// Use [`set_bounds`](Self::set_bounds) to reposition and
    /// [`set_visible`](Self::set_visible) to show/hide the child webview.
    ///
    /// # Errors
    ///
    /// Returns [`WindowError::WebviewCreation`] if the native webview
    /// cannot be created.
    pub fn new_as_child<W>(
        window: &W,
        config: &ViewerConfig,
        server_port: u16,
    ) -> Result<(Self, ViewerHandle), WindowError>
    where
        W: raw_window_handle::HasWindowHandle,
    {
        use wry::WebViewBuilder;
        use wry::dpi::{LogicalPosition, LogicalSize};

        let (command_tx, command_rx) = crossbeam_channel::unbounded::<String>();
        let (event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let url = format!("http://127.0.0.1:{server_port}/assets/viewer.html");

        let webview = WebViewBuilder::new()
            .with_url(&url)
            .with_ipc_handler(move |msg: wry::http::Request<String>| {
                let body = msg.body();
                match parse_ipc_message(body) {
                    Some(event) => {
                        let _ = event_tx.send(event);
                    }
                    None => {
                        let _ = event_tx.send(ViewerEvent::Error {
                            message: format!("Malformed IPC message: {body}"),
                        });
                    }
                }
            })
            .with_devtools(config.dev_tools)
            .with_bounds(wry::Rect {
                position: LogicalPosition::new(
                    config.x.unwrap_or(0) as f64,
                    config.y.unwrap_or(0) as f64,
                )
                .into(),
                size: LogicalSize::new(config.width as f64, config.height as f64).into(),
            })
            .build_as_child(window)
            .map_err(|e| WindowError::WebviewCreation(e.to_string()))?;

        let viewer = Self {
            webview,
            command_rx,
        };

        let handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: false,
        };

        Ok((viewer, handle))
    }

    /// Reposition and resize the webview. Only effective for child webviews
    /// created via [`new_as_child`](Self::new_as_child).
    pub fn set_bounds(&self, x: i32, y: i32, width: u32, height: u32) {
        use wry::dpi::{LogicalPosition, LogicalSize};
        let _ = self.webview.set_bounds(wry::Rect {
            position: LogicalPosition::new(x as f64, y as f64).into(),
            size: LogicalSize::new(width as f64, height as f64).into(),
        });
    }

    /// Show or hide the webview. Only effective for child webviews
    /// created via [`new_as_child`](Self::new_as_child).
    pub fn set_visible(&self, visible: bool) {
        let _ = self.webview.set_visible(visible);
    }

    /// Execute all pending commands queued by [`ViewerHandle::send`].
    ///
    /// Must be called on the GUI thread, typically inside the platform
    /// event loop callback. Each queued command string is passed to
    /// `webview.evaluate_script()`.
    pub fn process_commands(&self) {
        while let Ok(script) = self.command_rx.try_recv() {
            let _ = self.webview.evaluate_script(&script);
        }
    }
}

// ---------------------------------------------------------------------------
// ViewerHandle — the thread-safe communication handle.
// ---------------------------------------------------------------------------

/// Thread-safe handle for sending commands to and receiving events from
/// a [`ViewerWindow`].
///
/// `Send + Sync` — can be moved to any thread. Created alongside
/// [`ViewerWindow`] by [`ViewerWindow::new`].
pub struct ViewerHandle {
    /// Sends serialized command scripts to the [`ViewerWindow`] for execution.
    command_tx: Sender<String>,
    /// Receives deserialized events from the webview's IPC handler.
    event_rx: Receiver<ViewerEvent>,
    /// Set to `true` after [`ViewerHandle::close`] is called.
    closed: bool,
}

impl ViewerHandle {
    /// Send a command to the viewer's JavaScript layer.
    ///
    /// Serializes the command to JSON and queues it for execution by
    /// [`ViewerWindow::process_commands`]. Non-blocking.
    ///
    /// # Errors
    ///
    /// Returns [`WindowError::Closed`] if the handle has been closed, or
    /// [`WindowError::Serialization`] if the command cannot be serialized.
    pub fn send(&self, command: ViewerCommand) -> Result<(), WindowError> {
        if self.closed {
            return Err(WindowError::Closed);
        }
        let script = wrap_command_as_script(&command)?;
        self.command_tx
            .send(script)
            .map_err(|_| WindowError::Closed)
    }

    /// Drain all pending events from the viewer.
    ///
    /// Returns events that have arrived since the last call. Non-blocking;
    /// returns an empty `Vec` if no events are pending.
    pub fn poll_events(&self) -> Vec<ViewerEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.event_rx.try_recv() {
            events.push(event);
        }
        events
    }

    /// Mark this handle as closed.
    ///
    /// After calling this, [`send`](ViewerHandle::send) will return
    /// [`WindowError::Closed`]. Dropping the command sender signals the
    /// [`ViewerWindow`] that no more commands will arrive.
    pub fn close(mut self) {
        self.closed = true;
        drop(self.command_tx);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use vitrine_types::ImageSource;

    // --- WindowError display ---

    #[test]
    fn window_error_display_webview_creation() {
        let err = WindowError::WebviewCreation("missing WebView2".to_string());
        let msg = err.to_string();
        assert!(
            msg.contains("Webview creation failed"),
            "expected 'Webview creation failed' in: {msg}"
        );
        assert!(msg.contains("missing WebView2"), "expected cause in: {msg}");
    }

    #[test]
    fn window_error_display_closed() {
        let err = WindowError::Closed;
        assert_eq!(err.to_string(), "Window has been closed");
    }

    #[test]
    fn window_error_display_serialization() {
        let serde_err = serde_json::from_str::<ViewerEvent>("not json").unwrap_err();
        let err = WindowError::Serialization(serde_err);
        let msg = err.to_string();
        assert!(
            msg.contains("Command serialization failed"),
            "expected prefix in: {msg}"
        );
    }

    #[test]
    fn window_error_display_script_evaluation() {
        let err = WindowError::ScriptEvaluation("eval failed".to_string());
        let msg = err.to_string();
        assert!(
            msg.contains("Script evaluation failed"),
            "expected prefix in: {msg}"
        );
    }

    // --- Asset embedding ---

    #[test]
    fn embedded_viewer_html_is_non_empty() {
        assert!(
            !VIEWER_HTML.is_empty(),
            "viewer.html should be embedded and non-empty"
        );
    }

    #[test]
    fn embedded_bridge_js_is_non_empty() {
        assert!(
            !BRIDGE_JS.is_empty(),
            "bridge.js should be embedded and non-empty"
        );
    }

    #[test]
    fn embedded_viewer_css_is_non_empty() {
        assert!(
            !VIEWER_CSS.is_empty(),
            "viewer.css should be embedded and non-empty"
        );
    }

    #[test]
    fn embedded_viewer_html_contains_osd_script_tag() {
        assert!(
            VIEWER_HTML.contains("openseadragon"),
            "viewer.html should reference OpenSeadragon"
        );
    }

    #[test]
    fn embedded_viewer_html_loads_bridge_after_osd() {
        let osd_pos = VIEWER_HTML
            .find("openseadragon.min.js")
            .expect("viewer.html should include openseadragon.min.js");
        let bridge_pos = VIEWER_HTML
            .find("bridge.js")
            .expect("viewer.html should include bridge.js");
        assert!(
            bridge_pos > osd_pos,
            "bridge.js must load after openseadragon.min.js"
        );
    }

    // --- IPC message formatting ---

    #[test]
    fn wrap_command_produces_handle_command_call() {
        let cmd = ViewerCommand::LoadImage {
            source: ImageSource::Iiif {
                info_json_url: "https://example.com/info.json".to_string(),
            },
        };
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert!(
            script.starts_with("handleCommand("),
            "script should start with handleCommand(: {script}"
        );
        assert!(script.ends_with(')'), "script should end with ): {script}");
    }

    #[test]
    fn wrap_command_contains_type_tag() {
        let cmd = ViewerCommand::LoadImage {
            source: ImageSource::Iiif {
                info_json_url: "https://example.com/info.json".to_string(),
            },
        };
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert!(
            script.contains("\"type\":\"LoadImage\""),
            "script should contain type tag: {script}"
        );
    }

    #[test]
    fn wrap_command_close_produces_valid_script() {
        let cmd = ViewerCommand::Close;
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert_eq!(script, "handleCommand({\"type\":\"Close\"})");
    }

    // --- IPC message parsing ---

    #[test]
    fn parse_ipc_message_ready_event() {
        let raw = r#"{"type":"Ready"}"#;
        let event = parse_ipc_message(raw).expect("should parse Ready event");
        assert!(
            matches!(event, ViewerEvent::Ready),
            "expected Ready, got: {event:?}"
        );
    }

    #[test]
    fn parse_ipc_message_error_event() {
        let raw = r#"{"type":"Error","message":"something broke"}"#;
        let event = parse_ipc_message(raw).expect("should parse Error event");
        match event {
            ViewerEvent::Error { message } => {
                assert_eq!(message, "something broke");
            }
            other => panic!("expected Error event, got: {other:?}"),
        }
    }

    #[test]
    fn parse_ipc_message_image_loaded_event() {
        let raw = r#"{"type":"ImageLoaded","width":1920,"height":1080}"#;
        let event = parse_ipc_message(raw).expect("should parse ImageLoaded event");
        match event {
            ViewerEvent::ImageLoaded { width, height } => {
                assert_eq!(width, 1920);
                assert_eq!(height, 1080);
            }
            other => panic!("expected ImageLoaded event, got: {other:?}"),
        }
    }

    #[test]
    fn parse_ipc_message_returns_none_for_garbage() {
        assert!(
            parse_ipc_message("not json at all").is_none(),
            "garbage input should return None"
        );
    }

    #[test]
    fn parse_ipc_message_returns_none_for_unknown_type() {
        let raw = r#"{"type":"UnknownEventType"}"#;
        assert!(
            parse_ipc_message(raw).is_none(),
            "unknown event type should return None"
        );
    }

    #[test]
    fn parse_ipc_message_returns_none_for_empty_string() {
        assert!(
            parse_ipc_message("").is_none(),
            "empty string should return None"
        );
    }

    // --- Round-trip: command → script → extractable JSON ---

    #[test]
    fn command_round_trip_json_is_valid() {
        let cmd = ViewerCommand::NavigateTo {
            region: vitrine_types::Region {
                x: 0.1,
                y: 0.2,
                w: 0.3,
                h: 0.4,
            },
            zoom: Some(2.0),
        };
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");

        let json_str = script
            .strip_prefix("handleCommand(")
            .and_then(|s| s.strip_suffix(')'))
            .expect("script should have handleCommand(...) wrapper");

        let parsed: ViewerCommand =
            serde_json::from_str(json_str).expect("extracted JSON should deserialize back");
        match parsed {
            ViewerCommand::NavigateTo { region, zoom } => {
                assert!((region.x - 0.1).abs() < f64::EPSILON);
                assert!((region.y - 0.2).abs() < f64::EPSILON);
                assert!((region.w - 0.3).abs() < f64::EPSILON);
                assert!((region.h - 0.4).abs() < f64::EPSILON);
                assert_eq!(zoom, Some(2.0));
            }
            other => panic!("expected NavigateTo, got: {other:?}"),
        }
    }

    // --- ViewerHandle channel tests ---

    #[test]
    fn viewer_handle_send_queues_command_for_processing() {
        let (command_tx, command_rx) = crossbeam_channel::unbounded::<String>();
        let (_event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: false,
        };

        let cmd = ViewerCommand::Close;
        handle.send(cmd).expect("send should succeed");

        let queued = command_rx
            .try_recv()
            .expect("command should be queued on the channel");
        assert!(
            queued.contains("handleCommand("),
            "queued script should contain handleCommand call: {queued}"
        );
    }

    #[test]
    fn viewer_handle_poll_events_drains_channel() {
        let (command_tx, _command_rx) = crossbeam_channel::unbounded::<String>();
        let (event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: false,
        };

        event_tx.send(ViewerEvent::Ready).unwrap();
        event_tx
            .send(ViewerEvent::Error {
                message: "test".to_string(),
            })
            .unwrap();

        let events = handle.poll_events();
        assert_eq!(events.len(), 2, "should drain both events");
        assert!(
            matches!(events[0], ViewerEvent::Ready),
            "first event should be Ready"
        );
    }

    #[test]
    fn viewer_handle_send_after_close_returns_closed_error() {
        let (command_tx, _command_rx) = crossbeam_channel::unbounded::<String>();
        let (_event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let mut handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: true,
        };
        // Manually set closed since we can't call close() (it consumes self)
        handle.closed = true;

        let result = handle.send(ViewerCommand::Close);
        assert!(
            matches!(result, Err(WindowError::Closed)),
            "send after close should return Closed error: {result:?}"
        );
    }

    #[test]
    fn viewer_handle_poll_events_returns_empty_when_no_events() {
        let (command_tx, _command_rx) = crossbeam_channel::unbounded::<String>();
        let (_event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: false,
        };

        let events = handle.poll_events();
        assert!(events.is_empty(), "should return empty vec when no events");
    }

    // --- Overlay command serialization ---

    #[test]
    fn wrap_command_add_overlay_contains_geometry() {
        let cmd = ViewerCommand::AddOverlay(vitrine_types::Overlay {
            id: "rect-1".to_string(),
            group: Some("annotations".to_string()),
            geometry: vitrine_types::OverlayGeometry::Rect {
                region: vitrine_types::Region {
                    x: 0.1,
                    y: 0.1,
                    w: 0.3,
                    h: 0.3,
                },
            },
            style: vitrine_types::OverlayStyle {
                stroke_color: "#ff0000".to_string(),
                fill_color: None,
                stroke_width: 2.0,
            },
            label: None,
            data: None,
            interactive: true,
        });
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert!(
            script.contains("\"type\":\"AddOverlay\""),
            "script should contain AddOverlay type tag: {script}"
        );
        assert!(
            script.contains("\"id\":\"rect-1\""),
            "script should contain overlay id: {script}"
        );
        assert!(
            script.contains("\"Rect\""),
            "script should contain geometry type: {script}"
        );
    }

    #[test]
    fn wrap_command_clear_overlays_with_group() {
        let cmd = ViewerCommand::ClearOverlays {
            group: Some("annotations".to_string()),
        };
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert!(
            script.contains("\"type\":\"ClearOverlays\""),
            "script should contain ClearOverlays type tag: {script}"
        );
        assert!(
            script.contains("\"annotations\""),
            "script should contain group name: {script}"
        );
    }

    #[test]
    fn wrap_command_add_overlays_contains_array() {
        let cmd = ViewerCommand::AddOverlays {
            overlays: vec![vitrine_types::Overlay {
                id: "o1".to_string(),
                group: None,
                geometry: vitrine_types::OverlayGeometry::Circle {
                    cx: 0.5,
                    cy: 0.5,
                    r: 0.1,
                },
                style: vitrine_types::OverlayStyle {
                    stroke_color: "#0000ff".to_string(),
                    fill_color: None,
                    stroke_width: 1.0,
                },
                label: None,
                data: None,
                interactive: false,
            }],
        };
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert!(
            script.contains("\"type\":\"AddOverlays\""),
            "script should contain AddOverlays type tag: {script}"
        );
        assert!(
            script.contains("\"o1\""),
            "script should contain overlay id: {script}"
        );
    }

    #[test]
    fn wrap_command_highlight_region_contains_color() {
        let cmd = ViewerCommand::HighlightRegion {
            region: vitrine_types::Region {
                x: 0.2,
                y: 0.2,
                w: 0.5,
                h: 0.5,
            },
            color: "rgba(255,255,0,0.5)".to_string(),
            duration_ms: Some(1000),
        };
        let script = wrap_command_as_script(&cmd).expect("serialization should succeed");
        assert!(
            script.contains("\"type\":\"HighlightRegion\""),
            "script should contain HighlightRegion type tag: {script}"
        );
        assert!(
            script.contains("rgba(255,255,0,0.5)"),
            "script should contain color: {script}"
        );
    }

    // --- Overlay event parsing ---

    #[test]
    fn parse_ipc_message_overlay_clicked() {
        let raw = r#"{"type":"OverlayClicked","id":"rect-1","data":{"note":"test"}}"#;
        let event = parse_ipc_message(raw).expect("should parse OverlayClicked event");
        match event {
            ViewerEvent::OverlayClicked { id, data } => {
                assert_eq!(id, "rect-1");
                assert!(data.is_some(), "data should be present");
            }
            other => panic!("expected OverlayClicked, got: {other:?}"),
        }
    }

    #[test]
    fn parse_ipc_message_overlay_clicked_without_data() {
        let raw = r#"{"type":"OverlayClicked","id":"rect-1","data":null}"#;
        let event = parse_ipc_message(raw).expect("should parse OverlayClicked event");
        match event {
            ViewerEvent::OverlayClicked { id, data } => {
                assert_eq!(id, "rect-1");
                assert!(data.is_none(), "data should be None for null");
            }
            other => panic!("expected OverlayClicked, got: {other:?}"),
        }
    }

    #[test]
    fn parse_ipc_message_region_selected() {
        let raw = r#"{"type":"RegionSelected","region":{"x":0.1,"y":0.2,"w":0.3,"h":0.4}}"#;
        let event = parse_ipc_message(raw).expect("should parse RegionSelected event");
        match event {
            ViewerEvent::RegionSelected { region } => {
                assert!((region.x - 0.1).abs() < f64::EPSILON);
                assert!((region.y - 0.2).abs() < f64::EPSILON);
                assert!((region.w - 0.3).abs() < f64::EPSILON);
                assert!((region.h - 0.4).abs() < f64::EPSILON);
            }
            other => panic!("expected RegionSelected, got: {other:?}"),
        }
    }

    #[test]
    fn parse_ipc_message_viewport_changed() {
        let raw =
            r#"{"type":"ViewportChanged","bounds":{"x":0.0,"y":0.0,"w":1.0,"h":1.0},"zoom":2.5}"#;
        let event = parse_ipc_message(raw).expect("should parse ViewportChanged event");
        match event {
            ViewerEvent::ViewportChanged { bounds, zoom } => {
                assert!((bounds.x).abs() < f64::EPSILON);
                assert!((bounds.w - 1.0).abs() < f64::EPSILON);
                assert!((zoom - 2.5).abs() < f64::EPSILON);
            }
            other => panic!("expected ViewportChanged, got: {other:?}"),
        }
    }

    #[test]
    fn viewer_handle_send_returns_closed_when_receiver_dropped() {
        let (command_tx, command_rx) = crossbeam_channel::unbounded::<String>();
        let (_event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        // Drop the receiver to simulate ViewerWindow being dropped
        drop(command_rx);

        let handle = ViewerHandle {
            command_tx,
            event_rx,
            closed: false,
        };

        let result = handle.send(ViewerCommand::Close);
        assert!(
            matches!(result, Err(WindowError::Closed)),
            "send with dropped receiver should return Closed: {result:?}"
        );
    }
}
