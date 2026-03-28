//! Wry webview lifecycle management, IPC bridge serialization, and embedded
//! HTML/JS asset delivery.
//!
//! This crate owns the native webview window. It hides all wry/tao internals
//! behind a [`ViewerWindow`] handle that accepts [`ViewerCommand`]s and
//! produces [`ViewerEvent`]s through a crossbeam channel.
//!
//! See `ARCHITECTURE.md` §vitrine-window and ADR-003 for design rationale.

use crossbeam_channel::{Receiver, Sender};
use vitrine_types::{ViewerCommand, ViewerConfig, ViewerEvent};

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
/// Covers the three failure modes of the webview lifecycle: creation,
/// communication with a closed window, and command serialization.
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
// ViewerWindow — the public handle to a running webview.
// ---------------------------------------------------------------------------

/// A handle to a running wry webview viewer window.
///
/// Created by [`ViewerWindow::spawn`]. Provides methods for sending commands
/// and receiving events. The window runs on the platform event loop; the
/// handle communicates through crossbeam channels.
pub struct ViewerWindow {
    /// Channel for sending commands (as serialized script strings) to the
    /// event-loop thread, which calls `evaluate_script`.
    command_tx: Sender<String>,
    /// Channel for receiving deserialized events from the IPC handler.
    event_rx: Receiver<ViewerEvent>,
    /// Set to `true` after [`close`](ViewerWindow::close) is called.
    closed: bool,
}

impl ViewerWindow {
    /// Create and display a new viewer window with the given configuration.
    ///
    /// `server_port` is the port of the running local server, used to
    /// construct the initial URL (`http://127.0.0.1:{port}/assets/viewer.html`).
    ///
    /// The window is created on a new thread that owns the tao event loop.
    /// Returns a handle for sending commands and receiving events.
    ///
    /// # Errors
    ///
    /// Returns [`WindowError::WebviewCreation`] if the native webview cannot
    /// be created (e.g., WebView2 not installed on Windows).
    pub fn spawn(config: ViewerConfig, server_port: u16) -> Result<Self, WindowError> {
        use tao::event_loop::EventLoop;
        use tao::window::WindowBuilder;
        use wry::WebViewBuilder;

        let (command_tx, command_rx) = crossbeam_channel::unbounded::<String>();
        let (event_tx, event_rx) = crossbeam_channel::unbounded::<ViewerEvent>();

        let url = format!("http://127.0.0.1:{server_port}/assets/viewer.html");

        // The event loop must run on its own thread. We use a oneshot channel
        // to report whether window creation succeeded before the event loop
        // starts blocking.
        let (init_tx, init_rx) = crossbeam_channel::bounded::<Result<(), WindowError>>(1);

        let title = config.title.clone();
        let width = config.width;
        let height = config.height;
        let dev_tools = config.dev_tools;

        std::thread::spawn(move || {
            let event_loop = EventLoop::new();

            let window = match WindowBuilder::new()
                .with_title(&title)
                .with_inner_size(tao::dpi::LogicalSize::new(width, height))
                .build(&event_loop)
            {
                Ok(w) => w,
                Err(e) => {
                    let _ = init_tx.send(Err(WindowError::WebviewCreation(e.to_string())));
                    return;
                }
            };

            let ipc_event_tx = event_tx.clone();
            let builder = WebViewBuilder::new()
                .with_url(&url)
                .with_ipc_handler(move |msg: wry::http::Request<String>| {
                    let body = msg.body();
                    match parse_ipc_message(body) {
                        Some(event) => {
                            let _ = ipc_event_tx.send(event);
                        }
                        None => {
                            let _ = ipc_event_tx.send(ViewerEvent::Error {
                                message: format!("Malformed IPC message: {body}"),
                            });
                        }
                    }
                })
                .with_devtools(dev_tools);

            let webview = match builder.build(&window) {
                Ok(wv) => wv,
                Err(e) => {
                    let _ = init_tx.send(Err(WindowError::WebviewCreation(e.to_string())));
                    return;
                }
            };

            // Window created successfully — signal the spawning thread.
            let _ = init_tx.send(Ok(()));

            // Run the event loop, processing commands from the channel.
            use tao::event::{Event, WindowEvent};
            use tao::event_loop::ControlFlow;

            event_loop.run(move |event, _, control_flow| {
                *control_flow = ControlFlow::Wait;

                // Drain any pending commands from the Rust side.
                while let Ok(script) = command_rx.try_recv() {
                    let _ = webview.evaluate_script(&script);
                }

                if let Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } = event
                {
                    *control_flow = ControlFlow::Exit;
                }
            });
        });

        // Wait for the window creation result.
        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                command_tx,
                event_rx,
                closed: false,
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(WindowError::WebviewCreation(
                "Window thread terminated before initialization".to_string(),
            )),
        }
    }

    /// Send a command to the viewer's JavaScript layer.
    ///
    /// Serializes the command to JSON and dispatches it via the webview's
    /// `evaluate_script`. Non-blocking — the script is queued for execution
    /// on the event-loop thread.
    ///
    /// # Errors
    ///
    /// Returns [`WindowError::Closed`] if the window has been closed, or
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

    /// Close the viewer window and release its resources.
    ///
    /// After calling this, [`send`](ViewerWindow::send) will return
    /// [`WindowError::Closed`]. The underlying webview and tao window
    /// are dropped when the event-loop thread exits.
    pub fn close(mut self) {
        self.closed = true;
        // Dropping command_tx causes the event loop to stop receiving
        // commands. The window closes when the user closes it or when
        // the event loop detects the channel is disconnected.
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
        // Trigger a real serde_json error by deserializing invalid JSON.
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

        // Extract the JSON from inside handleCommand(...)
        let json_str = script
            .strip_prefix("handleCommand(")
            .and_then(|s| s.strip_suffix(')'))
            .expect("script should have handleCommand(...) wrapper");

        // Verify the JSON round-trips back to ViewerCommand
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
}
