//! Shared vocabulary of commands, events, overlays, regions, and configuration
//! types serialized across the IPC boundary.
//!
//! Every type in this crate is `Serialize + Deserialize + Debug + Clone` so it
//! can be sent as JSON between the Rust host and the JavaScript viewer layer.
//! Enums that cross the IPC boundary use `#[serde(tag = "type")]` so JavaScript
//! can dispatch on a `"type"` field.
//!
//! See `ARCHITECTURE.md` for the module design and public API contract.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A unique identifier for a viewer window, used to route commands and events
/// to the correct webview instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ViewerId(pub u64);

/// Configuration for creating a new viewer window.
///
/// Controls the initial window dimensions, position, developer tools
/// visibility, and PDF rasterization quality. Passed to
/// `ViewerManager::open()`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewerConfig {
    /// Window title shown in the title bar.
    pub title: String,
    /// Initial window width in logical pixels.
    pub width: u32,
    /// Initial window height in logical pixels.
    pub height: u32,
    /// Initial X position of the window's top-left corner in screen coordinates.
    ///
    /// `None` uses the OS default position (e.g., centered on macOS).
    /// On macOS, screen coordinates use Cocoa's bottom-left origin — the
    /// consuming application is responsible for providing coordinates in the
    /// correct system.
    pub x: Option<i32>,
    /// Initial Y position of the window's top-left corner in screen coordinates.
    ///
    /// `None` uses the OS default position (e.g., centered on macOS).
    /// On macOS, screen coordinates use Cocoa's bottom-left origin — the
    /// consuming application is responsible for providing coordinates in the
    /// correct system.
    pub y: Option<i32>,
    /// Whether to open browser developer tools on launch.
    pub dev_tools: bool,
    /// DPI used when rasterizing PDF pages to images (applies to `PdfMode::Rasterized`).
    pub pdf_rasterize_dpi: u32,
}

impl Default for ViewerConfig {
    fn default() -> Self {
        Self {
            title: String::from("Vitrine Viewer"),
            width: 1024,
            height: 768,
            x: None,
            y: None,
            dev_tools: false,
            pdf_rasterize_dpi: 300,
        }
    }
}

/// How to source an image for display in the viewer.
///
/// Determines whether the image is fetched from a remote IIIF endpoint,
/// served through the built-in tile server, or served directly as a
/// single file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ImageSource {
    /// A remote IIIF Image API `info.json` URL.
    Iiif {
        /// The full URL to the IIIF `info.json` descriptor.
        info_json_url: String,
    },
    /// A local file served through the built-in IIIF tile server for
    /// deep-zoom viewing of large images.
    LocalTiled {
        /// Path to the image file on disk.
        file_path: PathBuf,
    },
    /// A local file served directly without tiling, suitable for images
    /// up to ~20 megapixels.
    LocalDirect {
        /// Path to the image file on disk.
        file_path: PathBuf,
    },
}

/// PDF rendering mode, controlling how the viewer displays PDF content.
///
/// Interactive mode uses PDF.js for text selection and search.
/// Rasterized mode converts pages to images for deep-zoom with overlays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PdfMode {
    /// PDF.js rendering with text selection, search, and page navigation.
    Interactive,
    /// Server-side rasterization displayed through OpenSeadragon with
    /// full overlay support.
    Rasterized,
}

/// A rectangle in normalized coordinates (0.0–1.0, origin top-left).
///
/// Used for viewport bounds, overlay positions, region selections, and
/// navigation targets. Both axes are normalized independently: `x` and `w`
/// span the image width, `y` and `h` span the image height.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    /// Horizontal offset from the left edge (0.0 = left, 1.0 = right).
    pub x: f64,
    /// Vertical offset from the top edge (0.0 = top, 1.0 = bottom).
    pub y: f64,
    /// Width as a fraction of the image width.
    pub w: f64,
    /// Height as a fraction of the image height.
    pub h: f64,
}

/// Geometric shape for an overlay, in normalized coordinates.
///
/// All coordinate values use the same 0.0–1.0 normalized system as `Region`.
/// Conversion to OpenSeadragon viewport coordinates happens in `bridge.js`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum OverlayGeometry {
    /// An axis-aligned rectangle.
    Rect {
        /// The rectangular bounds in normalized coordinates.
        region: Region,
    },
    /// A circle defined by center and radius.
    Circle {
        /// Horizontal center (0.0–1.0).
        cx: f64,
        /// Vertical center (0.0–1.0).
        cy: f64,
        /// Radius as a fraction of the image width.
        r: f64,
    },
    /// A closed polygon defined by vertex coordinates.
    Polygon {
        /// Ordered vertices as `(x, y)` pairs in normalized coordinates.
        points: Vec<(f64, f64)>,
    },
}

/// Visual style for an overlay drawn on the viewer canvas.
///
/// Colors are CSS color strings (e.g., `"#ff0000"`, `"rgba(0,0,0,0.5)"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayStyle {
    /// CSS color for the overlay border stroke.
    pub stroke_color: String,
    /// Optional CSS color for the overlay fill. `None` means transparent.
    pub fill_color: Option<String>,
    /// Width of the border stroke in logical pixels.
    pub stroke_width: f64,
}

/// A programmatic annotation overlay placed on an image or rasterized PDF page.
///
/// Overlays are created by the Iced app via `AddOverlay` commands and rendered
/// on the viewer canvas. Interactive overlays emit `OverlayClicked` events
/// when the user clicks them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Overlay {
    /// Unique identifier for this overlay, used in `RemoveOverlay` commands
    /// and `OverlayClicked` events.
    pub id: String,
    /// Optional group name for batch operations via `ClearOverlays`.
    pub group: Option<String>,
    /// The geometric shape and position of this overlay.
    pub geometry: OverlayGeometry,
    /// Visual styling (stroke, fill, width).
    pub style: OverlayStyle,
    /// Optional text label displayed on or near the overlay.
    pub label: Option<String>,
    /// Optional arbitrary JSON payload returned in `OverlayClicked` events.
    pub data: Option<serde_json::Value>,
    /// Whether clicking this overlay emits an `OverlayClicked` event.
    pub interactive: bool,
}

/// A single image within a batch image set.
///
/// Wraps an `ImageSource` with set-specific metadata: an application-defined
/// identifier, an optional display label for the thumbnail strip, and an
/// optional pre-generated thumbnail URL. When `thumbnail_url` is `None`,
/// the viewer generates a thumbnail from the source automatically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageSetEntry {
    /// Application-defined identifier for this image within the set.
    /// Returned in `ImageSelected` events so the app can map back to
    /// its domain model.
    pub id: String,
    /// How to load the full-resolution image. Reuses the existing
    /// `ImageSource` enum — `LocalDirect`, `LocalTiled`, and `Iiif`
    /// all work within an image set.
    pub source: ImageSource,
    /// Display label shown below or beside the thumbnail.
    /// Falls back to the filename or a 1-based index if `None`.
    pub label: Option<String>,
    /// Explicit URL for a pre-generated thumbnail. If `None`, the viewer
    /// constructs a thumbnail URL from the source:
    /// - `LocalDirect`/`LocalTiled`: `/thumb/{filename}?h=120`
    /// - `Iiif`: `{base}/full/,120/0/default.jpg`
    pub thumbnail_url: Option<String>,
}

/// A named group of metadata key-value pairs displayed together
/// in the metadata panel under a section heading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetadataSection {
    /// Section heading (e.g., "Image", "EXIF", "IIIF", "Document").
    pub heading: String,
    /// Ordered list of key-value pairs in this section.
    pub entries: Vec<MetadataEntry>,
}

/// A single key-value pair in a metadata section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetadataEntry {
    /// Display label (e.g., "Dimensions", "Camera", "Attribution").
    pub key: String,
    /// Display value. Plain text — no HTML or Markdown.
    pub value: String,
}

/// How a table column's values should be interpreted for sorting,
/// filtering, and display. Determines which AG Grid column filter
/// and comparator the viewer applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColumnType {
    /// Free-form text. Uses text filter and lexicographic sort.
    Text,
    /// Numeric values. Uses number filter and numeric sort.
    Number,
    /// Date strings. Uses date filter.
    Date,
    /// Boolean values (`"true"` / `"false"` strings).
    Boolean,
    /// Categorical tags. Uses text filter.
    Tag,
}

/// Definition of a single column in a data table.
///
/// Controls how the column is displayed, whether it supports sorting
/// and filtering, and its initial width. Passed as part of a `LoadTable`
/// command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableColumn {
    /// Unique identifier for this column, used as the AG Grid field name
    /// and as the key in `TableRow::cells`.
    pub id: String,
    /// Human-readable header text displayed at the top of the column.
    pub label: String,
    /// Data type for sorting, filtering, and display.
    pub column_type: ColumnType,
    /// Initial column width in pixels. `None` lets AG Grid auto-size.
    pub width: Option<u32>,
    /// Whether the column can be sorted by clicking the header.
    pub sortable: bool,
    /// Whether the column shows a filter input.
    pub filterable: bool,
    /// Whether cells in this column can be edited inline.
    pub editable: bool,
    /// Whether the column is visible. Hidden columns can be shown later
    /// via the AG Grid column picker.
    pub visible: bool,
}

impl Default for TableColumn {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            column_type: ColumnType::Text,
            width: None,
            sortable: true,
            filterable: true,
            editable: false,
            visible: true,
        }
    }
}

/// A single row of table data.
///
/// Each row has a unique `id` (used for selection events and row
/// identification) and a map of column-id to cell-value strings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableRow {
    /// Unique identifier for this row, returned in click and selection events.
    pub id: String,
    /// Cell values keyed by column `id`. Missing keys render as empty cells.
    pub cells: std::collections::HashMap<String, String>,
}

/// Configuration for table display behavior.
///
/// Controls row height, row numbering, selection mode, inline editing,
/// and frozen (pinned) columns. Passed as part of a `LoadTable` command.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TableConfig {
    /// Row height in pixels. `None` uses AG Grid's default.
    pub row_height: Option<u32>,
    /// Whether to show a row-number column as the first column.
    pub show_row_numbers: bool,
    /// Whether multiple rows can be selected simultaneously.
    pub enable_multi_select: bool,
    /// Whether inline cell editing is enabled globally.
    pub enable_inline_edit: bool,
    /// Number of leading columns to pin (freeze) on the left.
    /// `None` means no pinned columns.
    pub frozen_columns: Option<u32>,
}

/// Current state of a table column reported by the viewer.
///
/// Sent as part of `TableColumnsChanged` when column visibility or width
/// changes in the AG Grid, allowing the host app to keep its column
/// picker or layout state in sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableColumnState {
    /// The column identifier matching `TableColumn::id`.
    pub column_id: String,
    /// Whether the column is currently visible.
    pub visible: bool,
    /// Current column width in pixels.
    pub width: u32,
}

