//! Manual verification binary for the vitrine-window webview integration.
//!
//! This binary opens a native viewer window backed by wry, with a tao event
//! loop running on the main thread (required by macOS). A background thread
//! handles command/event logic via [`ViewerHandle`].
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
//! 2. Creates a tao window and event loop on the main thread.
//! 3. Attaches a `ViewerWindow` to the tao window.
//! 4. Spawns a background thread that waits for `Ready`, sends `LoadImage`,
//!    and prints all received events.
//! 5. Runs the tao event loop on main (blocking), processing queued commands.
//!
//! # Requirements
//!
//! - A machine with a display (macOS, Windows, or Linux with X11/Wayland).
//! - On Linux: `libwebkit2gtk-4.1-dev` must be installed.
//! - A test image file (JPEG, PNG, or TIFF).

use std::path::PathBuf;
use std::time::Duration;

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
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

    // Start the server in a tokio runtime on a background thread.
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

    // Create the tao event loop and window on the main thread.
    let event_loop = EventLoop::new();

    let config = ViewerConfig {
        title: format!("Vitrine — {filename}"),
        dev_tools: true,
        ..ViewerConfig::default()
    };

    let window = WindowBuilder::new()
        .with_title(&config.title)
        .with_inner_size(tao::dpi::LogicalSize::new(config.width, config.height))
        .build(&event_loop)
        .expect("failed to create tao window");

    // Attach the webview to the tao window.
    let (viewer, handle) = vitrine_window::ViewerWindow::new(&window, &config, port)
        .expect("failed to create viewer webview");

    println!("Webview attached, spawning event monitor thread...");

    // Background thread: wait for Ready, send LoadImage, print events.
    std::thread::spawn(move || {
        let mut image_sent = false;
        loop {
            for event in handle.poll_events() {
                println!("Event: {event:?}");
                if matches!(event, ViewerEvent::Ready) && !image_sent {
                    println!("Ready received, sending LoadImage...");
                    let cmd = ViewerCommand::LoadImage {
                        source: ImageSource::LocalDirect {
                            file_path: PathBuf::from(&filename),
                        },
                    };
                    handle.send(cmd).expect("failed to send LoadImage command");
                    image_sent = true;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });

    // Run the tao event loop on main. This is required on macOS.
    println!("Running event loop on main thread. Close the window to exit.");
    event_loop.run(move |event, _, control_flow| {
        // Use Poll so we regularly process queued commands from the handle.
        *control_flow = ControlFlow::Poll;

        // Execute any commands queued by the background thread.
        viewer.process_commands();

        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
