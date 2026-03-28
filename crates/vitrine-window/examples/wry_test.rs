//! Manual verification binary for the vitrine-window webview integration.
//!
//! This binary opens a native viewer window backed by wry/tao, starts
//! the vitrine-server, and exercises the IPC bridge. It is NOT an
//! automated test — it requires a display server and human observation.
//!
//! # Usage
//!
//! ```sh
//! cargo run -p vitrine-window --example wry_test -- /path/to/test/image.jpg
//! ```
//!
//! # What it does
//!
//! 1. Starts the vitrine-server in the directory containing the given image.
//! 2. Creates a `ViewerWindow` pointed at the server.
//! 3. Waits for the `Ready` event from the bridge.
//! 4. Sends a `LoadImage` command with the given file as `LocalDirect`.
//! 5. Prints all received events to stdout.
//! 6. Runs until the window is closed by the user.
//!
//! # Requirements
//!
//! - A machine with a display (macOS, Windows, or Linux with X11/Wayland).
//! - On Linux: `libwebkit2gtk-4.1-dev` must be installed.
//! - A test image file (JPEG, PNG, or TIFF).

use std::path::PathBuf;
use std::time::Duration;

use vitrine_types::{ImageSource, ViewerCommand, ViewerConfig, ViewerEvent};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: wry_test <path/to/image>");
        eprintln!("Opens a viewer window displaying the given image.");
        std::process::exit(1);
    }

    let image_path = PathBuf::from(&args[1]);
    if !image_path.exists() {
        eprintln!("Error: file not found: {}", image_path.display());
        std::process::exit(1);
    }

    let image_dir = image_path
        .parent()
        .expect("image path should have a parent directory")
        .to_path_buf();

    let filename = image_path
        .file_name()
        .expect("image path should have a filename")
        .to_string_lossy()
        .to_string();

    // Start the server in a tokio runtime.
    let rt = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");

    let server_handle = rt.block_on(async {
        vitrine_server::start(vitrine_server::ServerConfig {
            image_directory: image_dir,
        })
        .await
        .expect("failed to start server")
    });

    let port = server_handle.port();
    println!("Server started on port {port}");

    // Create the viewer window.
    let config = ViewerConfig {
        title: format!("Vitrine — {filename}"),
        dev_tools: true,
        ..ViewerConfig::default()
    };

    let window =
        vitrine_window::ViewerWindow::spawn(config, port).expect("failed to create viewer window");

    println!("Window created, waiting for Ready event...");

    // Poll for events until we see Ready, then send LoadImage.
    let mut ready = false;
    loop {
        let events = window.poll_events();
        for event in &events {
            println!("Event: {event:?}");
            if matches!(event, ViewerEvent::Ready) {
                ready = true;
            }
        }

        if ready {
            println!("Ready received, sending LoadImage...");
            let cmd = ViewerCommand::LoadImage {
                source: ImageSource::LocalDirect {
                    file_path: PathBuf::from(&filename),
                },
            };
            window.send(cmd).expect("failed to send LoadImage command");
            break;
        }

        std::thread::sleep(Duration::from_millis(50));
    }

    // Keep polling events until the window is closed.
    println!("Viewer running. Close the window to exit.");
    loop {
        let events = window.poll_events();
        for event in &events {
            println!("Event: {event:?}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