/// Commands sent from the Iced app to a viewer window via the IPC bridge.
///
/// Each variant is serialized as JSON with a `"type"` field matching the
/// variant name, which JavaScript's `handleCommand` uses to dispatch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ViewerCommand {
    /// Load and display an image from the specified source.
    LoadImage {
        /// How to source the image.
        source: ImageSource,
    },
    /// Load and display a PDF document.
    LoadPdf {
        /// Path to the PDF file on disk.
        path: PathBuf,
        /// Rendering mode (interactive or rasterized).
        mode: PdfMode,
        /// Optional page to display initially (1-based).
        initial_page: Option<u32>,
    },
    /// Navigate to a specific page in a PDF (interactive mode only).
    PdfGotoPage {
        /// Page number (0-indexed).
        page: u32,
    },
    /// Search for text within a PDF (interactive mode only).
    PdfSearch {
        /// The search query string.
        query: String,
        /// Whether to highlight all matches or just the current one.
        highlight_all: bool,
    },
    /// Add a single overlay to the viewer.
    AddOverlay(Overlay),
    /// Add multiple overlays to the viewer in one command.
    AddOverlays {
        /// The overlays to add.
        overlays: Vec<Overlay>,
    },
    /// Remove a single overlay by its identifier.
    RemoveOverlay {
        /// The `id` of the overlay to remove.
        id: String,
    },
    /// Remove all overlays, optionally filtered by group.
    ClearOverlays {
        /// If `Some`, only remove overlays in this group. If `None`, remove all.
        group: Option<String>,
    },
    /// Pan and zoom the viewer to show a specific region.
    NavigateTo {
        /// The target region in normalized coordinates.
        region: Region,
        /// Optional zoom level override.
        zoom: Option<f64>,
    },
    /// Briefly highlight a region with a colored overlay that fades out.
    HighlightRegion {
        /// The region to highlight.
        region: Region,
        /// CSS color for the highlight.
        color: String,
        /// Duration in milliseconds before the highlight fades. Defaults to
        /// a viewer-defined duration if `None`.
        duration_ms: Option<u64>,
    },
    /// Enable or disable drawing mode. When enabled, the user can draw
    /// rectangles on the image that persist as overlays and emit
    /// `OverlayCreated` events.
    SetDrawingMode {
        /// Whether drawing mode is active.
        enabled: bool,
        /// Style to apply to user-drawn overlays.
        style: OverlayStyle,
        /// Group name assigned to user-drawn overlays (for batch clearing).
        group: Option<String>,
    },
    /// Load a batch of images with a navigable thumbnail strip.
    LoadImageSet {
        /// The ordered list of images in the set.
        images: Vec<ImageSetEntry>,
        /// Which image to display initially (by `id`). If `None` or not
        /// found, defaults to the first image.
        initial_id: Option<String>,
    },
    /// Load images from a remote IIIF Presentation API manifest.
    ///
    /// The viewer fetches the manifest, parses canvases, extracts each
    /// canvas's image service URL (as `ImageSource::Iiif`), and feeds
    /// the result into the existing `LoadImageSet` pipeline. The consuming
    /// app receives `ImageSetLoaded` once the manifest is parsed and the
    /// thumbnail strip is populated.
    ///
    /// Supports IIIF Presentation API 2.1 and 3.0 manifests.
    LoadIiifManifest {
        /// Full URL to the IIIF manifest (e.g.,
        /// `https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/manifest.json`).
        manifest_url: String,
        /// Optional canvas ID to display initially. If `None`, defaults to
        /// the first canvas.
        initial_canvas_id: Option<String>,
    },
    /// Switch the active image in the current set (programmatic navigation).
    SelectImage {
        /// The `id` of the image to display.
        id: String,
    },
    /// Set metadata key-value pairs to display in the viewer's metadata panel.
    ///
    /// The metadata panel is a collapsible sidebar that shows contextual
    /// information about the currently loaded content. The consuming app
    /// controls what appears — Vitrine displays it without interpretation.
    ///
    /// Sending this command replaces any previously set metadata. Send with
    /// an empty `sections` vec to clear the panel.
    ///
    /// Metadata is organized into named sections. Each section contains
    /// an ordered list of key-value pairs.
    SetMetadata {
        /// Ordered list of metadata sections to display.
        sections: Vec<MetadataSection>,
    },
    /// Show or hide the metadata panel.
    ///
    /// The panel also has a toggle button in the viewer UI, so the scholar
    /// can show/hide it independently. This command allows the consuming
    /// app to set the initial state.
    SetMetadataVisible {
        /// Whether the metadata panel should be visible.
        visible: bool,
    },
    /// Show or hide the controls panel.
    ///
    /// The controls panel is a collapsible left sidebar with preprocessing
    /// sliders (contrast, brightness, rotation), display mode toggle, and
    /// crop tools. Hidden by default.
    SetControlsVisible {
        /// Whether the controls panel should be visible.
        visible: bool,
    },
    /// Set the preprocessing slider values programmatically.
    ///
    /// Use this to restore saved preprocessing values when loading an image
    /// that was previously adjusted. Also applies the corresponding CSS
    /// filters to the viewer if any value differs from the default.
    SetPreprocessingValues {
        /// Contrast multiplier (0.5–2.0, default 1.0).
        contrast: f64,
        /// Brightness offset (-50.0–50.0, default 0.0).
        brightness: f64,
        /// Rotation in degrees (-10.0–10.0, default 0.0).
        rotation: f64,
    },
    /// Notify the viewer that feature extraction completed.
    ///
    /// The controls panel updates its loading state and shows the result
    /// message. Sent by the host app in response to `ExtractFeaturesRequested`.
    ExtractionComplete {
        /// Whether extraction succeeded.
        success: bool,
        /// Human-readable result or error message shown in the controls panel.
        message: String,
    },
    /// Apply CSS custom properties to the viewer's document root.
    ///
    /// These cascade to all content — tables, metadata panels, controls,
    /// and any future components. The consuming app sends this once after
    /// `Ready` and again if the user changes themes.
    ///
    /// Keys should include the CSS custom property prefix (e.g.,
    /// `"--pf-surface-primary"`). Values are CSS strings (e.g., `"#f5f0e8"`).
    ///
    /// This is a generic theming mechanism — it is not tied to any specific
    /// design system. However, viewer.css provides built-in mappings for
    /// the `--pf-*` namespace used by the Playfair design system.
    SetTheme {
        /// CSS custom property key-value pairs to apply.
        tokens: HashMap<String, String>,
    },
    /// Load a data table into the viewer, replacing any current content.
    ///
    /// Switches the viewer to table mode (hiding image/PDF containers)
    /// and renders an AG Grid with the specified columns, rows, and
    /// configuration. Emits `TableReady` when the grid is rendered.
    LoadTable {
        /// Column definitions controlling headers, types, and behavior.
        columns: Vec<TableColumn>,
        /// Row data to display. Each row's `cells` map is keyed by column `id`.
        rows: Vec<TableRow>,
        /// Table display configuration (row height, selection mode, etc.).
        config: TableConfig,
    },
    /// Replace all row data in the current table without rebuilding columns.
    ///
    /// Use this for efficient data updates when the column structure has not
    /// changed. The grid retains its current sort and filter state.
    UpdateTableData {
        /// New row data replacing the current rows.
        rows: Vec<TableRow>,
    },
    /// Programmatically select rows by their IDs.
    ///
    /// Clears any existing selection and selects only the specified rows.
    /// Rows whose IDs do not match any current row data are silently ignored.
    SetTableSelection {
        /// IDs of the rows to select.
        row_ids: Vec<String>,
    },
    /// Show or hide a table column by its ID.
    ///
    /// The column remains in the grid's column definitions — hiding it
    /// removes it from the visible viewport, and showing it restores it.
    /// Emits `TableColumnsChanged` after the visibility change is applied.
    SetColumnVisibility {
        /// The column `id` to show or hide.
        column_id: String,
        /// Whether the column should be visible.
        visible: bool,
    },
    /// Set the quick filter text for the current table, filtering across
    /// all columns simultaneously. Empty string clears the filter.
    SetQuickFilter {
        /// The search text to filter by.
        text: String,
    },
    /// Close the viewer window.
    Close,
}

/// Events sent from a viewer window back to the Iced app via the IPC bridge.
///
/// Each variant is serialized as JSON with a `"type"` field matching the
/// variant name, which the Rust IPC handler uses to deserialize.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ViewerEvent {
    /// The viewer has finished loading and is ready to receive commands.
    Ready,
    /// An image has been loaded and its dimensions are known.
    ImageLoaded {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
    },
    /// An interactive overlay was clicked by the user.
    OverlayClicked {
        /// The `id` of the clicked overlay.
        id: String,
        /// The arbitrary JSON payload attached to the overlay, if any.
        data: Option<serde_json::Value>,
    },
    /// The user selected a region on the image (e.g., by drawing a bounding box).
    RegionSelected {
        /// The selected region in normalized coordinates.
        region: Region,
    },
    /// The visible viewport changed (pan or zoom).
    ViewportChanged {
        /// The visible bounds in normalized coordinates.
        bounds: Region,
        /// The current zoom level.
        zoom: f64,
    },
    /// The user drew a new overlay in the viewer (drawing mode was active).
    /// The overlay has been added to the viewer's overlay list and is visible.
    OverlayCreated {
        /// Auto-generated unique id for the new overlay.
        id: String,
        /// The geometry of the drawn overlay in normalized coordinates.
        geometry: OverlayGeometry,
    },
    /// An overlay was resized or moved by the user in the viewer.
    OverlayResized {
        /// The id of the resized overlay.
        id: String,
        /// The new geometry after resize or move.
        geometry: OverlayGeometry,
    },
    /// An overlay was deleted by the user in the viewer (e.g., via right-click
    /// or keyboard shortcut).
    OverlayDeleted {
        /// The id of the deleted overlay.
        id: String,
    },
    /// A PDF document finished loading in interactive mode.
    PdfLoaded {
        /// Total number of pages in the document.
        page_count: u32,
        /// Whether the PDF contains extractable text (heuristic check on first page).
        has_text: bool,
    },
    /// The user navigated to a different page in a PDF.
    PdfPageChanged {
        /// Current page number (0-indexed).
        page: u32,
        /// Total number of pages.
        total_pages: u32,
    },
    /// The user selected text in a PDF (interactive mode only).
    PdfTextSelected {
        /// The selected text content.
        text: String,
        /// The page number where the selection occurred (0-indexed).
        page: u32,
    },
    /// A remote IIIF manifest was fetched and parsed successfully.
    /// Emitted before `ImageSetLoaded`, providing manifest-level metadata
    /// that the consuming app can display in its own UI.
    ManifestLoaded {
        /// Manifest label (human-readable title from the manifest).
        label: String,
        /// Total number of canvases (pages/folios) in the manifest.
        canvas_count: u32,
        /// The manifest URL that was loaded (for display/logging).
        manifest_url: String,
    },
    /// A batch image set has been loaded and the thumbnail strip is visible.
    ImageSetLoaded {
        /// Total number of images in the set.
        count: u32,
        /// The `id` of the initially active image.
        active_id: String,
    },
    /// The active image in the set changed (user clicked a thumbnail,
    /// pressed an arrow key, or the app sent `SelectImage`).
    ImageSelected {
        /// The `id` of the now-active image.
        id: String,
        /// The 0-based index of the now-active image in the set.
        index: u32,
    },
    /// The metadata panel visibility changed (scholar toggled it).
    MetadataPanelToggled {
        /// Whether the panel is now visible.
        visible: bool,
    },
    /// The user adjusted preprocessing sliders and clicked Apply.
    ///
    /// The host app should perform the actual image processing using these
    /// values and respond with a `LoadImage` command containing the result.
    PreprocessingApplied {
        /// Contrast multiplier (0.5–2.0, default 1.0).
        contrast: f64,
        /// Brightness offset (-50.0–50.0, default 0.0).
        brightness: f64,
        /// Rotation in degrees (-10.0–10.0, default 0.0).
        rotation: f64,
    },
    /// The user clicked Reset, returning all sliders to defaults.
    ///
    /// The host app can revert to the original unprocessed image.
    PreprocessingReset,
    /// The user confirmed a crop selection.
    ///
    /// The region was selected via Shift+drag and confirmed in the controls
    /// panel. The host app should crop the image to this region and respond
    /// with a `LoadImage` command containing the cropped result.
    CropRequested {
        /// The crop region in normalized coordinates.
        region: Region,
    },
    /// The user clicked Revert to Original.
    ///
    /// The host app should load the original unmodified image.
    RevertRequested,
    /// The user changed the display mode toggle.
    ///
    /// Modes: `"original"` (no CSS filters), `"processed"` (CSS filters
    /// applied from sliders), `"binarized"` (host app provides binarized
    /// image). The host app should respond to `"binarized"` with a
    /// `LoadImage` command pointing to the binarized file.
    DisplayModeChanged {
        /// The selected display mode: `"original"`, `"processed"`, or `"binarized"`.
        mode: String,
    },
    /// The controls panel was toggled open or closed by the user.
    ControlsPanelToggled {
        /// Whether the panel is now visible.
        visible: bool,
    },
    /// The user clicked the Auto-segment button in the controls panel.
    ///
    /// The host app should run its segmentation algorithm and respond with
    /// `AddOverlays` containing the resulting bounding boxes (group: `"auto-segment"`).
    AutoSegmentRequested,
    /// The user clicked the Extract Features button in the controls panel.
    ///
    /// The host app should run feature extraction on the current regions and
    /// respond with `ExtractionComplete` when done.
    ExtractFeaturesRequested,
    /// The user clicked Clear All to remove all segmentation regions.
    ///
    /// All overlays in groups `"segmentation"` and `"auto-segment"` have been
    /// removed from the viewer. The host app should sync its data store.
    AllRegionsCleared,
    /// The table has been rendered and is ready for interaction.
    ///
    /// Emitted after a `LoadTable` command completes grid initialization.
    TableReady {
        /// Number of rows loaded into the grid.
        row_count: u32,
        /// Number of columns in the grid.
        column_count: u32,
    },
    /// A single row was clicked in the table.
    TableRowClicked {
        /// The `id` of the clicked row.
        row_id: String,
    },
    /// A row was double-clicked in the table (typically: navigate to detail).
    TableRowDoubleClicked {
        /// The `id` of the double-clicked row.
        row_id: String,
    },
    /// A cell value was edited inline in the table.
    ///
    /// Emitted when the user changes a cell value and commits the edit.
    /// The host app should persist the change.
    TableCellEdited {
        /// The `id` of the row containing the edited cell.
        row_id: String,
        /// The column `id` of the edited cell.
        column_id: String,
        /// The cell value before the edit.
        old_value: String,
        /// The cell value after the edit.
        new_value: String,
    },
    /// The set of selected rows changed in the table.
    ///
    /// Emitted when the user clicks a row, uses Ctrl/Shift-click for
    /// multi-select, or when `SetTableSelection` is processed.
    TableSelectionChanged {
        /// The IDs of all currently selected rows.
        row_ids: Vec<String>,
    },
    /// A column's sort order changed in the table.
    TableSortChanged {
        /// The `id` of the column whose sort changed.
        column_id: String,
        /// Whether the sort is ascending (`true`) or descending (`false`).
        ascending: bool,
    },
    /// A column's filter value changed in the table.
    TableFilterChanged {
        /// The `id` of the filtered column.
        column_id: String,
        /// The filter value entered by the user.
        value: String,
    },
    /// The column layout changed in the table (visibility or width).
    ///
    /// Emitted after `SetColumnVisibility` is processed, or when the user
    /// resizes or hides/shows columns via the AG Grid UI. The host app
    /// can use this to sync a column picker or persist layout preferences.
    TableColumnsChanged {
        /// Current state of all columns in the grid.
        columns: Vec<TableColumnState>,
    },
    /// A non-recoverable error occurred in the viewer.
    Error {
        /// Human-readable error description.
        message: String,
    },
}

