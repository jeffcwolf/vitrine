//! Basic viewer test app — validates the full Vitrine integration loop.
//!
//! Iced app → ViewerManager → viewer window → overlays → events → back to Iced.
//!
//! Run with:
//!
//! ```sh
//! cargo run -p vitrine --example basic_viewer
//! ```
//!
//! Then enter an image file path and click **Open Viewer**.

use std::path::PathBuf;
use std::time::Duration;

use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Element, Subscription, Task};

use vitrine::{
    ColumnType, ImageSetEntry, ImageSource, MetadataEntry, MetadataSection, Overlay,
    OverlayGeometry, OverlayStyle, Region, ServerConfig, TableColumn, TableColumnState,
    TableConfig, TableRow, ViewerCommand, ViewerConfig, ViewerEvent, ViewerId, ViewerManager,
};

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Vitrine Basic Viewer")
        .subscription(App::subscription)
        .run()
}

struct App {
    manager: Option<ViewerManager>,
    viewer_id: Option<ViewerId>,
    image_path: String,
    manifest_url: String,
    event_log: Vec<String>,
    language_column_visible: bool,
}

#[derive(Debug, Clone)]
enum Message {
    OpenViewer,
    CloseViewer,
    AddTestOverlays,
    ClearOverlays,
    NavigateToCenter,
    LoadImageSet,
    LoadManifest,
    ToggleMetadata,
    SendTestMetadata,
    ToggleControls,
    LoadTable,
    QuickFilter,
    ToggleLanguageColumn,
    ApplySepiaTheme,
    OpenEmbedded,
    MoveWindow,
    ImagePathChanged(String),
    ManifestUrlChanged(String),
    Tick,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let app = Self {
            manager: None,
            viewer_id: None,
            image_path: String::new(),
            manifest_url: String::new(),
            event_log: Vec::new(),
            language_column_visible: true,
        };
        (app, Task::none())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ImagePathChanged(path) => {
                self.image_path = path;
            }
            Message::ManifestUrlChanged(url) => {
                self.manifest_url = url;
            }
            Message::LoadManifest => self.load_manifest(),
            Message::OpenViewer => self.open_viewer(),
            Message::CloseViewer => self.close_viewer(),
            Message::AddTestOverlays => self.add_test_overlays(),
            Message::ClearOverlays => {
                self.send_to_viewer(ViewerCommand::ClearOverlays { group: None });
                self.event_log.push("Cleared all overlays".into());
            }
            Message::LoadImageSet => self.load_image_set(),
            Message::ToggleMetadata => {
                // Toggle by sending SetMetadataVisible with the opposite state.
                // In a real app you'd track the state; here we always show.
                self.send_to_viewer(ViewerCommand::SetMetadataVisible { visible: true });
                self.event_log.push("Toggled metadata panel".into());
            }
            Message::SendTestMetadata => self.send_test_metadata(),
            Message::ToggleControls => {
                self.send_to_viewer(ViewerCommand::SetControlsVisible { visible: true });
                self.event_log.push("Sent SetControlsVisible(true)".into());
            }
            Message::LoadTable => self.load_sample_table(),
            Message::QuickFilter => {
                self.send_to_viewer(ViewerCommand::SetQuickFilter {
                    text: "Codex".into(),
                });
                self.event_log.push("Sent SetQuickFilter(\"Codex\")".into());
            }
            Message::MoveWindow => {
                if let (Some(mgr), Some(id)) = (&mut self.manager, self.viewer_id) {
                    // Move the window 50px right and 50px down from a base position.
                    // Each click moves to (150 + N*50, 150 + N*50) for visual feedback.
                    match mgr.set_window_position(id, 200, 200) {
                        Ok(()) => self.event_log.push("Moved window to (200, 200)".into()),
                        Err(e) => self.event_log.push(format!("Move error: {e}")),
                    }
                }
            }
            Message::ToggleLanguageColumn => {
                self.language_column_visible = !self.language_column_visible;
                self.send_to_viewer(ViewerCommand::SetColumnVisibility {
                    column_id: "language".into(),
                    visible: self.language_column_visible,
                });
                self.event_log.push(format!(
                    "Toggled language column: visible={}",
                    self.language_column_visible
                ));
            }
            Message::OpenEmbedded => {
                // open_embedded() requires the parent window's
                // HasWindowHandle. Iced 0.14 does not directly expose
                // the underlying winit window handle to application
                // code. Resolving this requires either:
                //   (a) iced::window::run_with_handle() if available, or
                //   (b) platform-specific access to the winit Window.
                // This will be resolved in the Crucible integration
                // session. For now, log the limitation.
                self.event_log.push(
                    "Open Embedded: requires Iced window handle (HasWindowHandle). \
                     Iced 0.14 does not expose this directly — deferred to \
                     Crucible integration session."
                        .into(),
                );
            }
            Message::ApplySepiaTheme => {
                let mut tokens = std::collections::HashMap::new();
                tokens.insert("--pf-surface-primary".into(), "#f5f0e8".into());
                tokens.insert("--pf-surface-secondary".into(), "#faf5f0".into());
                tokens.insert("--pf-surface-tertiary".into(), "#eee5db".into());
                tokens.insert("--pf-text-primary".into(), "#26211e".into());
                tokens.insert("--pf-text-secondary".into(), "#5c534a".into());
                tokens.insert("--pf-text-tertiary".into(), "#8a7f74".into());
                tokens.insert("--pf-surface-hover".into(), "#ded6c9".into());
                tokens.insert("--pf-border-default".into(), "#ded6c9".into());
                tokens.insert("--pf-border-divider".into(), "#eee5db".into());
                tokens.insert("--pf-action-primary".into(), "#8c6d63".into());
                tokens.insert("--pf-surface-selected".into(), "#9e806d".into());
                self.send_to_viewer(ViewerCommand::SetTheme { tokens });
                self.event_log.push("Applied Sepia theme tokens".into());
            }
            Message::NavigateToCenter => {
                self.send_to_viewer(ViewerCommand::NavigateTo {
                    region: Region {
                        x: 0.25,
                        y: 0.25,
                        w: 0.5,
                        h: 0.5,
                    },
                    zoom: None,
                });
                self.event_log.push("Navigated to center region".into());
            }
            Message::Tick => {
                if let Some(mgr) = &self.manager {
                    for (id, event) in mgr.poll_events() {
                        self.event_log.push(format!("[{id:?}] {event:?}"));

                        match &event {
                            ViewerEvent::AutoSegmentRequested => {
                                self.event_log
                                    .push("  -> Simulating auto-segmentation...".into());
                                self.simulate_auto_segment(id);
                            }
                            ViewerEvent::ExtractFeaturesRequested => {
                                self.event_log
                                    .push("  -> Simulating feature extraction...".into());
                                self.simulate_extract_features(id);
                            }
                            ViewerEvent::AllRegionsCleared => {
                                self.event_log
                                    .push("  -> All segmentation regions cleared by user".into());
                            }
                            ViewerEvent::TableCellEdited {
                                row_id,
                                column_id,
                                old_value,
                                new_value,
                            } => {
                                self.event_log.push(format!(
                                    "  -> Cell edited: row={row_id} col={column_id} \
                                     '{old_value}' -> '{new_value}'"
                                ));
                            }
                            ViewerEvent::TableSelectionChanged { row_ids } => {
                                self.event_log.push(format!(
                                    "  -> Selection changed: {} rows selected",
                                    row_ids.len()
                                ));
                            }
                            ViewerEvent::TableColumnsChanged { columns } => {
                                let visible_count = columns.iter().filter(|c| c.visible).count();
                                self.event_log.push(format!(
                                    "  -> Columns changed: {visible_count}/{} visible",
                                    columns.len()
                                ));
                            }
                            _ => {}
                        }

                        if matches!(event, ViewerEvent::Ready) {
                            if let Some(viewer_id) = self.viewer_id {
                                let path = self.image_path.trim();
                                let manifest = self.manifest_url.trim();
                                if path.starts_with("http://") || path.starts_with("https://") {
                                    // URL in image field — treat as IIIF manifest.
                                    let _ = mgr.send(
                                        viewer_id,
                                        ViewerCommand::LoadIiifManifest {
                                            manifest_url: path.to_string(),
                                            initial_canvas_id: None,
                                        },
                                    );
                                } else if !manifest.is_empty() {
                                    // Manifest URL field populated — load it.
                                    let _ = mgr.send(
                                        viewer_id,
                                        ViewerCommand::LoadIiifManifest {
                                            manifest_url: manifest.to_string(),
                                            initial_canvas_id: None,
                                        },
                                    );
                                } else if !path.is_empty() {
                                    // Local file path — extract filename for
                                    // the /raw/ endpoint.
                                    let filename = std::path::Path::new(path)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("")
                                        .to_string();
                                    if !filename.is_empty() {
                                        let source = ImageSource::LocalDirect {
                                            file_path: PathBuf::from(filename),
                                        };
                                        let _ = mgr
                                            .send(viewer_id, ViewerCommand::LoadImage { source });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<Message> {
        let input =
            text_input("Image file path...", &self.image_path).on_input(Message::ImagePathChanged);

        let manifest_input = text_input("IIIF manifest URL...", &self.manifest_url)
            .on_input(Message::ManifestUrlChanged);

        let buttons = row![
            button("Open Viewer").on_press(Message::OpenViewer),
            button("Add Overlays").on_press(Message::AddTestOverlays),
            button("Clear").on_press(Message::ClearOverlays),
            button("Navigate").on_press(Message::NavigateToCenter),
            button("Load Set").on_press(Message::LoadImageSet),
            button("Load Manifest").on_press(Message::LoadManifest),
            button("Metadata").on_press(Message::SendTestMetadata),
            button("Toggle Meta").on_press(Message::ToggleMetadata),
            button("Controls").on_press(Message::ToggleControls),
            button("Load Table").on_press(Message::LoadTable),
            button("Quick Filter").on_press(Message::QuickFilter),
            button("Toggle Column").on_press(Message::ToggleLanguageColumn),
            button("Sepia Theme").on_press(Message::ApplySepiaTheme),
            button("Open Embedded").on_press(Message::OpenEmbedded),
            button("Move Window").on_press(Message::MoveWindow),
            button("Close").on_press(Message::CloseViewer),
        ]
        .spacing(10);

        let log_entries: Vec<Element<Message>> = self
            .event_log
            .iter()
            .map(|entry| text(entry).size(12).into())
            .collect();

        let log_content = if log_entries.is_empty() {
            column![text("No events yet").size(12)]
        } else {
            column(log_entries).spacing(2)
        };

        let log = scrollable(log_content).height(iced::Length::Fill);

        column![input, manifest_input, buttons, log]
            .spacing(10)
            .padding(20)
            .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_millis(50)).map(|_| Message::Tick)
    }

    // --- Private helpers ---

    fn open_viewer(&mut self) {
        // Create the manager on first use, pointing the server at the
        // parent directory of the image file.
        if self.manager.is_none() {
            let path = self.image_path.trim();
            let image_dir = if path.starts_with("http://") || path.starts_with("https://") {
                // URL input — no local directory needed; use cwd.
                std::path::PathBuf::from(".")
            } else {
                std::path::Path::new(path)
                    .parent()
                    .unwrap_or(std::path::Path::new("."))
                    .to_path_buf()
            };

            match ViewerManager::new(ServerConfig {
                image_directory: image_dir,
                cache_dir: None,
            }) {
                Ok(mgr) => {
                    self.event_log
                        .push(format!("Server started on port {}", mgr.server_port()));
                    self.manager = Some(mgr);
                }
                Err(e) => {
                    self.event_log.push(format!("Manager error: {e}"));
                    return;
                }
            }
        }

        let Some(mgr) = self.manager.as_mut() else {
            return;
        };

        match mgr.open(ViewerConfig {
            dev_tools: true,
            x: Some(100),
            y: Some(100),
            ..ViewerConfig::default()
        }) {
            Ok(id) => {
                self.viewer_id = Some(id);
                self.event_log.push(format!("Opened viewer {id:?}"));
            }
            Err(e) => {
                self.event_log.push(format!("Open error: {e}"));
            }
        }
    }

    fn close_viewer(&mut self) {
        let Some(id) = self.viewer_id.take() else {
            return;
        };
        let Some(mgr) = self.manager.as_mut() else {
            return;
        };
        match mgr.close(id) {
            Ok(()) => self.event_log.push(format!("Closed viewer {id:?}")),
            Err(e) => self.event_log.push(format!("Close error: {e}")),
        }
    }

    fn add_test_overlays(&mut self) {
        // Red rectangle
        self.send_to_viewer(ViewerCommand::AddOverlay(Overlay {
            id: "rect-1".into(),
            group: Some("test".into()),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.1,
                    y: 0.1,
                    w: 0.2,
                    h: 0.2,
                },
            },
            style: OverlayStyle {
                stroke_color: "#ff0000".into(),
                fill_color: Some("rgba(255,0,0,0.2)".into()),
                stroke_width: 2.0,
            },
            label: Some("Red Rect".into()),
            data: Some(serde_json::json!({"note": "test rectangle"})),
            interactive: true,
        }));

        // Blue circle
        self.send_to_viewer(ViewerCommand::AddOverlay(Overlay {
            id: "circle-1".into(),
            group: Some("test".into()),
            geometry: OverlayGeometry::Circle {
                cx: 0.5,
                cy: 0.5,
                r: 0.1,
            },
            style: OverlayStyle {
                stroke_color: "#0000ff".into(),
                fill_color: Some("rgba(0,0,255,0.2)".into()),
                stroke_width: 2.0,
            },
            label: Some("Blue Circle".into()),
            data: None,
            interactive: true,
        }));

        // Green interactive polygon (triangle)
        self.send_to_viewer(ViewerCommand::AddOverlay(Overlay {
            id: "poly-1".into(),
            group: Some("test".into()),
            geometry: OverlayGeometry::Polygon {
                points: vec![(0.7, 0.2), (0.9, 0.2), (0.8, 0.4)],
            },
            style: OverlayStyle {
                stroke_color: "#00ff00".into(),
                fill_color: Some("rgba(0,255,0,0.2)".into()),
                stroke_width: 2.0,
            },
            label: Some("Green Triangle".into()),
            data: Some(serde_json::json!({"shape": "triangle"})),
            interactive: true,
        }));

        self.event_log.push("Added 3 test overlays".into());
    }

    fn load_image_set(&mut self) {
        // Build a set of entries from files in the image directory.
        // In a real app, this would come from a manifest or directory listing.
        let image_dir = std::path::Path::new(&self.image_path)
            .parent()
            .unwrap_or(std::path::Path::new("."));

        let mut entries = Vec::new();
        if let Ok(read_dir) = std::fs::read_dir(image_dir) {
            for (index, dir_entry) in read_dir.flatten().enumerate() {
                let path = dir_entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "tiff" | "tif") {
                    let filename = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    entries.push(ImageSetEntry {
                        id: format!("img-{index}"),
                        source: ImageSource::LocalDirect {
                            file_path: PathBuf::from(&filename),
                        },
                        label: Some(filename),
                        thumbnail_url: None,
                    });
                }
                if entries.len() >= 5 {
                    break;
                }
            }
        }

        if entries.is_empty() {
            self.event_log
                .push("No image files found in directory".into());
            return;
        }

        let count = entries.len();
        self.send_to_viewer(ViewerCommand::LoadImageSet {
            images: entries,
            initial_id: None,
        });
        self.event_log
            .push(format!("Sent LoadImageSet with {count} images"));
    }

    fn load_manifest(&mut self) {
        if self.manifest_url.is_empty() {
            self.event_log.push("No manifest URL entered".into());
            return;
        }
        self.send_to_viewer(ViewerCommand::LoadIiifManifest {
            manifest_url: self.manifest_url.clone(),
            initial_canvas_id: None,
        });
        self.event_log
            .push(format!("Sent LoadIiifManifest: {}", self.manifest_url));
    }

    fn send_test_metadata(&mut self) {
        let now = format!(
            "{:.0}s since epoch",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
        self.send_to_viewer(ViewerCommand::SetMetadata {
            sections: vec![
                MetadataSection {
                    heading: "Test Metadata".into(),
                    entries: vec![
                        MetadataEntry {
                            key: "Source".into(),
                            value: "basic_viewer example".into(),
                        },
                        MetadataEntry {
                            key: "Loaded at".into(),
                            value: now,
                        },
                    ],
                },
                MetadataSection {
                    heading: "Document".into(),
                    entries: vec![MetadataEntry {
                        key: "Path".into(),
                        value: self.image_path.clone(),
                    }],
                },
            ],
        });
        self.send_to_viewer(ViewerCommand::SetMetadataVisible { visible: true });
        self.event_log.push("Sent test metadata".into());
    }

    fn load_sample_table(&mut self) {
        use std::collections::HashMap;

        let columns = vec![
            TableColumn {
                id: "name".into(),
                label: "Name".into(),
                column_type: ColumnType::Text,
                editable: true,
                ..TableColumn::default()
            },
            TableColumn {
                id: "date".into(),
                label: "Date".into(),
                column_type: ColumnType::Date,
                width: Some(120),
                ..TableColumn::default()
            },
            TableColumn {
                id: "pages".into(),
                label: "Pages".into(),
                column_type: ColumnType::Number,
                width: Some(80),
                ..TableColumn::default()
            },
            TableColumn {
                id: "source_type".into(),
                label: "Type".into(),
                column_type: ColumnType::Tag,
                width: Some(120),
                ..TableColumn::default()
            },
            TableColumn {
                id: "language".into(),
                label: "Language".into(),
                column_type: ColumnType::Tag,
                width: Some(100),
                ..TableColumn::default()
            },
            TableColumn {
                id: "digitized".into(),
                label: "Digitized".into(),
                column_type: ColumnType::Boolean,
                width: Some(90),
                ..TableColumn::default()
            },
        ];

        let sample_data: Vec<(&str, &str, &str, &str, &str, &str)> = vec![
            (
                "Codex Sinaiticus",
                "330",
                "743",
                "Manuscript",
                "Greek",
                "true",
            ),
            ("Book of Kells", "800", "680", "Manuscript", "Latin", "true"),
            (
                "Dead Sea Scrolls",
                "-200",
                "972",
                "Archival Bundle",
                "Hebrew",
                "true",
            ),
            (
                "Voynich Manuscript",
                "1420",
                "240",
                "Manuscript",
                "Unknown",
                "true",
            ),
            (
                "Gutenberg Bible",
                "1455",
                "1282",
                "Document",
                "Latin",
                "true",
            ),
            ("Diamond Sutra", "868", "1", "Document", "Chinese", "true"),
            (
                "Domesday Book",
                "1086",
                "413",
                "Archival Bundle",
                "Latin",
                "false",
            ),
            ("Magna Carta", "1215", "1", "Document", "Latin", "true"),
        ];

        let rows: Vec<TableRow> = sample_data
            .into_iter()
            .enumerate()
            .map(|(i, (name, date, pages, source_type, lang, digitized))| {
                let mut cells = HashMap::new();
                cells.insert("name".into(), name.into());
                cells.insert("date".into(), date.into());
                cells.insert("pages".into(), pages.into());
                cells.insert("source_type".into(), source_type.into());
                cells.insert("language".into(), lang.into());
                cells.insert("digitized".into(), digitized.into());
                TableRow {
                    id: format!("ms-{i}"),
                    cells,
                }
            })
            .collect();

        let row_count = rows.len();
        self.send_to_viewer(ViewerCommand::LoadTable {
            columns,
            rows,
            config: TableConfig {
                enable_multi_select: true,
                enable_inline_edit: true,
                ..TableConfig::default()
            },
        });
        self.event_log
            .push(format!("Sent LoadTable with {row_count} rows"));
    }

    fn send_to_viewer(&self, command: ViewerCommand) {
        if let (Some(mgr), Some(id)) = (&self.manager, self.viewer_id) {
            if let Err(e) = mgr.send(id, command) {
                // Cannot push to event_log from &self — errors are silent here.
                // In a real app, return a Task that sends an error message.
                eprintln!("Command error: {e}");
            }
        }
    }

    /// Simulate auto-segmentation by sending a few test overlays.
    /// A real host app would run an algorithm and return actual results.
    fn simulate_auto_segment(&self, viewer_id: ViewerId) {
        let Some(mgr) = &self.manager else { return };
        let overlays = vec![
            Overlay {
                id: "auto-seg-1".into(),
                group: Some("auto-segment".into()),
                geometry: OverlayGeometry::Rect {
                    region: Region {
                        x: 0.05,
                        y: 0.05,
                        w: 0.25,
                        h: 0.15,
                    },
                },
                style: OverlayStyle {
                    stroke_color: "#ff8800".into(),
                    fill_color: Some("rgba(255,136,0,0.15)".into()),
                    stroke_width: 2.0,
                },
                label: Some("Auto Region 1".into()),
                data: None,
                interactive: true,
            },
            Overlay {
                id: "auto-seg-2".into(),
                group: Some("auto-segment".into()),
                geometry: OverlayGeometry::Rect {
                    region: Region {
                        x: 0.4,
                        y: 0.3,
                        w: 0.3,
                        h: 0.2,
                    },
                },
                style: OverlayStyle {
                    stroke_color: "#ff8800".into(),
                    fill_color: Some("rgba(255,136,0,0.15)".into()),
                    stroke_width: 2.0,
                },
                label: Some("Auto Region 2".into()),
                data: None,
                interactive: true,
            },
            Overlay {
                id: "auto-seg-3".into(),
                group: Some("auto-segment".into()),
                geometry: OverlayGeometry::Rect {
                    region: Region {
                        x: 0.1,
                        y: 0.6,
                        w: 0.35,
                        h: 0.25,
                    },
                },
                style: OverlayStyle {
                    stroke_color: "#ff8800".into(),
                    fill_color: Some("rgba(255,136,0,0.15)".into()),
                    stroke_width: 2.0,
                },
                label: Some("Auto Region 3".into()),
                data: None,
                interactive: true,
            },
        ];
        let _ = mgr.send(viewer_id, ViewerCommand::AddOverlays { overlays });
    }

    /// Simulate feature extraction by sending ExtractionComplete after a delay.
    /// A real host app would run extraction and return actual results.
    fn simulate_extract_features(&self, viewer_id: ViewerId) {
        let Some(mgr) = &self.manager else { return };
        // In a real app this would be async. For the example, send immediately.
        let _ = mgr.send(
            viewer_id,
            ViewerCommand::ExtractionComplete {
                success: true,
                message: "Features extracted for 3 regions".into(),
            },
        );
    }
}
