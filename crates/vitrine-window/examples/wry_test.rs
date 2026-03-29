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
//! cargo run -p vitrine-window --example wry_test -- /path/to/document.pdf
//! ```
//!
//! # What it does
//!
//! 1. Starts the vitrine-server in the directory containing the given file.
//! 2. Creates a tao window and event loop on the main thread.
//! 3. Attaches a `ViewerWindow` to the tao window.
//! 4. Spawns a background thread that:
//!    - Waits for `Ready`, sends `LoadImage` or `LoadPdf` (auto-detected by extension).
//!    - For images: overlay demo sequence (add, navigate, clear, drawing mode).
//!    - For PDFs: prints PdfLoaded, PdfPageChanged, PdfTextSelected events.
//!    - Prints all received events throughout.
//! 5. Runs the tao event loop on main (blocking), processing queued commands.
//!
//! # Requirements
//!
//! - A machine with a display (macOS, Windows, or Linux with X11/Wayland).
//! - On Linux: `libwebkit2gtk-4.1-dev` must be installed.
//! - A test image file (JPEG, PNG, TIFF) or PDF document.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use vitrine_types::{
    ImageSource, Overlay, OverlayGeometry, OverlayStyle, PdfMode, Region, ViewerCommand,
    ViewerConfig, ViewerEvent,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: wry_test <path/to/image-or-pdf> [--rasterized]");
        eprintln!("Opens a viewer window displaying the given image or PDF.");
        eprintln!("  --rasterized  Use rasterized mode for PDFs (server-side rendering via OSD)");
        std::process::exit(1);
    }

    let file_path = PathBuf::from(&args[1]);
    if !file_path.exists() {
        eprintln!("Error: file not found: {}", file_path.display());
        std::process::exit(1);
    }

    let rasterized = args.iter().any(|a| a == "--rasterized");

    let is_pdf = file_path
        .extension()
        .map(|e| e.to_ascii_lowercase() == "pdf")
        .unwrap_or(false);

    let image_dir = file_path
        .parent()
        .expect("file path should have a parent directory")
        .to_path_buf();

    let filename = file_path
        .file_name()
        .expect("file path should have a filename")
        .to_string_lossy()
        .to_string();

    // Start the server in a tokio runtime on a background thread.
    let rt = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
    let server_handle = rt.block_on(async {
        vitrine_server::start(vitrine_server::ServerConfig {
            image_directory: image_dir,
            cache_dir: None,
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

    // Background thread: command/event sequence.
    std::thread::spawn(move || {
        if is_pdf {
            pdf_demo(handle, filename, rasterized);
        } else {
            overlay_demo(handle, filename);
        }
    });

    // Run the tao event loop on main. This is required on macOS.
    println!("Running event loop on main thread. Close the window to exit.");
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Poll;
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

/// Run the overlay demonstration sequence on a background thread.
fn overlay_demo(handle: vitrine_window::ViewerHandle, filename: String) {
    let mut image_loaded = false;
    let mut overlays_added = false;
    let mut navigated = false;
    let mut cleared = false;
    let mut image_loaded_time: Option<Instant> = None;

    loop {
        // Drain and print all events.
        for event in handle.poll_events() {
            println!("Event: {event:?}");

            match &event {
                ViewerEvent::Ready => {
                    println!("Ready received, sending LoadImage...");
                    let cmd = ViewerCommand::LoadImage {
                        source: ImageSource::LocalDirect {
                            file_path: PathBuf::from(&filename),
                        },
                    };
                    handle.send(cmd).expect("failed to send LoadImage");
                }
                ViewerEvent::ImageLoaded { width, height } => {
                    println!("Image loaded: {width}x{height}");
                    image_loaded = true;
                    image_loaded_time = Some(Instant::now());
                }
                ViewerEvent::OverlayClicked { id, data } => {
                    println!(">>> Overlay clicked: id={id}, data={data:?}");
                }
                ViewerEvent::RegionSelected { region } => {
                    println!(
                        ">>> Region selected: x={:.3} y={:.3} w={:.3} h={:.3}",
                        region.x, region.y, region.w, region.h
                    );
                }
                ViewerEvent::OverlayCreated { id, geometry } => {
                    println!(">>> Overlay created: id={id}, geometry={geometry:?}");
                }
                ViewerEvent::OverlayDeleted { id } => {
                    println!(">>> Overlay deleted: id={id}");
                }
                ViewerEvent::ViewportChanged { bounds, zoom } => {
                    println!(
                        "Viewport: x={:.3} y={:.3} w={:.3} h={:.3} zoom={:.2}",
                        bounds.x, bounds.y, bounds.w, bounds.h, zoom
                    );
                }
                _ => {}
            }
        }

        if let Some(loaded_at) = image_loaded_time {
            let elapsed = loaded_at.elapsed();

            // After 1 second: add overlays.
            if image_loaded && !overlays_added && elapsed >= Duration::from_secs(1) {
                println!("Adding overlays...");
                add_demo_overlays(&handle);
                overlays_added = true;
            }

            // After 4 seconds total: navigate to the rectangle region.
            if overlays_added && !navigated && elapsed >= Duration::from_secs(4) {
                println!("Navigating to rectangle region...");
                handle
                    .send(ViewerCommand::NavigateTo {
                        region: Region {
                            x: 0.1,
                            y: 0.1,
                            w: 0.3,
                            h: 0.3,
                        },
                        zoom: None,
                    })
                    .expect("failed to send NavigateTo");

                // Also highlight the region briefly.
                handle
                    .send(ViewerCommand::HighlightRegion {
                        region: Region {
                            x: 0.1,
                            y: 0.1,
                            w: 0.3,
                            h: 0.3,
                        },
                        color: "rgba(255, 255, 0, 0.5)".to_string(),
                        duration_ms: Some(1500),
                    })
                    .expect("failed to send HighlightRegion");

                navigated = true;
            }

            // After 6 seconds total: clear all overlays and enable drawing mode.
            if navigated && !cleared && elapsed >= Duration::from_secs(6) {
                println!("Clearing all overlays...");
                handle
                    .send(ViewerCommand::ClearOverlays { group: None })
                    .expect("failed to send ClearOverlays");

                println!("Enabling drawing mode...");
                handle
                    .send(ViewerCommand::SetDrawingMode {
                        enabled: true,
                        style: OverlayStyle {
                            stroke_color: "#ff6600".to_string(),
                            fill_color: Some("rgba(255, 102, 0, 0.15)".to_string()),
                            stroke_width: 2.0,
                        },
                        group: Some("user-drawn".to_string()),
                    })
                    .expect("failed to send SetDrawingMode");

                cleared = true;
                println!("Drawing mode ON. Draw rectangles on the image.");
                println!(
                    "Right-click an overlay to delete it. Press Delete to remove the last-clicked overlay."
                );
                println!("Shift+drag still does region selection.");
            }
        }

        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Add the three demo overlays: red rectangle, blue circle, green triangle.
fn add_demo_overlays(handle: &vitrine_window::ViewerHandle) {
    // Red rectangle at (0.1, 0.1) size (0.3, 0.3).
    handle
        .send(ViewerCommand::AddOverlay(Overlay {
            id: "rect-red".to_string(),
            group: Some("demo".to_string()),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.1,
                    y: 0.1,
                    w: 0.3,
                    h: 0.3,
                },
            },
            style: OverlayStyle {
                stroke_color: "#ff0000".to_string(),
                fill_color: Some("rgba(255, 0, 0, 0.15)".to_string()),
                stroke_width: 2.0,
            },
            label: None,
            data: Some(serde_json::json!({"shape": "rectangle"})),
            interactive: true,
        }))
        .expect("failed to send AddOverlay rect");

    // Blue circle at center (0.5, 0.5) radius 0.1.
    handle
        .send(ViewerCommand::AddOverlay(Overlay {
            id: "circle-blue".to_string(),
            group: Some("demo".to_string()),
            geometry: OverlayGeometry::Circle {
                cx: 0.5,
                cy: 0.5,
                r: 0.1,
            },
            style: OverlayStyle {
                stroke_color: "#0000ff".to_string(),
                fill_color: Some("rgba(0, 0, 255, 0.15)".to_string()),
                stroke_width: 2.0,
            },
            label: None,
            data: Some(serde_json::json!({"shape": "circle"})),
            interactive: true,
        }))
        .expect("failed to send AddOverlay circle");

    // Green triangle (interactive).
    handle
        .send(ViewerCommand::AddOverlay(Overlay {
            id: "tri-green".to_string(),
            group: Some("demo".to_string()),
            geometry: OverlayGeometry::Polygon {
                points: vec![(0.7, 0.2), (0.9, 0.2), (0.8, 0.4)],
            },
            style: OverlayStyle {
                stroke_color: "#00ff00".to_string(),
                fill_color: Some("rgba(0, 255, 0, 0.15)".to_string()),
                stroke_width: 2.0,
            },
            label: None,
            data: Some(serde_json::json!({"shape": "triangle"})),
            interactive: true,
        }))
        .expect("failed to send AddOverlay polygon");

    println!("Three demo overlays added (rect, circle, triangle). Click them!");
}

/// Run the PDF viewing demo on a background thread.
fn pdf_demo(handle: vitrine_window::ViewerHandle, filename: String, rasterized: bool) {
    let mode_name = if rasterized {
        "rasterized"
    } else {
        "interactive"
    };
    println!("PDF mode: loading {filename} ({mode_name})");

    loop {
        for event in handle.poll_events() {
            match &event {
                ViewerEvent::Ready => {
                    println!("Ready received, sending LoadPdf ({mode_name})...");
                    let mode = if rasterized {
                        PdfMode::Rasterized
                    } else {
                        PdfMode::Interactive
                    };
                    let cmd = ViewerCommand::LoadPdf {
                        path: PathBuf::from(&filename),
                        mode,
                        initial_page: None,
                    };
                    handle.send(cmd).expect("failed to send LoadPdf");
                }
                ViewerEvent::PdfLoaded {
                    page_count,
                    has_text,
                } => {
                    println!(">>> PDF loaded: {page_count} pages, has_text={has_text}");
                    if rasterized {
                        println!(
                            "PDF loaded in rasterized mode. Use arrow keys to navigate pages."
                        );
                        println!("Overlays are available.");
                    }
                }
                ViewerEvent::PdfPageChanged { page, total_pages } => {
                    println!(">>> Page changed: {page}/{total_pages} (0-indexed)");
                }
                ViewerEvent::PdfTextSelected { text, page } => {
                    println!(">>> Text selected on page {page}: \"{text}\"");
                }
                ViewerEvent::OverlayCreated { id, geometry } => {
                    println!(">>> Overlay created: id={id}, geometry={geometry:?}");
                }
                ViewerEvent::OverlayDeleted { id } => {
                    println!(">>> Overlay deleted: id={id}");
                }
                ViewerEvent::Error { message } => {
                    println!("!!! Error: {message}");
                }
                other => {
                    println!("Event: {other:?}");
                }
            }
        }

        std::thread::sleep(Duration::from_millis(50));
    }
}