/// Errors produced by operations on vitrine-types.
#[derive(Debug, thiserror::Error)]
pub enum VitrineTypesError {
    /// Failed to serialize or deserialize a type to/from JSON.
    #[error("JSON serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- ViewerId ---

    #[test]
    fn viewer_id_round_trip() {
        let id = ViewerId(42);
        let json = serde_json::to_string(&id).unwrap();
        let back: ViewerId = serde_json::from_str(&json).unwrap();
        assert_eq!(id, back, "ViewerId should survive JSON round-trip");
    }

    #[test]
    fn viewer_id_is_hashable() {
        use std::collections::HashMap;
        let mut map = HashMap::new();
        map.insert(ViewerId(1), "first");
        map.insert(ViewerId(2), "second");
        assert_eq!(map[&ViewerId(1)], "first");
    }

    // --- ViewerConfig ---

    #[test]
    fn viewer_config_round_trip() {
        let config = ViewerConfig {
            title: "Test Window".into(),
            width: 800,
            height: 600,
            x: None,
            y: None,
            dev_tools: true,
            pdf_rasterize_dpi: 150,
        };
        let json = serde_json::to_string(&config).unwrap();
        let back: ViewerConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.title, "Test Window");
        assert_eq!(back.width, 800);
        assert_eq!(back.height, 600);
        assert!(back.dev_tools);
        assert_eq!(back.pdf_rasterize_dpi, 150);
    }

    #[test]
    fn viewer_config_default_has_sensible_values() {
        let config = ViewerConfig::default();
        assert!(
            !config.title.is_empty(),
            "default title should not be empty"
        );
        assert!(config.width > 0, "default width should be positive");
        assert!(config.height > 0, "default height should be positive");
        assert!(!config.dev_tools, "dev_tools should default to false");
        assert!(config.pdf_rasterize_dpi > 0, "DPI should be positive");
    }

    #[test]
    fn config_default_has_no_position() {
        let config = ViewerConfig::default();
        assert_eq!(config.x, None, "x should default to None");
        assert_eq!(config.y, None, "y should default to None");
    }

    #[test]
    fn config_with_position_serializes_correctly() {
        let config = ViewerConfig {
            x: Some(100),
            y: Some(200),
            ..ViewerConfig::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        let back: ViewerConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.x, Some(100), "x should round-trip as Some(100)");
        assert_eq!(back.y, Some(200), "y should round-trip as Some(200)");
    }

    #[test]
    fn config_without_position_serializes_correctly() {
        let config = ViewerConfig {
            x: None,
            y: None,
            ..ViewerConfig::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        let back: ViewerConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.x, None, "x should round-trip as None");
        assert_eq!(back.y, None, "y should round-trip as None");
    }

    // --- ImageSource ---

    #[test]
    fn image_source_iiif_round_trip() {
        let source = ImageSource::Iiif {
            info_json_url: "https://example.com/info.json".into(),
        };
        let json = serde_json::to_string(&source).unwrap();
        let back: ImageSource = serde_json::from_str(&json).unwrap();
        match back {
            ImageSource::Iiif { info_json_url } => {
                assert_eq!(info_json_url, "https://example.com/info.json");
            }
            other => panic!("expected Iiif, got {other:?}"),
        }
    }

    #[test]
    fn image_source_iiif_has_type_tag() {
        let source = ImageSource::Iiif {
            info_json_url: "https://example.com/info.json".into(),
        };
        let json = serde_json::to_string(&source).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "Iiif",
            "ImageSource::Iiif should serialize with type tag"
        );
    }

    #[test]
    fn image_source_local_tiled_round_trip() {
        let source = ImageSource::LocalTiled {
            file_path: PathBuf::from("/images/manuscript.tiff"),
        };
        let json = serde_json::to_string(&source).unwrap();
        let back: ImageSource = serde_json::from_str(&json).unwrap();
        match back {
            ImageSource::LocalTiled { file_path } => {
                assert_eq!(file_path, PathBuf::from("/images/manuscript.tiff"));
            }
            other => panic!("expected LocalTiled, got {other:?}"),
        }
    }

    #[test]
    fn image_source_local_direct_round_trip() {
        let source = ImageSource::LocalDirect {
            file_path: PathBuf::from("/images/small.jpg"),
        };
        let json = serde_json::to_string(&source).unwrap();
        let back: ImageSource = serde_json::from_str(&json).unwrap();
        match back {
            ImageSource::LocalDirect { file_path } => {
                assert_eq!(file_path, PathBuf::from("/images/small.jpg"));
            }
            other => panic!("expected LocalDirect, got {other:?}"),
        }
    }

    // --- PdfMode ---

    #[test]
    fn pdf_mode_interactive_round_trip() {
        let mode = PdfMode::Interactive;
        let json = serde_json::to_string(&mode).unwrap();
        let back: PdfMode = serde_json::from_str(&json).unwrap();
        assert_eq!(back, PdfMode::Interactive);
    }

    #[test]
    fn pdf_mode_rasterized_has_type_tag() {
        let mode = PdfMode::Rasterized;
        let json = serde_json::to_string(&mode).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "Rasterized");
    }

    // --- Region ---

    #[test]
    fn region_round_trip() {
        let region = Region {
            x: 0.1,
            y: 0.2,
            w: 0.5,
            h: 0.3,
        };
        let json = serde_json::to_string(&region).unwrap();
        let back: Region = serde_json::from_str(&json).unwrap();
        assert_eq!(back, region);
    }

    // --- OverlayGeometry ---

    #[test]
    fn overlay_geometry_rect_round_trip() {
        let geom = OverlayGeometry::Rect {
            region: Region {
                x: 0.0,
                y: 0.0,
                w: 0.5,
                h: 0.5,
            },
        };
        let json = serde_json::to_string(&geom).unwrap();
        let back: OverlayGeometry = serde_json::from_str(&json).unwrap();
        assert_eq!(back, geom);
    }

    #[test]
    fn overlay_geometry_rect_has_type_tag() {
        let geom = OverlayGeometry::Rect {
            region: Region {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
            },
        };
        let json = serde_json::to_string(&geom).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "Rect");
    }

    #[test]
    fn overlay_geometry_circle_round_trip() {
        let geom = OverlayGeometry::Circle {
            cx: 0.5,
            cy: 0.5,
            r: 0.25,
        };
        let json = serde_json::to_string(&geom).unwrap();
        let back: OverlayGeometry = serde_json::from_str(&json).unwrap();
        assert_eq!(back, geom);
    }

    #[test]
    fn overlay_geometry_polygon_round_trip() {
        let geom = OverlayGeometry::Polygon {
            points: vec![(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)],
        };
        let json = serde_json::to_string(&geom).unwrap();
        let back: OverlayGeometry = serde_json::from_str(&json).unwrap();
        assert_eq!(back, geom);
    }

    // --- OverlayStyle ---

    #[test]
    fn overlay_style_round_trip() {
        let style = OverlayStyle {
            stroke_color: "#ff0000".into(),
            fill_color: Some("rgba(0,0,255,0.3)".into()),
            stroke_width: 2.0,
        };
        let json = serde_json::to_string(&style).unwrap();
        let back: OverlayStyle = serde_json::from_str(&json).unwrap();
        assert_eq!(back, style);
    }

    #[test]
    fn overlay_style_null_fill_round_trip() {
        let style = OverlayStyle {
            stroke_color: "#000".into(),
            fill_color: None,
            stroke_width: 1.0,
        };
        let json = serde_json::to_string(&style).unwrap();
        let back: OverlayStyle = serde_json::from_str(&json).unwrap();
        assert_eq!(back.fill_color, None);
    }

    // --- Overlay ---

    #[test]
    fn overlay_round_trip_with_data() {
        let overlay = Overlay {
            id: "annot-1".into(),
            group: Some("highlights".into()),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.1,
                    y: 0.2,
                    w: 0.3,
                    h: 0.4,
                },
            },
            style: OverlayStyle {
                stroke_color: "#00ff00".into(),
                fill_color: None,
                stroke_width: 1.5,
            },
            label: Some("Feature A".into()),
            data: Some(serde_json::json!({"score": 0.95, "category": "ink"})),
            interactive: true,
        };
        let json = serde_json::to_string(&overlay).unwrap();
        let back: Overlay = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "annot-1");
        assert_eq!(back.group.as_deref(), Some("highlights"));
        assert_eq!(back.label.as_deref(), Some("Feature A"));
        assert!(back.interactive);
        assert_eq!(back.data.unwrap()["score"], 0.95);
    }

    #[test]
    fn overlay_round_trip_minimal() {
        let overlay = Overlay {
            id: "min".into(),
            group: None,
            geometry: OverlayGeometry::Circle {
                cx: 0.5,
                cy: 0.5,
                r: 0.1,
            },
            style: OverlayStyle {
                stroke_color: "#000".into(),
                fill_color: None,
                stroke_width: 1.0,
            },
            label: None,
            data: None,
            interactive: false,
        };
        let json = serde_json::to_string(&overlay).unwrap();
        let back: Overlay = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "min");
        assert_eq!(back.group, None);
        assert_eq!(back.data, None);
    }

    // --- ViewerCommand ---

    #[test]
    fn command_load_image_has_type_tag() {
        let cmd = ViewerCommand::LoadImage {
            source: ImageSource::Iiif {
                info_json_url: "https://example.com/info.json".into(),
            },
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "LoadImage",
            "ViewerCommand::LoadImage must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_load_image_round_trip() {
        let cmd = ViewerCommand::LoadImage {
            source: ImageSource::LocalTiled {
                file_path: PathBuf::from("/img/big.tiff"),
            },
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::LoadImage { source } => match source {
                ImageSource::LocalTiled { file_path } => {
                    assert_eq!(file_path, PathBuf::from("/img/big.tiff"));
                }
                other => panic!("expected LocalTiled, got {other:?}"),
            },
            other => panic!("expected LoadImage, got {other:?}"),
        }
    }

    #[test]
    fn command_load_pdf_round_trip() {
        let cmd = ViewerCommand::LoadPdf {
            path: PathBuf::from("/docs/paper.pdf"),
            mode: PdfMode::Interactive,
            initial_page: Some(3),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::LoadPdf {
                path,
                mode,
                initial_page,
            } => {
                assert_eq!(path, PathBuf::from("/docs/paper.pdf"));
                assert_eq!(mode, PdfMode::Interactive);
                assert_eq!(initial_page, Some(3));
            }
            other => panic!("expected LoadPdf, got {other:?}"),
        }
    }

    #[test]
    fn command_pdf_goto_page_round_trip() {
        let cmd = ViewerCommand::PdfGotoPage { page: 5 };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::PdfGotoPage { page } => {
                assert_eq!(page, 5);
            }
            other => panic!("expected PdfGotoPage, got {other:?}"),
        }
    }

    #[test]
    fn command_pdf_goto_page_has_type_tag() {
        let cmd = ViewerCommand::PdfGotoPage { page: 0 };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "PdfGotoPage",
            "PdfGotoPage must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_pdf_search_round_trip() {
        let cmd = ViewerCommand::PdfSearch {
            query: "manuscript".into(),
            highlight_all: true,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::PdfSearch {
                query,
                highlight_all,
            } => {
                assert_eq!(query, "manuscript");
                assert!(highlight_all);
            }
            other => panic!("expected PdfSearch, got {other:?}"),
        }
    }

    #[test]
    fn command_pdf_search_has_type_tag() {
        let cmd = ViewerCommand::PdfSearch {
            query: "test".into(),
            highlight_all: false,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "PdfSearch",
            "PdfSearch must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_add_overlay_round_trip() {
        let cmd = ViewerCommand::AddOverlay(Overlay {
            id: "test".into(),
            group: None,
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.0,
                    y: 0.0,
                    w: 1.0,
                    h: 1.0,
                },
            },
            style: OverlayStyle {
                stroke_color: "#f00".into(),
                fill_color: None,
                stroke_width: 1.0,
            },
            label: None,
            data: None,
            interactive: false,
        });
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "AddOverlay");
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::AddOverlay(overlay) => assert_eq!(overlay.id, "test"),
            other => panic!("expected AddOverlay, got {other:?}"),
        }
    }

    #[test]
    fn command_add_overlays_round_trip() {
        let cmd = ViewerCommand::AddOverlays {
            overlays: vec![Overlay {
                id: "batch-1".into(),
                group: Some("g".into()),
                geometry: OverlayGeometry::Circle {
                    cx: 0.5,
                    cy: 0.5,
                    r: 0.1,
                },
                style: OverlayStyle {
                    stroke_color: "#000".into(),
                    fill_color: None,
                    stroke_width: 1.0,
                },
                label: None,
                data: None,
                interactive: true,
            }],
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::AddOverlays { overlays } => {
                assert_eq!(overlays.len(), 1);
                assert_eq!(overlays[0].id, "batch-1");
            }
            other => panic!("expected AddOverlays, got {other:?}"),
        }
    }

    #[test]
    fn command_remove_overlay_round_trip() {
        let cmd = ViewerCommand::RemoveOverlay {
            id: "annot-1".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::RemoveOverlay { id } => assert_eq!(id, "annot-1"),
            other => panic!("expected RemoveOverlay, got {other:?}"),
        }
    }

    #[test]
    fn command_clear_overlays_with_group_round_trip() {
        let cmd = ViewerCommand::ClearOverlays {
            group: Some("highlights".into()),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::ClearOverlays { group } => {
                assert_eq!(group.as_deref(), Some("highlights"));
            }
            other => panic!("expected ClearOverlays, got {other:?}"),
        }
    }

    #[test]
    fn command_clear_overlays_all_round_trip() {
        let cmd = ViewerCommand::ClearOverlays { group: None };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::ClearOverlays { group } => assert_eq!(group, None),
            other => panic!("expected ClearOverlays, got {other:?}"),
        }
    }

    #[test]
    fn command_navigate_to_round_trip() {
        let cmd = ViewerCommand::NavigateTo {
            region: Region {
                x: 0.25,
                y: 0.25,
                w: 0.5,
                h: 0.5,
            },
            zoom: Some(2.0),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::NavigateTo { region, zoom } => {
                assert_eq!(region.x, 0.25);
                assert_eq!(zoom, Some(2.0));
            }
            other => panic!("expected NavigateTo, got {other:?}"),
        }
    }

    #[test]
    fn command_highlight_region_round_trip() {
        let cmd = ViewerCommand::HighlightRegion {
            region: Region {
                x: 0.0,
                y: 0.0,
                w: 0.1,
                h: 0.1,
            },
            color: "rgba(255,255,0,0.5)".into(),
            duration_ms: Some(2000),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::HighlightRegion {
                region,
                color,
                duration_ms,
            } => {
                assert_eq!(region.w, 0.1);
                assert_eq!(color, "rgba(255,255,0,0.5)");
                assert_eq!(duration_ms, Some(2000));
            }
            other => panic!("expected HighlightRegion, got {other:?}"),
        }
    }

    #[test]
    fn command_set_theme_round_trip() {
        let mut tokens = std::collections::HashMap::new();
        tokens.insert("--pf-surface-primary".into(), "#f5f0e8".into());
        tokens.insert("--pf-text-primary".into(), "#26211e".into());
        tokens.insert("--pf-border-default".into(), "#ded6c9".into());
        let cmd = ViewerCommand::SetTheme {
            tokens: tokens.clone(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetTheme {
                tokens: round_tripped,
            } => {
                assert_eq!(round_tripped.len(), 3);
                assert_eq!(round_tripped["--pf-surface-primary"], "#f5f0e8");
                assert_eq!(round_tripped["--pf-text-primary"], "#26211e");
                assert_eq!(round_tripped["--pf-border-default"], "#ded6c9");
            }
            other => panic!("expected SetTheme, got {other:?}"),
        }
    }

    #[test]
    fn command_set_theme_has_type_tag() {
        let mut tokens = std::collections::HashMap::new();
        tokens.insert("--pf-surface-primary".into(), "#1a1a1a".into());
        let cmd = ViewerCommand::SetTheme { tokens };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "SetTheme",
            "SetTheme must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_set_theme_empty_tokens() {
        let cmd = ViewerCommand::SetTheme {
            tokens: std::collections::HashMap::new(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetTheme { tokens } => {
                assert!(
                    tokens.is_empty(),
                    "empty HashMap should round-trip as empty"
                );
            }
            other => panic!("expected SetTheme, got {other:?}"),
        }
    }

    #[test]
    fn command_close_round_trip() {
        let cmd = ViewerCommand::Close;
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "Close");
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        assert!(matches!(back, ViewerCommand::Close));
    }

    // --- ViewerEvent ---

    #[test]
    fn event_ready_has_type_tag() {
        let event = ViewerEvent::Ready;
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "Ready",
            "ViewerEvent::Ready must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_ready_round_trip() {
        let event = ViewerEvent::Ready;
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        assert!(matches!(back, ViewerEvent::Ready));
    }

    #[test]
    fn event_image_loaded_round_trip() {
        let event = ViewerEvent::ImageLoaded {
            width: 4096,
            height: 3072,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::ImageLoaded { width, height } => {
                assert_eq!(width, 4096);
                assert_eq!(height, 3072);
            }
            other => panic!("expected ImageLoaded, got {other:?}"),
        }
    }

    #[test]
    fn event_overlay_clicked_round_trip() {
        let event = ViewerEvent::OverlayClicked {
            id: "annot-5".into(),
            data: Some(serde_json::json!({"page": 3})),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::OverlayClicked { id, data } => {
                assert_eq!(id, "annot-5");
                assert_eq!(data.unwrap()["page"], 3);
            }
            other => panic!("expected OverlayClicked, got {other:?}"),
        }
    }

    #[test]
    fn event_region_selected_round_trip() {
        let event = ViewerEvent::RegionSelected {
            region: Region {
                x: 0.1,
                y: 0.2,
                w: 0.3,
                h: 0.4,
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::RegionSelected { region } => {
                assert_eq!(region.x, 0.1);
                assert_eq!(region.h, 0.4);
            }
            other => panic!("expected RegionSelected, got {other:?}"),
        }
    }

    #[test]
    fn event_viewport_changed_round_trip() {
        let event = ViewerEvent::ViewportChanged {
            bounds: Region {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
            },
            zoom: 1.5,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::ViewportChanged { bounds, zoom } => {
                assert_eq!(bounds.w, 1.0);
                assert_eq!(zoom, 1.5);
            }
            other => panic!("expected ViewportChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_error_round_trip() {
        let event = ViewerEvent::Error {
            message: "unknown command".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::Error { message } => assert_eq!(message, "unknown command"),
            other => panic!("expected Error, got {other:?}"),
        }
    }

    // --- ImageSetEntry ---

    #[test]
    fn image_set_entry_round_trip() {
        let entry = ImageSetEntry {
            id: "page-001".into(),
            source: ImageSource::LocalDirect {
                file_path: PathBuf::from("/images/page1.jpg"),
            },
            label: Some("Page 1".into()),
            thumbnail_url: Some("http://example.com/thumb/page1.jpg".into()),
        };
        let json = serde_json::to_string(&entry).unwrap();
        let back: ImageSetEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "page-001");
        assert_eq!(back.label.as_deref(), Some("Page 1"));
        assert_eq!(
            back.thumbnail_url.as_deref(),
            Some("http://example.com/thumb/page1.jpg")
        );
        match back.source {
            ImageSource::LocalDirect { file_path } => {
                assert_eq!(file_path, PathBuf::from("/images/page1.jpg"));
            }
            other => panic!("expected LocalDirect, got {other:?}"),
        }
    }

    #[test]
    fn image_set_entry_minimal_round_trip() {
        let entry = ImageSetEntry {
            id: "img-a".into(),
            source: ImageSource::Iiif {
                info_json_url: "https://iiif.example.com/img/info.json".into(),
            },
            label: None,
            thumbnail_url: None,
        };
        let json = serde_json::to_string(&entry).unwrap();
        let back: ImageSetEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "img-a");
        assert_eq!(back.label, None);
        assert_eq!(back.thumbnail_url, None);
    }

    #[test]
    fn image_set_entry_has_source_type_tag() {
        let entry = ImageSetEntry {
            id: "test".into(),
            source: ImageSource::LocalTiled {
                file_path: PathBuf::from("/big.tiff"),
            },
            label: None,
            thumbnail_url: None,
        };
        let json = serde_json::to_string(&entry).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["source"]["type"], "LocalTiled",
            "ImageSetEntry should preserve nested ImageSource type tag"
        );
    }

    // --- VitrineTypesError ---

    #[test]
    fn vitrine_types_error_from_serde_json() {
        let bad_json = "not valid json";
        let err = serde_json::from_str::<ViewerEvent>(bad_json).unwrap_err();
        let typed_err = VitrineTypesError::from(err);
        let msg = typed_err.to_string();
        assert!(
            msg.contains("JSON serialization error"),
            "error message should contain context: {msg}"
        );
    }

    // --- Cross-type: ViewerCommand with nested ImageSource type tag ---

    #[test]
    fn command_load_image_preserves_nested_source_type_tag() {
        let cmd = ViewerCommand::LoadImage {
            source: ImageSource::LocalDirect {
                file_path: PathBuf::from("/tmp/photo.png"),
            },
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "LoadImage");
        assert_eq!(parsed["source"]["type"], "LocalDirect");
    }

    // --- Deserialization from hand-crafted JSON (simulates JS → Rust) ---

    #[test]
    fn event_deserialized_from_handcrafted_json() {
        let json = r#"{"type": "OverlayClicked", "id": "box-1", "data": null}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::OverlayClicked { id, data } => {
                assert_eq!(id, "box-1");
                assert_eq!(data, None);
            }
            other => panic!("expected OverlayClicked, got {other:?}"),
        }
    }

    #[test]
    fn command_deserialized_from_handcrafted_json() {
        let json = r#"{"type": "Close"}"#;
        let cmd: ViewerCommand = serde_json::from_str(json).unwrap();
        assert!(matches!(cmd, ViewerCommand::Close));
    }

    // --- LoadImageSet ---

    #[test]
    fn command_load_image_set_round_trip() {
        let cmd = ViewerCommand::LoadImageSet {
            images: vec![
                ImageSetEntry {
                    id: "p1".into(),
                    source: ImageSource::LocalDirect {
                        file_path: PathBuf::from("/img/p1.jpg"),
                    },
                    label: Some("Page 1".into()),
                    thumbnail_url: None,
                },
                ImageSetEntry {
                    id: "p2".into(),
                    source: ImageSource::LocalTiled {
                        file_path: PathBuf::from("/img/p2.tiff"),
                    },
                    label: None,
                    thumbnail_url: Some("/thumb/p2.jpg".into()),
                },
            ],
            initial_id: Some("p2".into()),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::LoadImageSet { images, initial_id } => {
                assert_eq!(images.len(), 2);
                assert_eq!(images[0].id, "p1");
                assert_eq!(images[1].id, "p2");
                assert_eq!(initial_id.as_deref(), Some("p2"));
            }
            other => panic!("expected LoadImageSet, got {other:?}"),
        }
    }

    #[test]
    fn command_load_image_set_has_type_tag() {
        let cmd = ViewerCommand::LoadImageSet {
            images: vec![],
            initial_id: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "LoadImageSet",
            "LoadImageSet must have type tag for JS dispatch"
        );
    }

    // --- SelectImage ---

    #[test]
    fn command_select_image_round_trip() {
        let cmd = ViewerCommand::SelectImage {
            id: "page-003".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SelectImage { id } => assert_eq!(id, "page-003"),
            other => panic!("expected SelectImage, got {other:?}"),
        }
    }

    // --- ImageSetLoaded ---

    #[test]
    fn event_image_set_loaded_round_trip() {
        let event = ViewerEvent::ImageSetLoaded {
            count: 5,
            active_id: "first".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::ImageSetLoaded { count, active_id } => {
                assert_eq!(count, 5);
                assert_eq!(active_id, "first");
            }
            other => panic!("expected ImageSetLoaded, got {other:?}"),
        }
    }

    #[test]
    fn event_image_set_loaded_has_type_tag() {
        let event = ViewerEvent::ImageSetLoaded {
            count: 1,
            active_id: "a".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "ImageSetLoaded",
            "ImageSetLoaded must have type tag for Rust IPC dispatch"
        );
    }

    // --- ImageSelected ---

    #[test]
    fn event_image_selected_round_trip() {
        let event = ViewerEvent::ImageSelected {
            id: "page-007".into(),
            index: 6,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::ImageSelected { id, index } => {
                assert_eq!(id, "page-007");
                assert_eq!(index, 6);
            }
            other => panic!("expected ImageSelected, got {other:?}"),
        }
    }

    #[test]
    fn event_image_selected_from_handcrafted_json() {
        let json = r#"{"type": "ImageSelected", "id": "canvas-3", "index": 2}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::ImageSelected { id, index } => {
                assert_eq!(id, "canvas-3");
                assert_eq!(index, 2);
            }
            other => panic!("expected ImageSelected, got {other:?}"),
        }
    }

    // --- SetDrawingMode ---

    #[test]
    fn command_set_drawing_mode_round_trip() {
        let cmd = ViewerCommand::SetDrawingMode {
            enabled: true,
            style: OverlayStyle {
                stroke_color: "#ff0000".into(),
                fill_color: Some("rgba(255,0,0,0.2)".into()),
                stroke_width: 2.0,
            },
            group: Some("annotations".into()),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetDrawingMode {
                enabled,
                style,
                group,
            } => {
                assert!(enabled);
                assert_eq!(style.stroke_color, "#ff0000");
                assert_eq!(style.stroke_width, 2.0);
                assert_eq!(group.as_deref(), Some("annotations"));
            }
            other => panic!("expected SetDrawingMode, got {other:?}"),
        }
    }

    #[test]
    fn command_set_drawing_mode_has_type_tag() {
        let cmd = ViewerCommand::SetDrawingMode {
            enabled: false,
            style: OverlayStyle {
                stroke_color: "#000".into(),
                fill_color: None,
                stroke_width: 1.0,
            },
            group: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "SetDrawingMode",
            "SetDrawingMode must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_set_drawing_mode_disabled_no_group() {
        let cmd = ViewerCommand::SetDrawingMode {
            enabled: false,
            style: OverlayStyle {
                stroke_color: "#000".into(),
                fill_color: None,
                stroke_width: 1.0,
            },
            group: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetDrawingMode { enabled, group, .. } => {
                assert!(!enabled);
                assert_eq!(group, None);
            }
            other => panic!("expected SetDrawingMode, got {other:?}"),
        }
    }

    // --- OverlayCreated ---

    #[test]
    fn event_overlay_created_round_trip() {
        let event = ViewerEvent::OverlayCreated {
            id: "user-drawn-1".into(),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.1,
                    y: 0.2,
                    w: 0.3,
                    h: 0.4,
                },
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::OverlayCreated { id, geometry } => {
                assert_eq!(id, "user-drawn-1");
                match geometry {
                    OverlayGeometry::Rect { region } => {
                        assert_eq!(region.x, 0.1);
                        assert_eq!(region.w, 0.3);
                    }
                    other => panic!("expected Rect geometry, got {other:?}"),
                }
            }
            other => panic!("expected OverlayCreated, got {other:?}"),
        }
    }

    #[test]
    fn event_overlay_created_has_type_tag() {
        let event = ViewerEvent::OverlayCreated {
            id: "test".into(),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.0,
                    y: 0.0,
                    w: 1.0,
                    h: 1.0,
                },
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "OverlayCreated",
            "OverlayCreated must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_overlay_created_from_handcrafted_json() {
        let json = r#"{
            "type": "OverlayCreated",
            "id": "user-drawn-5",
            "geometry": {
                "type": "Rect",
                "region": {"x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4}
            }
        }"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::OverlayCreated { id, geometry } => {
                assert_eq!(id, "user-drawn-5");
                match geometry {
                    OverlayGeometry::Rect { region } => {
                        assert_eq!(region.x, 0.1);
                    }
                    other => panic!("expected Rect, got {other:?}"),
                }
            }
            other => panic!("expected OverlayCreated, got {other:?}"),
        }
    }

    // --- OverlayDeleted ---

    #[test]
    fn event_overlay_deleted_round_trip() {
        let event = ViewerEvent::OverlayDeleted {
            id: "user-drawn-3".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::OverlayDeleted { id } => {
                assert_eq!(id, "user-drawn-3");
            }
            other => panic!("expected OverlayDeleted, got {other:?}"),
        }
    }

    #[test]
    fn event_overlay_deleted_has_type_tag() {
        let event = ViewerEvent::OverlayDeleted { id: "test".into() };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "OverlayDeleted",
            "OverlayDeleted must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_overlay_deleted_from_handcrafted_json() {
        let json = r#"{"type": "OverlayDeleted", "id": "annot-99"}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::OverlayDeleted { id } => {
                assert_eq!(id, "annot-99");
            }
            other => panic!("expected OverlayDeleted, got {other:?}"),
        }
    }

    // --- OverlayResized ---

    #[test]
    fn event_overlay_resized_round_trip() {
        let event = ViewerEvent::OverlayResized {
            id: "region-42".into(),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.1,
                    y: 0.2,
                    w: 0.35,
                    h: 0.25,
                },
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::OverlayResized { id, geometry } => {
                assert_eq!(id, "region-42");
                match geometry {
                    OverlayGeometry::Rect { region } => {
                        assert_eq!(region.x, 0.1);
                        assert_eq!(region.y, 0.2);
                        assert_eq!(region.w, 0.35);
                        assert_eq!(region.h, 0.25);
                    }
                    other => panic!("expected Rect geometry, got {other:?}"),
                }
            }
            other => panic!("expected OverlayResized, got {other:?}"),
        }
    }

    #[test]
    fn event_overlay_resized_has_type_tag() {
        let event = ViewerEvent::OverlayResized {
            id: "test".into(),
            geometry: OverlayGeometry::Rect {
                region: Region {
                    x: 0.0,
                    y: 0.0,
                    w: 1.0,
                    h: 1.0,
                },
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "OverlayResized",
            "OverlayResized must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_overlay_resized_from_handcrafted_json() {
        let json = r#"{"type": "OverlayResized", "id": "region-42", "geometry": {"type": "Rect", "region": {"x": 0.1, "y": 0.2, "w": 0.35, "h": 0.25}}}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::OverlayResized { id, geometry } => {
                assert_eq!(id, "region-42");
                match geometry {
                    OverlayGeometry::Rect { region } => {
                        assert_eq!(region.x, 0.1);
                        assert_eq!(region.y, 0.2);
                        assert_eq!(region.w, 0.35);
                        assert_eq!(region.h, 0.25);
                    }
                    other => panic!("expected Rect geometry, got {other:?}"),
                }
            }
            other => panic!("expected OverlayResized, got {other:?}"),
        }
    }

    // --- MetadataSection ---

    #[test]
    fn metadata_section_round_trip() {
        let section = MetadataSection {
            heading: "Image".into(),
            entries: vec![
                MetadataEntry {
                    key: "Dimensions".into(),
                    value: "4096 x 3072".into(),
                },
                MetadataEntry {
                    key: "Format".into(),
                    value: "JPEG".into(),
                },
            ],
        };
        let json = serde_json::to_string(&section).unwrap();
        let back: MetadataSection = serde_json::from_str(&json).unwrap();
        assert_eq!(back.heading, "Image");
        assert_eq!(back.entries.len(), 2);
        assert_eq!(back.entries[0].key, "Dimensions");
        assert_eq!(back.entries[0].value, "4096 x 3072");
        assert_eq!(back.entries[1].key, "Format");
        assert_eq!(back.entries[1].value, "JPEG");
    }

    #[test]
    fn metadata_section_empty_entries_round_trip() {
        let section = MetadataSection {
            heading: "Empty".into(),
            entries: vec![],
        };
        let json = serde_json::to_string(&section).unwrap();
        let back: MetadataSection = serde_json::from_str(&json).unwrap();
        assert_eq!(back.heading, "Empty");
        assert!(back.entries.is_empty());
    }

    // --- MetadataEntry ---

    #[test]
    fn metadata_entry_round_trip() {
        let entry = MetadataEntry {
            key: "Camera".into(),
            value: "Canon EOS R5".into(),
        };
        let json = serde_json::to_string(&entry).unwrap();
        let back: MetadataEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back.key, "Camera");
        assert_eq!(back.value, "Canon EOS R5");
    }

    // --- SetMetadata ---

    #[test]
    fn command_set_metadata_round_trip() {
        let cmd = ViewerCommand::SetMetadata {
            sections: vec![
                MetadataSection {
                    heading: "Document".into(),
                    entries: vec![MetadataEntry {
                        key: "Title".into(),
                        value: "Codex Aureus".into(),
                    }],
                },
                MetadataSection {
                    heading: "EXIF".into(),
                    entries: vec![
                        MetadataEntry {
                            key: "Camera".into(),
                            value: "Phase One".into(),
                        },
                        MetadataEntry {
                            key: "ISO".into(),
                            value: "200".into(),
                        },
                    ],
                },
            ],
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetMetadata { sections } => {
                assert_eq!(sections.len(), 2);
                assert_eq!(sections[0].heading, "Document");
                assert_eq!(sections[0].entries.len(), 1);
                assert_eq!(sections[1].heading, "EXIF");
                assert_eq!(sections[1].entries.len(), 2);
            }
            other => panic!("expected SetMetadata, got {other:?}"),
        }
    }

    #[test]
    fn command_set_metadata_has_type_tag() {
        let cmd = ViewerCommand::SetMetadata { sections: vec![] };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "SetMetadata",
            "SetMetadata must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_set_metadata_empty_clears_panel() {
        let cmd = ViewerCommand::SetMetadata { sections: vec![] };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetMetadata { sections } => {
                assert!(sections.is_empty(), "empty sections should clear the panel");
            }
            other => panic!("expected SetMetadata, got {other:?}"),
        }
    }

    // --- SetMetadataVisible ---

    #[test]
    fn command_set_metadata_visible_round_trip() {
        let cmd = ViewerCommand::SetMetadataVisible { visible: true };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetMetadataVisible { visible } => {
                assert!(visible);
            }
            other => panic!("expected SetMetadataVisible, got {other:?}"),
        }
    }

    #[test]
    fn command_set_metadata_visible_has_type_tag() {
        let cmd = ViewerCommand::SetMetadataVisible { visible: false };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "SetMetadataVisible",
            "SetMetadataVisible must have type tag for JS dispatch"
        );
    }

    // --- MetadataPanelToggled ---

    #[test]
    fn event_metadata_panel_toggled_round_trip() {
        let event = ViewerEvent::MetadataPanelToggled { visible: true };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::MetadataPanelToggled { visible } => {
                assert!(visible);
            }
            other => panic!("expected MetadataPanelToggled, got {other:?}"),
        }
    }

    #[test]
    fn event_metadata_panel_toggled_has_type_tag() {
        let event = ViewerEvent::MetadataPanelToggled { visible: false };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "MetadataPanelToggled",
            "MetadataPanelToggled must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_metadata_panel_toggled_from_handcrafted_json() {
        let json = r#"{"type": "MetadataPanelToggled", "visible": true}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::MetadataPanelToggled { visible } => {
                assert!(visible);
            }
            other => panic!("expected MetadataPanelToggled, got {other:?}"),
        }
    }

    // --- PdfLoaded ---

    #[test]
    fn event_pdf_loaded_round_trip() {
        let event = ViewerEvent::PdfLoaded {
            page_count: 42,
            has_text: true,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::PdfLoaded {
                page_count,
                has_text,
            } => {
                assert_eq!(page_count, 42);
                assert!(has_text);
            }
            other => panic!("expected PdfLoaded, got {other:?}"),
        }
    }

    #[test]
    fn event_pdf_loaded_has_type_tag() {
        let event = ViewerEvent::PdfLoaded {
            page_count: 1,
            has_text: false,
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "PdfLoaded",
            "PdfLoaded must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_pdf_loaded_from_handcrafted_json() {
        let json = r#"{"type": "PdfLoaded", "page_count": 10, "has_text": false}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::PdfLoaded {
                page_count,
                has_text,
            } => {
                assert_eq!(page_count, 10);
                assert!(!has_text);
            }
            other => panic!("expected PdfLoaded, got {other:?}"),
        }
    }

    // --- PdfPageChanged ---

    #[test]
    fn event_pdf_page_changed_round_trip() {
        let event = ViewerEvent::PdfPageChanged {
            page: 3,
            total_pages: 20,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::PdfPageChanged { page, total_pages } => {
                assert_eq!(page, 3);
                assert_eq!(total_pages, 20);
            }
            other => panic!("expected PdfPageChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_pdf_page_changed_has_type_tag() {
        let event = ViewerEvent::PdfPageChanged {
            page: 0,
            total_pages: 5,
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "PdfPageChanged",
            "PdfPageChanged must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_pdf_page_changed_from_handcrafted_json() {
        let json = r#"{"type": "PdfPageChanged", "page": 7, "total_pages": 15}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::PdfPageChanged { page, total_pages } => {
                assert_eq!(page, 7);
                assert_eq!(total_pages, 15);
            }
            other => panic!("expected PdfPageChanged, got {other:?}"),
        }
    }

    // --- PdfTextSelected ---

    #[test]
    fn event_pdf_text_selected_round_trip() {
        let event = ViewerEvent::PdfTextSelected {
            text: "selected paragraph".into(),
            page: 2,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::PdfTextSelected { text, page } => {
                assert_eq!(text, "selected paragraph");
                assert_eq!(page, 2);
            }
            other => panic!("expected PdfTextSelected, got {other:?}"),
        }
    }

    #[test]
    fn event_pdf_text_selected_has_type_tag() {
        let event = ViewerEvent::PdfTextSelected {
            text: "test".into(),
            page: 0,
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "PdfTextSelected",
            "PdfTextSelected must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_pdf_text_selected_from_handcrafted_json() {
        let json = r#"{"type": "PdfTextSelected", "text": "hello world", "page": 4}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::PdfTextSelected { text, page } => {
                assert_eq!(text, "hello world");
                assert_eq!(page, 4);
            }
            other => panic!("expected PdfTextSelected, got {other:?}"),
        }
    }

    // --- LoadIiifManifest ---

    #[test]
    fn command_load_iiif_manifest_round_trip() {
        let cmd = ViewerCommand::LoadIiifManifest {
            manifest_url: "https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/manifest.json"
                .into(),
            initial_canvas_id: Some(
                "https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/canvas/f1".into(),
            ),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::LoadIiifManifest {
                manifest_url,
                initial_canvas_id,
            } => {
                assert_eq!(
                    manifest_url,
                    "https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/manifest.json"
                );
                assert_eq!(
                    initial_canvas_id,
                    Some("https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/canvas/f1".into())
                );
            }
            other => panic!("expected LoadIiifManifest, got {other:?}"),
        }
    }

    #[test]
    fn command_load_iiif_manifest_has_type_tag() {
        let cmd = ViewerCommand::LoadIiifManifest {
            manifest_url: "https://example.com/manifest.json".into(),
            initial_canvas_id: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "LoadIiifManifest",
            "LoadIiifManifest must have type tag for JS handleCommand dispatch"
        );
    }

    #[test]
    fn command_load_iiif_manifest_without_initial_canvas() {
        let cmd = ViewerCommand::LoadIiifManifest {
            manifest_url: "https://example.com/manifest.json".into(),
            initial_canvas_id: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            parsed.get("initial_canvas_id").is_some(),
            "initial_canvas_id should be present (as null)"
        );
    }

    // --- ManifestLoaded ---

    #[test]
    fn event_manifest_loaded_round_trip() {
        let event = ViewerEvent::ManifestLoaded {
            label: "Manuscript BnF Latin 1234".into(),
            canvas_count: 42,
            manifest_url: "https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/manifest.json"
                .into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::ManifestLoaded {
                label,
                canvas_count,
                manifest_url,
            } => {
                assert_eq!(label, "Manuscript BnF Latin 1234");
                assert_eq!(canvas_count, 42);
                assert_eq!(
                    manifest_url,
                    "https://gallica.bnf.fr/iiif/ark:/12148/btv1b84259980/manifest.json"
                );
            }
            other => panic!("expected ManifestLoaded, got {other:?}"),
        }
    }

    #[test]
    fn event_manifest_loaded_has_type_tag() {
        let event = ViewerEvent::ManifestLoaded {
            label: "Test".into(),
            canvas_count: 1,
            manifest_url: "https://example.com/manifest.json".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "ManifestLoaded",
            "ManifestLoaded must have type tag for Rust IPC dispatch"
        );
    }

    #[test]
    fn event_manifest_loaded_from_handcrafted_json() {
        let json = r#"{"type": "ManifestLoaded", "label": "Codex Aureus", "canvas_count": 150, "manifest_url": "https://example.com/m.json"}"#;
        let event: ViewerEvent = serde_json::from_str(json).unwrap();
        match event {
            ViewerEvent::ManifestLoaded {
                label,
                canvas_count,
                manifest_url,
            } => {
                assert_eq!(label, "Codex Aureus");
                assert_eq!(canvas_count, 150);
                assert_eq!(manifest_url, "https://example.com/m.json");
            }
            other => panic!("expected ManifestLoaded, got {other:?}"),
        }
    }

    // --- PreprocessingApplied ---

    #[test]
    fn event_preprocessing_applied_round_trip() {
        let event = ViewerEvent::PreprocessingApplied {
            contrast: 1.3,
            brightness: 10.0,
            rotation: 0.5,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::PreprocessingApplied {
                contrast,
                brightness,
                rotation,
            } => {
                assert!(
                    (contrast - 1.3).abs() < f64::EPSILON,
                    "contrast should round-trip"
                );
                assert!(
                    (brightness - 10.0).abs() < f64::EPSILON,
                    "brightness should round-trip"
                );
                assert!(
                    (rotation - 0.5).abs() < f64::EPSILON,
                    "rotation should round-trip"
                );
            }
            other => panic!("expected PreprocessingApplied, got {other:?}"),
        }
    }

    #[test]
    fn event_preprocessing_applied_has_type_tag() {
        let event = ViewerEvent::PreprocessingApplied {
            contrast: 1.0,
            brightness: 0.0,
            rotation: 0.0,
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "PreprocessingApplied",
            "PreprocessingApplied must have type tag"
        );
    }

    // --- PreprocessingReset ---

    #[test]
    fn event_preprocessing_reset_round_trip() {
        let event = ViewerEvent::PreprocessingReset;
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        assert!(
            matches!(back, ViewerEvent::PreprocessingReset),
            "expected PreprocessingReset"
        );
    }

    #[test]
    fn event_preprocessing_reset_has_type_tag() {
        let event = ViewerEvent::PreprocessingReset;
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "PreprocessingReset");
    }

    // --- CropRequested ---

    #[test]
    fn event_crop_requested_round_trip() {
        let event = ViewerEvent::CropRequested {
            region: Region {
                x: 0.1,
                y: 0.2,
                w: 0.6,
                h: 0.5,
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::CropRequested { region } => {
                assert!((region.x - 0.1).abs() < f64::EPSILON);
                assert!((region.y - 0.2).abs() < f64::EPSILON);
                assert!((region.w - 0.6).abs() < f64::EPSILON);
                assert!((region.h - 0.5).abs() < f64::EPSILON);
            }
            other => panic!("expected CropRequested, got {other:?}"),
        }
    }

    #[test]
    fn event_crop_requested_has_type_tag() {
        let event = ViewerEvent::CropRequested {
            region: Region {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
            },
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "CropRequested");
    }

    // --- RevertRequested ---

    #[test]
    fn event_revert_requested_round_trip() {
        let event = ViewerEvent::RevertRequested;
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        assert!(
            matches!(back, ViewerEvent::RevertRequested),
            "expected RevertRequested"
        );
    }

    #[test]
    fn event_revert_requested_has_type_tag() {
        let event = ViewerEvent::RevertRequested;
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "RevertRequested");
    }

    // --- DisplayModeChanged ---

    #[test]
    fn event_display_mode_changed_round_trip() {
        let event = ViewerEvent::DisplayModeChanged {
            mode: "binarized".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::DisplayModeChanged { mode } => {
                assert_eq!(mode, "binarized");
            }
            other => panic!("expected DisplayModeChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_display_mode_changed_has_type_tag() {
        let event = ViewerEvent::DisplayModeChanged {
            mode: "original".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "DisplayModeChanged");
    }

    // --- ControlsPanelToggled ---

    #[test]
    fn event_controls_panel_toggled_round_trip() {
        let event = ViewerEvent::ControlsPanelToggled { visible: true };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::ControlsPanelToggled { visible } => {
                assert!(visible);
            }
            other => panic!("expected ControlsPanelToggled, got {other:?}"),
        }
    }

    #[test]
    fn event_controls_panel_toggled_has_type_tag() {
        let event = ViewerEvent::ControlsPanelToggled { visible: false };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "ControlsPanelToggled");
    }

    // --- SetControlsVisible command ---

    #[test]
    fn command_set_controls_visible_round_trip() {
        let cmd = ViewerCommand::SetControlsVisible { visible: true };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetControlsVisible { visible } => {
                assert!(visible);
            }
            other => panic!("expected SetControlsVisible, got {other:?}"),
        }
    }

    #[test]
    fn command_set_controls_visible_has_type_tag() {
        let cmd = ViewerCommand::SetControlsVisible { visible: false };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "SetControlsVisible");
    }

    // --- SetPreprocessingValues command ---

    #[test]
    fn command_set_preprocessing_values_round_trip() {
        let cmd = ViewerCommand::SetPreprocessingValues {
            contrast: 1.5,
            brightness: -20.0,
            rotation: 5.0,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetPreprocessingValues {
                contrast,
                brightness,
                rotation,
            } => {
                assert!((contrast - 1.5).abs() < f64::EPSILON);
                assert!((brightness - (-20.0)).abs() < f64::EPSILON);
                assert!((rotation - 5.0).abs() < f64::EPSILON);
            }
            other => panic!("expected SetPreprocessingValues, got {other:?}"),
        }
    }

    #[test]
    fn command_set_preprocessing_values_has_type_tag() {
        let cmd = ViewerCommand::SetPreprocessingValues {
            contrast: 1.0,
            brightness: 0.0,
            rotation: 0.0,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "SetPreprocessingValues");
    }

    // --- AutoSegmentRequested event ---

    #[test]
    fn event_auto_segment_requested_round_trip() {
        let event = ViewerEvent::AutoSegmentRequested;
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        assert!(
            matches!(back, ViewerEvent::AutoSegmentRequested),
            "expected AutoSegmentRequested, got {back:?}"
        );
    }

    #[test]
    fn event_auto_segment_requested_has_type_tag() {
        let event = ViewerEvent::AutoSegmentRequested;
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "AutoSegmentRequested");
    }

    // --- ExtractFeaturesRequested event ---

    #[test]
    fn event_extract_features_requested_round_trip() {
        let event = ViewerEvent::ExtractFeaturesRequested;
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        assert!(
            matches!(back, ViewerEvent::ExtractFeaturesRequested),
            "expected ExtractFeaturesRequested, got {back:?}"
        );
    }

    #[test]
    fn event_extract_features_requested_has_type_tag() {
        let event = ViewerEvent::ExtractFeaturesRequested;
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "ExtractFeaturesRequested");
    }

    // --- AllRegionsCleared event ---

    #[test]
    fn event_all_regions_cleared_round_trip() {
        let event = ViewerEvent::AllRegionsCleared;
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        assert!(
            matches!(back, ViewerEvent::AllRegionsCleared),
            "expected AllRegionsCleared, got {back:?}"
        );
    }

    #[test]
    fn event_all_regions_cleared_has_type_tag() {
        let event = ViewerEvent::AllRegionsCleared;
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "AllRegionsCleared");
    }

    // --- ExtractionComplete command ---

    #[test]
    fn command_extraction_complete_round_trip() {
        let cmd = ViewerCommand::ExtractionComplete {
            success: true,
            message: "Features extracted for 3 regions".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::ExtractionComplete { success, message } => {
                assert!(success);
                assert_eq!(message, "Features extracted for 3 regions");
            }
            other => panic!("expected ExtractionComplete, got {other:?}"),
        }
    }

    #[test]
    fn command_extraction_complete_has_type_tag() {
        let cmd = ViewerCommand::ExtractionComplete {
            success: false,
            message: "Failed".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "ExtractionComplete");
    }

    // --- ColumnType ---

    #[test]
    fn column_type_round_trip() {
        let ct = ColumnType::Number;
        let json = serde_json::to_string(&ct).unwrap();
        let back: ColumnType = serde_json::from_str(&json).unwrap();
        assert_eq!(
            ct, back,
            "ColumnType::Number should survive JSON round-trip"
        );
    }

    #[test]
    fn column_type_all_variants_have_distinct_serialization() {
        let variants = [
            ColumnType::Text,
            ColumnType::Number,
            ColumnType::Date,
            ColumnType::Boolean,
            ColumnType::Tag,
        ];
        let jsons: Vec<String> = variants
            .iter()
            .map(|v| serde_json::to_string(v).unwrap())
            .collect();
        let mut unique = jsons.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(
            unique.len(),
            5,
            "all 5 ColumnType variants must serialize to distinct strings, got: {jsons:?}"
        );
    }

    // --- TableColumn ---

    #[test]
    fn table_column_round_trip() {
        let col = TableColumn {
            id: "amount".into(),
            label: "Amount".into(),
            column_type: ColumnType::Number,
            width: Some(150),
            sortable: true,
            filterable: false,
            editable: true,
            visible: true,
        };
        let json = serde_json::to_string(&col).unwrap();
        let back: TableColumn = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "amount");
        assert_eq!(back.label, "Amount");
        assert_eq!(back.column_type, ColumnType::Number);
        assert_eq!(back.width, Some(150));
        assert!(back.sortable);
        assert!(!back.filterable);
        assert!(back.editable);
        assert!(back.visible);
    }

    #[test]
    fn table_column_default_has_sensible_values() {
        let col = TableColumn::default();
        assert_eq!(
            col.column_type,
            ColumnType::Text,
            "default column type should be Text"
        );
        assert!(col.sortable, "columns should be sortable by default");
        assert!(col.filterable, "columns should be filterable by default");
        assert!(!col.editable, "columns should not be editable by default");
        assert!(col.visible, "columns should be visible by default");
        assert_eq!(col.width, None, "default width should be None (auto-size)");
    }

    // --- TableRow ---

    #[test]
    fn table_row_round_trip() {
        let mut cells = std::collections::HashMap::new();
        cells.insert("name".to_string(), "Alice".to_string());
        cells.insert("age".to_string(), "30".to_string());
        let row = TableRow {
            id: "row-1".into(),
            cells,
        };
        let json = serde_json::to_string(&row).unwrap();
        let back: TableRow = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "row-1");
        assert_eq!(back.cells.get("name").unwrap(), "Alice");
        assert_eq!(back.cells.get("age").unwrap(), "30");
    }

    // --- TableConfig ---

    #[test]
    fn table_config_round_trip() {
        let config = TableConfig {
            row_height: Some(40),
            show_row_numbers: true,
            enable_multi_select: true,
            enable_inline_edit: false,
            frozen_columns: Some(2),
        };
        let json = serde_json::to_string(&config).unwrap();
        let back: TableConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.row_height, Some(40));
        assert!(back.show_row_numbers);
        assert!(back.enable_multi_select);
        assert!(!back.enable_inline_edit);
        assert_eq!(back.frozen_columns, Some(2));
    }

    #[test]
    fn table_config_default_has_sensible_values() {
        let config = TableConfig::default();
        assert_eq!(config.row_height, None, "default row_height should be None");
        assert!(
            !config.show_row_numbers,
            "row numbers should be off by default"
        );
        assert!(
            !config.enable_multi_select,
            "multi-select should be off by default"
        );
        assert!(
            !config.enable_inline_edit,
            "inline edit should be off by default"
        );
        assert_eq!(config.frozen_columns, None, "no frozen columns by default");
    }

    // --- LoadTable command ---

    #[test]
    fn command_load_table_round_trip() {
        let mut cells = std::collections::HashMap::new();
        cells.insert("name".to_string(), "Bob".to_string());
        let cmd = ViewerCommand::LoadTable {
            columns: vec![TableColumn {
                id: "name".into(),
                label: "Name".into(),
                ..TableColumn::default()
            }],
            rows: vec![TableRow {
                id: "r1".into(),
                cells,
            }],
            config: TableConfig::default(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::LoadTable {
                columns,
                rows,
                config,
            } => {
                assert_eq!(columns.len(), 1);
                assert_eq!(columns[0].id, "name");
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].id, "r1");
                assert_eq!(rows[0].cells.get("name").unwrap(), "Bob");
                assert_eq!(config, TableConfig::default());
            }
            other => panic!("expected LoadTable, got {other:?}"),
        }
    }

    #[test]
    fn command_load_table_has_type_tag() {
        let cmd = ViewerCommand::LoadTable {
            columns: vec![],
            rows: vec![],
            config: TableConfig::default(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "LoadTable");
    }

    // --- UpdateTableData command ---

    #[test]
    fn command_update_table_data_round_trip() {
        let mut cells = std::collections::HashMap::new();
        cells.insert("col1".to_string(), "val1".to_string());
        let cmd = ViewerCommand::UpdateTableData {
            rows: vec![TableRow {
                id: "r2".into(),
                cells,
            }],
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::UpdateTableData { rows } => {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].id, "r2");
            }
            other => panic!("expected UpdateTableData, got {other:?}"),
        }
    }

    #[test]
    fn command_update_table_data_has_type_tag() {
        let cmd = ViewerCommand::UpdateTableData { rows: vec![] };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "UpdateTableData");
    }

    // --- SetTableSelection command ---

    #[test]
    fn command_set_table_selection_round_trip() {
        let cmd = ViewerCommand::SetTableSelection {
            row_ids: vec!["r1".into(), "r3".into()],
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetTableSelection { row_ids } => {
                assert_eq!(row_ids, vec!["r1".to_string(), "r3".to_string()]);
            }
            other => panic!("expected SetTableSelection, got {other:?}"),
        }
    }

    #[test]
    fn command_set_table_selection_has_type_tag() {
        let cmd = ViewerCommand::SetTableSelection {
            row_ids: vec!["x".into()],
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "SetTableSelection");
    }

    // --- TableReady event ---

    #[test]
    fn event_table_ready_round_trip() {
        let event = ViewerEvent::TableReady {
            row_count: 100,
            column_count: 5,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableReady {
                row_count,
                column_count,
            } => {
                assert_eq!(row_count, 100);
                assert_eq!(column_count, 5);
            }
            other => panic!("expected TableReady, got {other:?}"),
        }
    }

    #[test]
    fn event_table_ready_has_type_tag() {
        let event = ViewerEvent::TableReady {
            row_count: 0,
            column_count: 0,
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableReady");
    }

    // --- TableRowClicked event ---

    #[test]
    fn event_table_row_clicked_round_trip() {
        let event = ViewerEvent::TableRowClicked {
            row_id: "row-42".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableRowClicked { row_id } => {
                assert_eq!(row_id, "row-42");
            }
            other => panic!("expected TableRowClicked, got {other:?}"),
        }
    }

    #[test]
    fn event_table_row_clicked_has_type_tag() {
        let event = ViewerEvent::TableRowClicked { row_id: "x".into() };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableRowClicked");
    }

    // --- TableRowDoubleClicked event ---

    #[test]
    fn event_table_row_double_clicked_round_trip() {
        let event = ViewerEvent::TableRowDoubleClicked {
            row_id: "row-7".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableRowDoubleClicked { row_id } => {
                assert_eq!(row_id, "row-7");
            }
            other => panic!("expected TableRowDoubleClicked, got {other:?}"),
        }
    }

    #[test]
    fn event_table_row_double_clicked_has_type_tag() {
        let event = ViewerEvent::TableRowDoubleClicked { row_id: "x".into() };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableRowDoubleClicked");
    }

    // --- TableCellEdited event ---

    #[test]
    fn event_table_cell_edited_round_trip() {
        let event = ViewerEvent::TableCellEdited {
            row_id: "r1".into(),
            column_id: "name".into(),
            old_value: "Alice".into(),
            new_value: "Bob".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableCellEdited {
                row_id,
                column_id,
                old_value,
                new_value,
            } => {
                assert_eq!(row_id, "r1");
                assert_eq!(column_id, "name");
                assert_eq!(old_value, "Alice");
                assert_eq!(new_value, "Bob");
            }
            other => panic!("expected TableCellEdited, got {other:?}"),
        }
    }

    #[test]
    fn event_table_cell_edited_has_type_tag() {
        let event = ViewerEvent::TableCellEdited {
            row_id: "r1".into(),
            column_id: "c1".into(),
            old_value: "a".into(),
            new_value: "b".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableCellEdited");
    }

    // --- TableSelectionChanged event ---

    #[test]
    fn event_table_selection_changed_round_trip() {
        let event = ViewerEvent::TableSelectionChanged {
            row_ids: vec!["r1".into(), "r3".into(), "r5".into()],
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableSelectionChanged { row_ids } => {
                assert_eq!(row_ids, vec!["r1", "r3", "r5"]);
            }
            other => panic!("expected TableSelectionChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_table_selection_changed_has_type_tag() {
        let event = ViewerEvent::TableSelectionChanged {
            row_ids: vec!["x".into()],
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableSelectionChanged");
    }

    // --- TableSortChanged event ---

    #[test]
    fn event_table_sort_changed_round_trip() {
        let event = ViewerEvent::TableSortChanged {
            column_id: "date".into(),
            ascending: false,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableSortChanged {
                column_id,
                ascending,
            } => {
                assert_eq!(column_id, "date");
                assert!(!ascending);
            }
            other => panic!("expected TableSortChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_table_sort_changed_has_type_tag() {
        let event = ViewerEvent::TableSortChanged {
            column_id: "x".into(),
            ascending: true,
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableSortChanged");
    }

    // --- TableFilterChanged event ---

    #[test]
    fn event_table_filter_changed_round_trip() {
        let event = ViewerEvent::TableFilterChanged {
            column_id: "status".into(),
            value: "active".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableFilterChanged { column_id, value } => {
                assert_eq!(column_id, "status");
                assert_eq!(value, "active");
            }
            other => panic!("expected TableFilterChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_table_filter_changed_has_type_tag() {
        let event = ViewerEvent::TableFilterChanged {
            column_id: "x".into(),
            value: "y".into(),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableFilterChanged");
    }

    // --- TableColumnState ---

    #[test]
    fn table_column_state_round_trip() {
        let state = TableColumnState {
            column_id: "name".into(),
            visible: true,
            width: 150,
        };
        let json = serde_json::to_string(&state).unwrap();
        let back: TableColumnState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.column_id, "name", "column_id must survive round-trip");
        assert_eq!(back.visible, true, "visible must survive round-trip");
        assert_eq!(back.width, 150, "width must survive round-trip");
    }

    #[test]
    fn table_column_state_fields_present_in_json() {
        let state = TableColumnState {
            column_id: "col-1".into(),
            visible: false,
            width: 200,
        };
        let json = serde_json::to_string(&state).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["column_id"], "col-1");
        assert_eq!(parsed["visible"], false);
        assert_eq!(parsed["width"], 200);
    }

    // --- SetColumnVisibility command ---

    #[test]
    fn command_set_column_visibility_round_trip() {
        let cmd = ViewerCommand::SetColumnVisibility {
            column_id: "pages".into(),
            visible: false,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetColumnVisibility { column_id, visible } => {
                assert_eq!(column_id, "pages");
                assert_eq!(visible, false);
            }
            other => panic!("expected SetColumnVisibility, got {other:?}"),
        }
    }

    #[test]
    fn command_set_column_visibility_has_type_tag() {
        let cmd = ViewerCommand::SetColumnVisibility {
            column_id: "x".into(),
            visible: true,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "SetColumnVisibility");
    }

    // --- SetQuickFilter command ---

    #[test]
    fn command_set_quick_filter_round_trip() {
        let cmd = ViewerCommand::SetQuickFilter {
            text: "Codex".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetQuickFilter { text } => {
                assert_eq!(text, "Codex");
            }
            other => panic!("expected SetQuickFilter, got {other:?}"),
        }
    }

    #[test]
    fn command_set_quick_filter_has_type_tag() {
        let cmd = ViewerCommand::SetQuickFilter {
            text: "search".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed["type"], "SetQuickFilter",
            "SetQuickFilter must have type tag for JS dispatch"
        );
    }

    #[test]
    fn command_set_quick_filter_empty_text_round_trip() {
        let cmd = ViewerCommand::SetQuickFilter {
            text: String::new(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: ViewerCommand = serde_json::from_str(&json).unwrap();
        match back {
            ViewerCommand::SetQuickFilter { text } => {
                assert_eq!(text, "", "empty text should clear the filter");
            }
            other => panic!("expected SetQuickFilter, got {other:?}"),
        }
    }

    // --- TableColumnsChanged event ---

    #[test]
    fn event_table_columns_changed_round_trip() {
        let event = ViewerEvent::TableColumnsChanged {
            columns: vec![
                TableColumnState {
                    column_id: "name".into(),
                    visible: true,
                    width: 200,
                },
                TableColumnState {
                    column_id: "date".into(),
                    visible: false,
                    width: 120,
                },
            ],
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableColumnsChanged { columns } => {
                assert_eq!(columns.len(), 2, "must preserve all column states");
                assert_eq!(columns[0].column_id, "name");
                assert_eq!(columns[0].visible, true);
                assert_eq!(columns[0].width, 200);
                assert_eq!(columns[1].column_id, "date");
                assert_eq!(columns[1].visible, false);
                assert_eq!(columns[1].width, 120);
            }
            other => panic!("expected TableColumnsChanged, got {other:?}"),
        }
    }

    #[test]
    fn event_table_columns_changed_has_type_tag() {
        let event = ViewerEvent::TableColumnsChanged {
            columns: vec![TableColumnState {
                column_id: "x".into(),
                visible: true,
                width: 100,
            }],
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "TableColumnsChanged");
    }

    #[test]
    fn event_table_columns_changed_empty_columns() {
        let event = ViewerEvent::TableColumnsChanged { columns: vec![] };
        let json = serde_json::to_string(&event).unwrap();
        let back: ViewerEvent = serde_json::from_str(&json).unwrap();
        match back {
            ViewerEvent::TableColumnsChanged { columns } => {
                assert_eq!(columns.len(), 0, "empty columns vec must round-trip");
            }
            other => panic!("expected TableColumnsChanged, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    fn arb_region() -> impl Strategy<Value = Region> {
        (0.0..=1.0_f64, 0.0..=1.0_f64, 0.0..=1.0_f64, 0.0..=1.0_f64)
            .prop_map(|(x, y, w, h)| Region { x, y, w, h })
    }

    proptest! {
        #[test]
        fn region_round_trip_idempotent(region in arb_region()) {
            let json1 = serde_json::to_string(&region).unwrap();
            let back1: Region = serde_json::from_str(&json1).unwrap();
            let json2 = serde_json::to_string(&back1).unwrap();
            let back2: Region = serde_json::from_str(&json2).unwrap();
            // JSON float serialization may lose 1 ULP on the first trip.
            // The IPC contract requires idempotence from the second trip
            // onward: once a value crosses the wire, re-sending it produces
            // identical bytes.
            prop_assert_eq!(json2, serde_json::to_string(&back2).unwrap());
            prop_assert_eq!(back1, back2);
        }

        #[test]
        fn overlay_round_trip_with_arbitrary_data(
            key in "[a-z]{1,8}",
            int_val in any::<i64>(),
        ) {
            let data = serde_json::json!({ key: int_val });
            let overlay = Overlay {
                id: "prop-test".into(),
                group: None,
                geometry: OverlayGeometry::Rect {
                    region: Region { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
                },
                style: OverlayStyle {
                    stroke_color: "#000".into(),
                    fill_color: None,
                    stroke_width: 1.0,
                },
                label: None,
                data: Some(data.clone()),
                interactive: false,
            };
            let json = serde_json::to_string(&overlay).unwrap();
            let back: Overlay = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(back.data.unwrap(), data);
        }

        #[test]
        fn image_set_entry_round_trip_arbitrary(
            id in "[a-z0-9]{1,16}",
            label in proptest::option::of("[A-Za-z ]{1,20}"),
            thumb in proptest::option::of("https?://[a-z]{1,8}\\.com/[a-z]{1,8}"),
        ) {
            let entry = ImageSetEntry {
                id,
                source: ImageSource::LocalDirect {
                    file_path: PathBuf::from("/test/img.jpg"),
                },
                label,
                thumbnail_url: thumb,
            };
            let json = serde_json::to_string(&entry).unwrap();
            let back: ImageSetEntry = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(entry.id, back.id);
            prop_assert_eq!(entry.label, back.label);
            prop_assert_eq!(entry.thumbnail_url, back.thumbnail_url);
        }

        #[test]
        fn viewer_id_round_trip_arbitrary(id in any::<u64>()) {
            let vid = ViewerId(id);
            let json = serde_json::to_string(&vid).unwrap();
            let back: ViewerId = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(vid, back);
        }
    }
}
