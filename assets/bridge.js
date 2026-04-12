// IPC bridge between the Rust host and the JavaScript viewer layer.
//
// Commands arrive from Rust via handleCommand() (called by wry's evaluate_script).
// Events are sent back to Rust via sendEvent() -> window.ipc.postMessage().
//
// Coordinate convention (ADR-004):
// - The public Rust API uses normalized coordinates (0.0-1.0) for both axes.
// - OpenSeadragon uses viewport coordinates where width = 1.0 and
//   height = imageHeight / imageWidth (the aspect ratio).
// - All conversion between these systems happens in this file only.
//
// Contract:
// - handleCommand() MUST NOT throw. Errors are caught and sent back as Error events.
// - sendEvent() sends a JSON object with a "type" field matching a ViewerEvent variant.
// - On page load, a Ready event is sent to signal the Rust host.

// ---------------------------------------------------------------------------
// Rendering mode
// ---------------------------------------------------------------------------

/** @type {string|null} Current rendering mode: "image", "pdf-interactive", "pdf-rasterized", or null. */
var _currentMode = null;

// ---------------------------------------------------------------------------
// PDF.js configuration
// ---------------------------------------------------------------------------

if (typeof pdfjsLib !== "undefined") {
    pdfjsLib.GlobalWorkerOptions.workerSrc = "/assets/pdfjs/pdf.worker.min.js";
}

// ---------------------------------------------------------------------------
// PDF state
// ---------------------------------------------------------------------------

/** @type {Object|null} The loaded PDF.js document object. */
var _pdfDoc = null;

/** @type {number} Current page number (0-indexed). */
var _pdfCurrentPage = 0;

/** @type {number} Total page count in the loaded PDF. */
var _pdfPageCount = 0;

/** @type {string|null} Filename of the currently loaded PDF (for rasterized mode URL construction). */
var _pdfFilename = null;

/** @type {boolean} Whether the loaded PDF has extractable text (from /pdf/info endpoint). */
var _pdfHasText = false;

// ---------------------------------------------------------------------------
// Image set state
// ---------------------------------------------------------------------------

/** @type {Array<Object>|null} The current image set entries, or null if no set loaded. */
var _imageSet = null;

/** @type {number} Index of the currently active image in the set (-1 if no set). */
var _imageSetActiveIndex = -1;

// ---------------------------------------------------------------------------
// Metadata panel state
// ---------------------------------------------------------------------------

/** @type {Array<Object>} App-provided metadata sections (from SetMetadata command). */
var _metadataSections = [];

/** @type {Array<Object>} Intrinsic viewer metadata sections (auto-populated). */
var _intrinsicMetadataSections = [];

/** @type {boolean} Whether the metadata panel is currently visible. */
var _metadataPanelVisible = false;

// ---------------------------------------------------------------------------
// Controls panel state
// ---------------------------------------------------------------------------

/** @type {boolean} Whether the controls panel is currently visible. */
var _controlsPanelVisible = false;

/** @type {string} Current display mode: "original", "processed", or "binarized". */
var _displayMode = "original";

/** @type {number} Current contrast slider value (CSS filter multiplier). */
var _contrastValue = 1.0;

/** @type {number} Current brightness slider value (-50 to 50 offset). */
var _brightnessValue = 0;

/** @type {number} Current rotation slider value (-10 to 10 degrees). */
var _rotationValue = 0.0;

/** @type {boolean} Whether the binarized image is currently displayed. */
var _binarizedActive = false;

/** @type {boolean} Whether crop mode is active (waiting for region selection). */
var _cropMode = false;

/** @type {Object|null} Pending crop region from RegionSelected event. */
var _pendingCropRegion = null;

/** @type {{startNorm: {x: number, y: number}, endNorm: {x: number, y: number}}|null} Crop selection to render until confirm/cancel. */
var _cropSelection = null;

/** @type {boolean} Whether Apply has been clicked and we await host response. */
var _applyPending = false;

// ---------------------------------------------------------------------------
// AG Grid table state
// ---------------------------------------------------------------------------

/** @type {Object|null} The AG Grid API instance for the current table. */
var _gridApi = null;

/** @type {Object|null} The TableConfig from the most recent LoadTable command. */
var _tableConfig = null;

// ---------------------------------------------------------------------------
// Overlay storage
// ---------------------------------------------------------------------------

/** @type {Array<Object>} In-memory overlay objects mirroring the Rust Overlay struct. */
window._overlays = [];

/** @type {HTMLCanvasElement|null} The canvas element drawn over the OSD viewer. */
window._overlayCanvas = null;

/** @type {CanvasRenderingContext2D|null} */
window._overlayCtx = null;

// ---------------------------------------------------------------------------
// Drawing mode state
// ---------------------------------------------------------------------------

/** @type {boolean} Whether drawing mode is active (user can draw persistent overlays). */
var _drawingMode = false;

/** @type {Object|null} OverlayStyle applied to user-drawn overlays. */
var _drawingStyle = null;

/** @type {string|null} Group name assigned to user-drawn overlays. */
var _drawingGroup = null;

/** @type {number} Counter for generating unique ids for user-drawn overlays. */
var _drawingCounter = 0;

/** @type {boolean} Whether a drawing gesture is currently in progress. */
var _isDrawing = false;

/** @type {{x: number, y: number}|null} Start point of drawing gesture in canvas pixels. */
var _drawStart = null;

/** @type {{x: number, y: number}|null} Current point of drawing gesture in canvas pixels. */
var _drawCurrent = null;

// ---------------------------------------------------------------------------
// Selected overlay state (for Delete key deletion)
// ---------------------------------------------------------------------------

/** @type {string|null} The id of the last-clicked overlay (for keyboard deletion). */
var _selectedOverlayId = null;

// ---------------------------------------------------------------------------
// Resize/move interaction state
// ---------------------------------------------------------------------------

/** @type {boolean} Whether a resize drag is in progress. */
var _isResizing = false;

/** @type {string|null} Which handle is being dragged: "nw","n","ne","e","se","s","sw","w", or null. */
var _resizeHandle = null;

/** @type {Object|null} The original geometry (shallow copy of region) when resize started. */
var _resizeOriginalRegion = null;

/** @type {boolean} Whether a move drag is in progress. */
var _isMoving = false;

/** @type {{x: number, y: number}|null} Normalized position where move drag started. */
var _moveStartNorm = null;

/** @type {Object|null} The original geometry (shallow copy of region) when move started. */
var _moveOriginalRegion = null;

// ---------------------------------------------------------------------------
// Region selection state
// ---------------------------------------------------------------------------

/** @type {boolean} Whether a region selection drag is in progress. */
var _regionSelecting = false;

/** @type {{x: number, y: number}|null} Start point of region selection in canvas pixels. */
var _regionStart = null;

/** @type {{x: number, y: number}|null} Current point of region selection in canvas pixels. */
var _regionCurrent = null;

// ---------------------------------------------------------------------------
// Highlight state
// ---------------------------------------------------------------------------

/** @type {Array<{region: Object, color: string, opacity: number, timer: number}>} */
var _highlights = [];

// ---------------------------------------------------------------------------
// Viewport change debounce
// ---------------------------------------------------------------------------

/** @type {number|null} Timer id for debounced viewport change events. */
var _viewportChangeTimer = null;

// ---------------------------------------------------------------------------
// IPC
// ---------------------------------------------------------------------------

/**
 * Send an event back to the Rust IPC host.
 * @param {Object} event - An object with a "type" field matching a ViewerEvent variant.
 */
function sendEvent(event) {
    try {
        if (window.ipc && window.ipc.postMessage) {
            window.ipc.postMessage(JSON.stringify(event));
        } else {
            console.log("No IPC connection, event:", JSON.stringify(event));
        }
    } catch (e) {
        console.error("sendEvent failed:", e);
    }
}

// ---------------------------------------------------------------------------
// Server port detection
// ---------------------------------------------------------------------------

/** @type {string} The server port, extracted from the page URL. */
var _serverPort = window.location.port || "80";

// ---------------------------------------------------------------------------
// IIIF tile source registration
// ---------------------------------------------------------------------------

/**
 * Register a tile source with the server and return its IIIF identifier.
 * @param {Object} params - Registration parameters.
 * @param {string} params.source_type - "image" or "pdf_page".
 * @param {string} params.path - File path.
 * @param {number} [params.page] - Page number (for pdf_page).
 * @param {number} [params.dpi] - DPI (for pdf_page).
 * @returns {Promise<string>} The IIIF identifier.
 */
function registerTileSource(params) {
    return fetch("/iiif/register", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(params)
    })
    .then(function (response) {
        if (!response.ok) {
            return response.text().then(function (text) {
                throw new Error("Registration failed (" + response.status + "): " + text);
            });
        }
        return response.json();
    })
    .then(function (data) {
        return data.identifier;
    });
}

// ---------------------------------------------------------------------------
// File registry for arbitrary-path serving
// ---------------------------------------------------------------------------

/**
 * Check whether a path is absolute (Unix or Windows).
 * @param {string} p - File path to check.
 * @returns {boolean} True if the path is absolute.
 */
function isAbsolutePath(p) {
    if (!p || p.length === 0) return false;
    if (p.charAt(0) === "/") return true;
    if (p.length >= 3 && p.charAt(1) === ":" &&
        (p.charAt(2) === "/" || p.charAt(2) === "\\")) return true;
    return false;
}

/**
 * Register a file path with the server for serving via `/file/{token}`.
 * @param {string} filePath - Absolute filesystem path to register.
 * @returns {Promise<string>} The opaque token for retrieving the file.
 */
function registerFileForServing(filePath) {
    return fetch("/files/register", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ path: filePath })
    })
    .then(function (response) {
        if (!response.ok) {
            return response.text().then(function (text) {
                throw new Error("File registration failed (" + response.status + "): " + text);
            });
        }
        return response.json();
    })
    .then(function (data) {
        return data.token;
    });
}

// ---------------------------------------------------------------------------
// Coordinate conversion (ADR-004)
//
// Normalized (0.0-1.0) uses independent axes: x spans image width, y spans
// image height. OSD viewport uses width=1.0 and height=aspectRatio where
// aspectRatio = imageHeight / imageWidth.
// ---------------------------------------------------------------------------

/**
 * Get the aspect ratio (height / width) of the currently loaded image.
 * Returns 1.0 if no image is loaded.
 * @returns {number}
 */
function imageAspectRatio() {
    var viewer = window.vitrineViewer;
    if (!viewer || !viewer.world || viewer.world.getItemCount() === 0) {
        return 1.0;
    }
    var tiledImage = viewer.world.getItemAt(0);
    var bounds = tiledImage.getContentSize();
    return bounds.y / bounds.x;
}

/**
 * Convert normalized coordinates to OSD viewport coordinates.
 * @param {number} nx - Normalized x (0.0-1.0)
 * @param {number} ny - Normalized y (0.0-1.0)
 * @returns {{x: number, y: number}}
 */
function normalizedToViewport(nx, ny) {
    var ar = imageAspectRatio();
    return { x: nx, y: ny * ar };
}

/**
 * Convert OSD viewport coordinates to normalized coordinates.
 * @param {number} vx - Viewport x
 * @param {number} vy - Viewport y
 * @returns {{x: number, y: number}}
 */
function viewportToNormalized(vx, vy) {
    var ar = imageAspectRatio();
    return { x: vx, y: vy / ar };
}

/**
 * Convert normalized coordinates to canvas pixel coordinates.
 * @param {number} nx - Normalized x (0.0-1.0)
 * @param {number} ny - Normalized y (0.0-1.0)
 * @returns {{x: number, y: number}}
 */
function normalizedToCanvasPixel(nx, ny) {
    var viewer = window.vitrineViewer;
    if (!viewer || !viewer.viewport) {
        return { x: 0, y: 0 };
    }
    var vp = normalizedToViewport(nx, ny);
    var viewerPoint = viewer.viewport.viewportToViewerElementCoordinates(
        new OpenSeadragon.Point(vp.x, vp.y)
    );
    return { x: viewerPoint.x, y: viewerPoint.y };
}

/**
 * Convert canvas pixel coordinates to normalized coordinates.
 * @param {number} cx - Canvas pixel x
 * @param {number} cy - Canvas pixel y
 * @returns {{x: number, y: number}}
 */
function canvasPixelToNormalized(cx, cy) {
    var viewer = window.vitrineViewer;
    if (!viewer || !viewer.viewport) {
        return { x: 0, y: 0 };
    }
    var viewportPoint = viewer.viewport.viewerElementToViewportCoordinates(
        new OpenSeadragon.Point(cx, cy)
    );
    return viewportToNormalized(viewportPoint.x, viewportPoint.y);
}

// ---------------------------------------------------------------------------
// Overlay canvas setup
// ---------------------------------------------------------------------------

/**
 * Create and attach the overlay canvas to the OSD viewer container.
 * Called once when the OSD viewer is first created.
 */
function setupOverlayCanvas() {
    var container = document.getElementById("osd-container");
    if (!container) return;

    var canvas = document.createElement("canvas");
    canvas.id = "overlay-canvas";
    canvas.style.position = "absolute";
    canvas.style.top = "0";
    canvas.style.left = "0";
    canvas.style.width = "100%";
    canvas.style.height = "100%";
    canvas.style.pointerEvents = "none";
    canvas.style.zIndex = "10";
    container.style.position = "relative";
    container.appendChild(canvas);

    window._overlayCanvas = canvas;
    window._overlayCtx = canvas.getContext("2d");

    resizeOverlayCanvas();

    // Attach interactive event listeners to the canvas.
    // pointerEvents is "none" by default so OSD gets all gestures.
    // We use an OSD MouseTracker instead for click/drag detection.
    setupInteractionHandlers();
}

/**
 * Resize the overlay canvas to match the viewer container pixel dimensions.
 */
function resizeOverlayCanvas() {
    var canvas = window._overlayCanvas;
    if (!canvas) return;
    var container = document.getElementById("osd-container");
    if (!container) return;
    var dpr = window.devicePixelRatio || 1;
    canvas.width = container.clientWidth * dpr;
    canvas.height = container.clientHeight * dpr;
    var ctx = window._overlayCtx;
    if (ctx) {
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }
}

/**
 * Attach OSD event listeners to keep the overlay canvas in sync.
 */
function attachViewerEventListeners() {
    var viewer = window.vitrineViewer;
    if (!viewer) return;

    viewer.addHandler("update-viewport", function () {
        redrawOverlays();
    });

    viewer.addHandler("resize", function () {
        resizeOverlayCanvas();
        redrawOverlays();
    });

    viewer.addHandler("animation-finish", function () {
        redrawOverlays();
        emitViewportChanged();
    });

    // Emit ImageLoaded when the first image opens and auto-populate intrinsic metadata.
    viewer.addHandler("open", function () {
        var tiledImage = viewer.world.getItemAt(0);
        if (tiledImage) {
            var size = tiledImage.getContentSize();
            sendEvent({
                type: "ImageLoaded",
                width: size.x,
                height: size.y
            });
            var statusEl = document.getElementById("status");
            if (statusEl) {
                statusEl.textContent = size.x + " \u00d7 " + size.y + " px";
            }
            populateImageIntrinsicMetadata(size.x, size.y);
            testCoordinateRoundTrip();
        }
    });
}

// ---------------------------------------------------------------------------
// Overlay drawing
// ---------------------------------------------------------------------------

/**
 * Clear and redraw all overlays and active highlights on the canvas.
 */
function redrawOverlays() {
    var ctx = window._overlayCtx;
    var canvas = window._overlayCanvas;
    if (!ctx || !canvas) return;

    var container = document.getElementById("osd-container");
    if (!container) return;

    ctx.clearRect(0, 0, container.clientWidth, container.clientHeight);

    // Draw persistent overlays.
    for (var i = 0; i < window._overlays.length; i++) {
        drawOverlay(ctx, window._overlays[i]);
    }

    // Draw selection indicators and resize handles on selected overlay.
    if (_selectedOverlayId) {
        var selectedOverlay = findOverlayById(_selectedOverlayId);
        if (selectedOverlay) {
            if (selectedOverlay.geometry && selectedOverlay.geometry.type === "Rect") {
                drawResizeHandles(ctx, selectedOverlay);
            } else {
                drawSelectionBorder(ctx, selectedOverlay);
            }
        }
    }

    // Draw active highlights.
    for (var h = 0; h < _highlights.length; h++) {
        drawHighlight(ctx, _highlights[h]);
    }

    // Draw region selection rubber band.
    if (_regionSelecting && _regionStart && _regionCurrent) {
        drawSelectionRubberBand(ctx);
    }

    // Draw persistent crop selection (visible until confirm/cancel).
    if (_cropSelection) {
        var csTopLeft = normalizedToCanvasPixel(
            _cropSelection.startNorm.x, _cropSelection.startNorm.y
        );
        var csBottomRight = normalizedToCanvasPixel(
            _cropSelection.endNorm.x, _cropSelection.endNorm.y
        );
        ctx.save();
        ctx.strokeStyle = "#ff8800";
        ctx.lineWidth = 2;
        ctx.setLineDash([6, 3]);
        ctx.fillStyle = "rgba(255, 136, 0, 0.15)";
        var csW = csBottomRight.x - csTopLeft.x;
        var csH = csBottomRight.y - csTopLeft.y;
        ctx.fillRect(csTopLeft.x, csTopLeft.y, csW, csH);
        ctx.strokeRect(csTopLeft.x, csTopLeft.y, csW, csH);
        ctx.restore();
    }

    // Draw in-progress drawing preview.
    if (_isDrawing && _drawStart && _drawCurrent) {
        drawDrawingPreview(ctx);
    }
}

/**
 * Draw a single overlay on the canvas.
 * @param {CanvasRenderingContext2D} ctx
 * @param {Object} overlay
 */
function drawOverlay(ctx, overlay) {
    var geom = overlay.geometry;
    var style = overlay.style;
    if (!geom || !style) return;

    ctx.save();
    ctx.strokeStyle = style.stroke_color || "#ff0000";
    ctx.lineWidth = style.stroke_width || 2;
    if (style.fill_color) {
        ctx.fillStyle = style.fill_color;
    }

    switch (geom.type) {
        case "Rect":
            drawRect(ctx, geom.region, style);
            break;
        case "Circle":
            drawCircle(ctx, geom, style);
            break;
        case "Polygon":
            drawPolygon(ctx, geom.points, style);
            break;
    }

    ctx.restore();
}

/**
 * Draw a rectangle overlay.
 * @param {CanvasRenderingContext2D} ctx
 * @param {Object} region - {x, y, w, h} in normalized coordinates
 * @param {Object} style
 */
function drawRect(ctx, region, style) {
    var topLeft = normalizedToCanvasPixel(region.x, region.y);
    var bottomRight = normalizedToCanvasPixel(region.x + region.w, region.y + region.h);
    var w = bottomRight.x - topLeft.x;
    var h = bottomRight.y - topLeft.y;

    if (style.fill_color) {
        ctx.fillRect(topLeft.x, topLeft.y, w, h);
    }
    ctx.strokeRect(topLeft.x, topLeft.y, w, h);
}

/**
 * Draw a circle overlay.
 * @param {CanvasRenderingContext2D} ctx
 * @param {Object} geom - {cx, cy, r} in normalized coordinates
 * @param {Object} style
 */
function drawCircle(ctx, geom, style) {
    var center = normalizedToCanvasPixel(geom.cx, geom.cy);
    // Convert radius: use horizontal extent to get pixel radius.
    var edgePoint = normalizedToCanvasPixel(geom.cx + geom.r, geom.cy);
    var radiusPx = Math.abs(edgePoint.x - center.x);

    ctx.beginPath();
    ctx.arc(center.x, center.y, radiusPx, 0, Math.PI * 2);
    if (style.fill_color) {
        ctx.fill();
    }
    ctx.stroke();
}

/**
 * Draw a polygon overlay.
 * @param {CanvasRenderingContext2D} ctx
 * @param {Array<Array<number>>} points - [[x,y], ...] in normalized coordinates
 * @param {Object} style
 */
function drawPolygon(ctx, points, style) {
    if (!points || points.length < 2) return;

    ctx.beginPath();
    for (var i = 0; i < points.length; i++) {
        var pt = normalizedToCanvasPixel(points[i][0], points[i][1]);
        if (i === 0) {
            ctx.moveTo(pt.x, pt.y);
        } else {
            ctx.lineTo(pt.x, pt.y);
        }
    }
    ctx.closePath();
    if (style.fill_color) {
        ctx.fill();
    }
    ctx.stroke();
}

/**
 * Draw a temporary highlight rectangle.
 * @param {CanvasRenderingContext2D} ctx
 * @param {Object} hl - {region, color, opacity}
 */
function drawHighlight(ctx, hl) {
    var topLeft = normalizedToCanvasPixel(hl.region.x, hl.region.y);
    var bottomRight = normalizedToCanvasPixel(
        hl.region.x + hl.region.w,
        hl.region.y + hl.region.h
    );
    var w = bottomRight.x - topLeft.x;
    var h = bottomRight.y - topLeft.y;

    ctx.save();
    ctx.globalAlpha = hl.opacity;
    ctx.fillStyle = hl.color;
    ctx.fillRect(topLeft.x, topLeft.y, w, h);
    ctx.strokeStyle = hl.color;
    ctx.lineWidth = 2;
    ctx.strokeRect(topLeft.x, topLeft.y, w, h);
    ctx.restore();
}

/**
 * Draw the rubber-band selection rectangle during region selection.
 * @param {CanvasRenderingContext2D} ctx
 */
function drawSelectionRubberBand(ctx) {
    var sx = Math.min(_regionStart.x, _regionCurrent.x);
    var sy = Math.min(_regionStart.y, _regionCurrent.y);
    var sw = Math.abs(_regionCurrent.x - _regionStart.x);
    var sh = Math.abs(_regionCurrent.y - _regionStart.y);

    ctx.save();
    ctx.strokeStyle = "rgba(0, 120, 255, 0.8)";
    ctx.lineWidth = 1;
    ctx.setLineDash([4, 4]);
    ctx.fillStyle = "rgba(0, 120, 255, 0.15)";
    ctx.fillRect(sx, sy, sw, sh);
    ctx.strokeRect(sx, sy, sw, sh);
    ctx.restore();
}

// ---------------------------------------------------------------------------
// Resize handle drawing
// ---------------------------------------------------------------------------

/** @type {number} Size of resize handles in CSS pixels. */
var HANDLE_SIZE = 8;

/**
 * Return the 8 resize handle rectangles for a Rect overlay, in canvas pixels.
 * Each entry has {x, y, w, h, cursor} where x,y is the top-left of the handle square.
 * @param {Object} region - {x, y, w, h} in normalized coordinates
 * @returns {Array<{x: number, y: number, w: number, h: number, cursor: string, name: string}>}
 */
function getResizeHandles(region) {
    var topLeft = normalizedToCanvasPixel(region.x, region.y);
    var bottomRight = normalizedToCanvasPixel(region.x + region.w, region.y + region.h);
    var midX = (topLeft.x + bottomRight.x) / 2;
    var midY = (topLeft.y + bottomRight.y) / 2;
    var half = HANDLE_SIZE / 2;

    return [
        { x: topLeft.x - half, y: topLeft.y - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "nw-resize", name: "nw" },
        { x: midX - half, y: topLeft.y - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "n-resize", name: "n" },
        { x: bottomRight.x - half, y: topLeft.y - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "ne-resize", name: "ne" },
        { x: bottomRight.x - half, y: midY - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "e-resize", name: "e" },
        { x: bottomRight.x - half, y: bottomRight.y - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "se-resize", name: "se" },
        { x: midX - half, y: bottomRight.y - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "s-resize", name: "s" },
        { x: topLeft.x - half, y: bottomRight.y - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "sw-resize", name: "sw" },
        { x: topLeft.x - half, y: midY - half, w: HANDLE_SIZE, h: HANDLE_SIZE, cursor: "w-resize", name: "w" }
    ];
}

/**
 * Draw 8 resize handles around the selected Rect overlay.
 * @param {CanvasRenderingContext2D} ctx
 * @param {Object} overlay - The selected overlay object
 */
function drawResizeHandles(ctx, overlay) {
    if (!overlay || !overlay.geometry || overlay.geometry.type !== "Rect") return;

    var handles = getResizeHandles(overlay.geometry.region);
    ctx.save();
    ctx.fillStyle = "#ffffff";
    ctx.strokeStyle = "#333333";
    ctx.lineWidth = 1;
    for (var i = 0; i < handles.length; i++) {
        var h = handles[i];
        ctx.fillRect(h.x, h.y, h.w, h.h);
        ctx.strokeRect(h.x, h.y, h.w, h.h);
    }
    ctx.restore();
}

/**
 * Draw a dashed selection border around a non-Rect overlay (Circle/Polygon).
 * @param {CanvasRenderingContext2D} ctx
 * @param {Object} overlay - The selected overlay object
 */
function drawSelectionBorder(ctx, overlay) {
    if (!overlay || !overlay.geometry) return;
    var geom = overlay.geometry;

    ctx.save();
    ctx.strokeStyle = "rgba(0, 120, 255, 0.8)";
    ctx.lineWidth = 1;
    ctx.setLineDash([4, 4]);

    if (geom.type === "Circle") {
        var center = normalizedToCanvasPixel(geom.cx, geom.cy);
        var edgePoint = normalizedToCanvasPixel(geom.cx + geom.r, geom.cy);
        var radiusPx = Math.abs(edgePoint.x - center.x);
        ctx.beginPath();
        ctx.arc(center.x, center.y, radiusPx + 4, 0, Math.PI * 2);
        ctx.stroke();
    } else if (geom.type === "Polygon") {
        var pts = geom.points;
        if (pts && pts.length >= 3) {
            ctx.beginPath();
            for (var i = 0; i < pts.length; i++) {
                var pt = normalizedToCanvasPixel(pts[i][0], pts[i][1]);
                if (i === 0) ctx.moveTo(pt.x, pt.y);
                else ctx.lineTo(pt.x, pt.y);
            }
            ctx.closePath();
            ctx.stroke();
        }
    }
    ctx.restore();
}

/**
 * Hit-test canvas pixel coordinates against the 8 resize handles of the selected overlay.
 * @param {number} cx - Canvas pixel x
 * @param {number} cy - Canvas pixel y
 * @returns {{name: string, cursor: string}|null} The hit handle, or null.
 */
function hitTestResizeHandles(cx, cy) {
    if (!_selectedOverlayId) return null;

    var overlay = findOverlayById(_selectedOverlayId);
    if (!overlay || !overlay.geometry || overlay.geometry.type !== "Rect") return null;

    var handles = getResizeHandles(overlay.geometry.region);
    // Use a slightly larger hit area for easier grabbing.
    var padding = 3;
    for (var i = 0; i < handles.length; i++) {
        var h = handles[i];
        if (cx >= h.x - padding && cx <= h.x + h.w + padding &&
            cy >= h.y - padding && cy <= h.y + h.h + padding) {
            return { name: h.name, cursor: h.cursor };
        }
    }
    return null;
}

/**
 * Find an overlay by id.
 * @param {string} id
 * @returns {Object|null}
 */
function findOverlayById(id) {
    for (var i = 0; i < window._overlays.length; i++) {
        if (window._overlays[i].id === id) return window._overlays[i];
    }
    return null;
}

// ---------------------------------------------------------------------------
// Hit testing
// ---------------------------------------------------------------------------

/**
 * Hit-test a canvas pixel point against overlays.
 * Returns the first matching overlay that contains the point, or null.
 * @param {number} cx - Canvas pixel x
 * @param {number} cy - Canvas pixel y
 * @param {boolean} interactiveOnly - If true, skip non-interactive overlays.
 * @returns {Object|null}
 */
function hitTestOverlays(cx, cy, interactiveOnly) {
    var norm = canvasPixelToNormalized(cx, cy);
    var hitTolerance = 5; // pixels of tolerance for thin strokes

    // Iterate in reverse so topmost (last-drawn) overlays are tested first.
    for (var i = window._overlays.length - 1; i >= 0; i--) {
        var overlay = window._overlays[i];
        if (interactiveOnly && !overlay.interactive) continue;

        if (hitTestGeometry(overlay.geometry, norm, cx, cy, hitTolerance)) {
            return overlay;
        }
    }
    return null;
}

/**
 * Test whether a normalized point falls within an overlay geometry.
 * @param {Object} geom - OverlayGeometry
 * @param {{x: number, y: number}} norm - Normalized coordinates of the click
 * @param {number} cx - Canvas pixel x (for tolerance calculation)
 * @param {number} cy - Canvas pixel y (for tolerance calculation)
 * @param {number} tolerancePx - Hit tolerance in pixels
 * @returns {boolean}
 */
function hitTestGeometry(geom, norm, cx, cy, tolerancePx) {
    switch (geom.type) {
        case "Rect": {
            var r = geom.region;
            // Convert tolerance to normalized coords for the rect test.
            var tolNorm = pixelToNormalizedTolerance(tolerancePx);
            return (
                norm.x >= r.x - tolNorm.x &&
                norm.x <= r.x + r.w + tolNorm.x &&
                norm.y >= r.y - tolNorm.y &&
                norm.y <= r.y + r.h + tolNorm.y
            );
        }
        case "Circle": {
            var dx = norm.x - geom.cx;
            var dy = norm.y - geom.cy;
            var dist = Math.sqrt(dx * dx + dy * dy);
            var toleranceNorm = pixelToNormalizedTolerance(tolerancePx);
            return dist <= geom.r + toleranceNorm.x;
        }
        case "Polygon": {
            var pts = geom.points;
            if (!pts || pts.length < 3) return false;
            return pointInPolygon(norm.x, norm.y, pts);
        }
        default:
            return false;
    }
}

/**
 * Convert a pixel tolerance to normalized coordinate tolerance.
 * @param {number} px - Pixels
 * @returns {{x: number, y: number}} Tolerance in normalized coordinates
 */
function pixelToNormalizedTolerance(px) {
    var a = canvasPixelToNormalized(0, 0);
    var b = canvasPixelToNormalized(px, px);
    return { x: Math.abs(b.x - a.x), y: Math.abs(b.y - a.y) };
}

/**
 * Ray-casting point-in-polygon test.
 * @param {number} px - Point x
 * @param {number} py - Point y
 * @param {Array<Array<number>>} polygon - [[x,y], ...]
 * @returns {boolean}
 */
function pointInPolygon(px, py, polygon) {
    var inside = false;
    for (var i = 0, j = polygon.length - 1; i < polygon.length; j = i++) {
        var xi = polygon[i][0], yi = polygon[i][1];
        var xj = polygon[j][0], yj = polygon[j][1];
        if (
            ((yi > py) !== (yj > py)) &&
            (px < (xj - xi) * (py - yi) / (yj - yi) + xi)
        ) {
            inside = !inside;
        }
    }
    return inside;
}

// ---------------------------------------------------------------------------
// Interaction handlers (click, resize, move, region selection, drawing)
// ---------------------------------------------------------------------------

/**
 * Enforce a minimum overlay size of 10x10 canvas pixels.
 * Converts 10 pixels to normalized coordinates at the current zoom.
 * @returns {{w: number, h: number}} Minimum dimensions in normalized coordinates.
 */
function minimumOverlaySize() {
    var a = canvasPixelToNormalized(0, 0);
    var b = canvasPixelToNormalized(10, 10);
    return { w: Math.abs(b.x - a.x), h: Math.abs(b.y - a.y) };
}

/**
 * Clamp a region to stay within 0.0–1.0 image bounds.
 * @param {Object} region - {x, y, w, h}
 * @returns {Object} Clamped region.
 */
function clampRegionToBounds(region) {
    var x = region.x;
    var y = region.y;
    var w = region.w;
    var h = region.h;

    if (x < 0) { x = 0; }
    if (y < 0) { y = 0; }
    if (x + w > 1.0) { x = 1.0 - w; }
    if (y + h > 1.0) { y = 1.0 - h; }
    // If the overlay is larger than the image, pin to origin.
    if (x < 0) { x = 0; }
    if (y < 0) { y = 0; }

    return { x: x, y: y, w: w, h: h };
}

/**
 * Apply a resize delta to a region based on which handle is being dragged.
 * The opposite corner/edge stays fixed. Enforces minimum size.
 * @param {Object} original - {x, y, w, h} original region before drag.
 * @param {string} handle - "nw","n","ne","e","se","s","sw","w"
 * @param {number} normX - Current mouse position in normalized x.
 * @param {number} normY - Current mouse position in normalized y.
 * @returns {Object} New {x, y, w, h}.
 */
function applyResize(original, handle, normX, normY) {
    var minSize = minimumOverlaySize();
    // Fixed edges from the original region.
    var left = original.x;
    var top = original.y;
    var right = original.x + original.w;
    var bottom = original.y + original.h;

    switch (handle) {
        case "nw":
            left = Math.min(normX, right - minSize.w);
            top = Math.min(normY, bottom - minSize.h);
            break;
        case "n":
            top = Math.min(normY, bottom - minSize.h);
            break;
        case "ne":
            right = Math.max(normX, left + minSize.w);
            top = Math.min(normY, bottom - minSize.h);
            break;
        case "e":
            right = Math.max(normX, left + minSize.w);
            break;
        case "se":
            right = Math.max(normX, left + minSize.w);
            bottom = Math.max(normY, top + minSize.h);
            break;
        case "s":
            bottom = Math.max(normY, top + minSize.h);
            break;
        case "sw":
            left = Math.min(normX, right - minSize.w);
            bottom = Math.max(normY, top + minSize.h);
            break;
        case "w":
            left = Math.min(normX, right - minSize.w);
            break;
    }

    return { x: left, y: top, w: right - left, h: bottom - top };
}

/**
 * Send an OverlayResized event to the host app.
 * @param {string} id - Overlay id.
 * @param {Object} region - {x, y, w, h} in normalized coordinates.
 */
function sendOverlayResizedEvent(id, region) {
    sendEvent({
        type: "OverlayResized",
        id: id,
        geometry: {
            type: "Rect",
            region: region
        }
    });
}

/**
 * Update the cursor style on the OSD container.
 * @param {string} cursor - CSS cursor value.
 */
function setViewerCursor(cursor) {
    var container = document.getElementById("osd-container");
    if (container) {
        container.style.cursor = cursor;
    }
}

/**
 * Determine the appropriate cursor for the current mouse position.
 * @param {number} cx - Canvas pixel x.
 * @param {number} cy - Canvas pixel y.
 * @returns {string} CSS cursor value.
 */
function cursorForPosition(cx, cy) {
    // During active resize/move, the cursor is set by those handlers.
    if (_isResizing || _isMoving) return null;

    // Check resize handles first.
    var handle = hitTestResizeHandles(cx, cy);
    if (handle) return handle.cursor;

    // Check if inside the selected overlay body.
    if (_selectedOverlayId) {
        var selected = findOverlayById(_selectedOverlayId);
        if (selected && selected.geometry && selected.geometry.type === "Rect") {
            var norm = canvasPixelToNormalized(cx, cy);
            var r = selected.geometry.region;
            if (norm.x >= r.x && norm.x <= r.x + r.w &&
                norm.y >= r.y && norm.y <= r.y + r.h) {
                return "move";
            }
        }
    }

    if (_drawingMode || _cropMode) return "crosshair";
    return "default";
}

/**
 * Set up OSD MouseTracker for overlay interactions.
 *
 * Priority on mousedown:
 * 1. Handle hit on selected overlay → start resize
 * 2. Inside selected overlay body → start move
 * 3. Shift pressed or crop mode → region selection
 * 4. Drawing mode active → start drawing
 * 5. Click on any overlay → select it
 * 6. Click on empty space → deselect
 */
function setupInteractionHandlers() {
    var viewer = window.vitrineViewer;
    if (!viewer) return;

    new OpenSeadragon.MouseTracker({
        element: viewer.canvas,
        clickHandler: function (event) {
            // Skip click handling if we just finished a resize or move,
            // because OSD fires click after release.
            if (_isResizing || _isMoving) return;

            var pos = event.position;

            // If a resize handle was under the click, ignore (handled by press).
            var handle = hitTestResizeHandles(pos.x, pos.y);
            if (handle) return;

            // If inside the selected overlay, ignore (handled by press for move).
            if (_selectedOverlayId) {
                var selected = findOverlayById(_selectedOverlayId);
                if (selected && selected.geometry && selected.geometry.type === "Rect") {
                    var norm = canvasPixelToNormalized(pos.x, pos.y);
                    var r = selected.geometry.region;
                    if (norm.x >= r.x && norm.x <= r.x + r.w &&
                        norm.y >= r.y && norm.y <= r.y + r.h) {
                        return;
                    }
                }
            }

            // Priority 5: click on any overlay → select it.
            var hit = hitTestOverlays(pos.x, pos.y, true);
            if (hit) {
                _selectedOverlayId = hit.id;
                redrawOverlays();
                rebuildRegionList();
                sendEvent({
                    type: "OverlayClicked",
                    id: hit.id,
                    data: hit.data || null
                });
                return;
            }

            // Priority 6: click on empty space → deselect.
            if (_selectedOverlayId) {
                _selectedOverlayId = null;
                redrawOverlays();
                rebuildRegionList();
            }
        },
        pressHandler: function (event) {
            var pos = event.position;

            // Priority 1: handle hit on selected overlay → start resize.
            var handle = hitTestResizeHandles(pos.x, pos.y);
            if (handle) {
                var overlay = findOverlayById(_selectedOverlayId);
                if (overlay && overlay.geometry && overlay.geometry.type === "Rect") {
                    var region = overlay.geometry.region;
                    _isResizing = true;
                    _resizeHandle = handle.name;
                    _resizeOriginalRegion = { x: region.x, y: region.y, w: region.w, h: region.h };
                    setViewerCursor(handle.cursor);
                    if (window._overlayCanvas) {
                        window._overlayCanvas.style.pointerEvents = "auto";
                    }
                    event.preventDefaultAction = true;
                    return;
                }
            }

            // Priority 2: inside selected overlay body → start move.
            if (_selectedOverlayId) {
                var moveOverlay = findOverlayById(_selectedOverlayId);
                if (moveOverlay && moveOverlay.geometry && moveOverlay.geometry.type === "Rect") {
                    var normPos = canvasPixelToNormalized(pos.x, pos.y);
                    var mr = moveOverlay.geometry.region;
                    if (normPos.x >= mr.x && normPos.x <= mr.x + mr.w &&
                        normPos.y >= mr.y && normPos.y <= mr.y + mr.h) {
                        _isMoving = true;
                        _moveStartNorm = { x: normPos.x, y: normPos.y };
                        _moveOriginalRegion = { x: mr.x, y: mr.y, w: mr.w, h: mr.h };
                        setViewerCursor("move");
                        if (window._overlayCanvas) {
                            window._overlayCanvas.style.pointerEvents = "auto";
                        }
                        event.preventDefaultAction = true;
                        return;
                    }
                }
            }

            // Priority 3: Shift+drag or crop mode → region selection.
            // Crop mode bypasses the Shift requirement: the crosshair
            // cursor already signals "drag to select", so requiring
            // Shift on top of that is confusing.
            var isShift = event.originalEvent && event.originalEvent.shiftKey;
            if (isShift || _cropMode) {
                _regionSelecting = true;
                _regionStart = { x: pos.x, y: pos.y };
                _regionCurrent = { x: pos.x, y: pos.y };
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "auto";
                }
                event.preventDefaultAction = true;
                return;
            }

            // Priority 4: drawing mode → start drawing.
            if (_drawingMode) {
                _isDrawing = true;
                _drawStart = { x: pos.x, y: pos.y };
                _drawCurrent = { x: pos.x, y: pos.y };
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "auto";
                }
                event.preventDefaultAction = true;
            }
        },
        moveHandler: function (event) {
            var pos = event.position;

            // Active resize drag.
            if (_isResizing && _resizeOriginalRegion) {
                var normPos = canvasPixelToNormalized(pos.x, pos.y);
                var overlay = findOverlayById(_selectedOverlayId);
                if (overlay && overlay.geometry && overlay.geometry.type === "Rect") {
                    var newRegion = applyResize(_resizeOriginalRegion, _resizeHandle, normPos.x, normPos.y);
                    overlay.geometry.region = newRegion;
                    redrawOverlays();
                }
                return;
            }

            // Active move drag.
            if (_isMoving && _moveStartNorm && _moveOriginalRegion) {
                var moveNorm = canvasPixelToNormalized(pos.x, pos.y);
                var dx = moveNorm.x - _moveStartNorm.x;
                var dy = moveNorm.y - _moveStartNorm.y;
                var moveOverlay = findOverlayById(_selectedOverlayId);
                if (moveOverlay && moveOverlay.geometry && moveOverlay.geometry.type === "Rect") {
                    var moved = {
                        x: _moveOriginalRegion.x + dx,
                        y: _moveOriginalRegion.y + dy,
                        w: _moveOriginalRegion.w,
                        h: _moveOriginalRegion.h
                    };
                    moveOverlay.geometry.region = clampRegionToBounds(moved);
                    redrawOverlays();
                }
                return;
            }

            // Active region selection.
            if (_regionSelecting && _regionStart) {
                _regionCurrent = { x: pos.x, y: pos.y };
                redrawOverlays();
                return;
            }

            // Active drawing.
            if (_isDrawing && _drawStart) {
                _drawCurrent = { x: pos.x, y: pos.y };
                redrawOverlays();
                return;
            }

            // No active drag — update cursor based on position.
            var cursor = cursorForPosition(pos.x, pos.y);
            if (cursor) {
                setViewerCursor(cursor);
            }
        },
        releaseHandler: function (event) {
            var pos = event.position;

            // Finish resize.
            if (_isResizing && _resizeOriginalRegion) {
                var overlay = findOverlayById(_selectedOverlayId);
                if (overlay && overlay.geometry && overlay.geometry.type === "Rect") {
                    sendOverlayResizedEvent(overlay.id, overlay.geometry.region);
                }
                _isResizing = false;
                _resizeHandle = null;
                _resizeOriginalRegion = null;
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "none";
                }
                setViewerCursor(cursorForPosition(pos.x, pos.y) || "default");
                redrawOverlays();
                rebuildRegionList();
                return;
            }

            // Finish move.
            if (_isMoving && _moveStartNorm) {
                var moveOverlay = findOverlayById(_selectedOverlayId);
                if (moveOverlay && moveOverlay.geometry && moveOverlay.geometry.type === "Rect") {
                    sendOverlayResizedEvent(moveOverlay.id, moveOverlay.geometry.region);
                }
                _isMoving = false;
                _moveStartNorm = null;
                _moveOriginalRegion = null;
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "none";
                }
                setViewerCursor(cursorForPosition(pos.x, pos.y) || "default");
                redrawOverlays();
                rebuildRegionList();
                return;
            }

            // Region selection release.
            if (_regionSelecting && _regionStart) {
                var startNorm = canvasPixelToNormalized(_regionStart.x, _regionStart.y);
                var endNorm = canvasPixelToNormalized(pos.x, pos.y);

                var minX = Math.min(startNorm.x, endNorm.x);
                var minY = Math.min(startNorm.y, endNorm.y);
                var maxX = Math.max(startNorm.x, endNorm.x);
                var maxY = Math.max(startNorm.y, endNorm.y);

                var selW = maxX - minX;
                var selH = maxY - minY;

                if (selW > 0.001 && selH > 0.001) {
                    var selectedRegion = {
                        x: minX,
                        y: minY,
                        w: selW,
                        h: selH
                    };
                    sendEvent({
                        type: "RegionSelected",
                        region: selectedRegion
                    });
                    // Feed the selection into crop mode if active.
                    if (_cropMode) {
                        _cropSelection = {
                            startNorm: { x: minX, y: minY },
                            endNorm: { x: maxX, y: maxY }
                        };
                        onCropRegionSelected(selectedRegion);
                    }
                }

                _regionSelecting = false;
                _regionStart = null;
                _regionCurrent = null;
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "none";
                }
                redrawOverlays();
                return;
            }

            // Drawing mode release.
            if (_isDrawing && _drawStart) {
                finishDrawing({ x: pos.x, y: pos.y });
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "none";
                }
            }
        }
    });

    // Keyboard handler for Delete/Backspace to remove selected overlay.
    document.addEventListener("keydown", function (event) {
        if ((event.key === "Delete" || event.key === "Backspace") && _selectedOverlayId) {
            event.preventDefault();
            var idToDelete = _selectedOverlayId;
            _selectedOverlayId = null;
            deleteOverlayById(idToDelete);
        }
    });

    // Right-click handler for overlay deletion.
    var container = document.getElementById("osd-container");
    if (container) {
        container.addEventListener("contextmenu", function (event) {
            var rect = container.getBoundingClientRect();
            var cx = event.clientX - rect.left;
            var cy = event.clientY - rect.top;

            var hitOverlay = hitTestOverlays(cx, cy, false);
            if (hitOverlay) {
                event.preventDefault();
                deleteOverlayById(hitOverlay.id);
            }
            // If no overlay hit, allow the normal browser context menu.
        });
    }
}

// ---------------------------------------------------------------------------
// Viewport change events
// ---------------------------------------------------------------------------

/**
 * Emit a ViewportChanged event with debouncing (300ms).
 */
function emitViewportChanged() {
    if (_viewportChangeTimer) {
        clearTimeout(_viewportChangeTimer);
    }
    _viewportChangeTimer = setTimeout(function () {
        var viewer = window.vitrineViewer;
        if (!viewer || !viewer.viewport) return;

        var bounds = viewer.viewport.getBounds();
        var normTopLeft = viewportToNormalized(bounds.x, bounds.y);
        var normBottomRight = viewportToNormalized(
            bounds.x + bounds.width,
            bounds.y + bounds.height
        );

        var zoom = viewer.viewport.getZoom();

        sendEvent({
            type: "ViewportChanged",
            bounds: {
                x: normTopLeft.x,
                y: normTopLeft.y,
                w: normBottomRight.x - normTopLeft.x,
                h: normBottomRight.y - normTopLeft.y
            },
            zoom: zoom
        });
    }, 300);
}

// ---------------------------------------------------------------------------
// Command handlers
// ---------------------------------------------------------------------------

/**
 * Handle a command received from the Rust IPC host.
 * Called by wry's evaluate_script with a parsed JSON object.
 * Dispatches based on the "type" field.
 *
 * @param {Object} commandJson - Parsed ViewerCommand object with a "type" field.
 */
function handleCommand(commandJson) {
    try {
        var type = commandJson.type;

        switch (type) {
            case "LoadImage":
                // Direct LoadImage clears any active image set.
                _imageSet = null;
                _imageSetActiveIndex = -1;
                loadImage(commandJson);
                break;

            case "LoadPdf":
                console.log("LoadPdf command:", JSON.stringify(commandJson));
                loadPdf(commandJson);
                break;

            case "PdfGotoPage":
                pdfGotoPage(commandJson.page);
                break;

            case "PdfSearch":
                pdfSearch(commandJson.query, commandJson.highlight_all);
                break;

            case "AddOverlay":
                if (_currentMode === "pdf-interactive") {
                    console.warn("Overlays not supported in PDF interactive mode. Use rasterized mode.");
                    break;
                }
                addOverlay(commandJson);
                break;

            case "AddOverlays":
                if (_currentMode === "pdf-interactive") {
                    console.warn("Overlays not supported in PDF interactive mode. Use rasterized mode.");
                    break;
                }
                addOverlays(commandJson);
                break;

            case "RemoveOverlay":
                removeOverlay(commandJson.id);
                break;

            case "ClearOverlays":
                clearOverlays(commandJson.group || null);
                break;

            case "NavigateTo":
                navigateTo(commandJson);
                break;

            case "HighlightRegion":
                highlightRegion(commandJson);
                break;

            case "LoadIiifManifest":
                loadIiifManifest(commandJson);
                break;

            case "LoadImageSet":
                loadImageSet(commandJson);
                break;

            case "SelectImage":
                selectImageById(commandJson.id);
                break;

            case "SetDrawingMode":
                setDrawingMode(commandJson);
                break;

            case "SetMetadata":
                setMetadata(commandJson);
                break;

            case "SetMetadataVisible":
                setMetadataVisible(commandJson.visible);
                break;

            case "SetControlsVisible":
                setControlsVisible(commandJson.visible);
                break;

            case "SetPreprocessingValues":
                setPreprocessingValues(
                    commandJson.contrast,
                    commandJson.brightness,
                    commandJson.rotation
                );
                break;

            case "ExtractionComplete":
                handleExtractionComplete(commandJson.success, commandJson.message || "");
                break;

            case "LoadTable":
                handleLoadTable(commandJson);
                break;

            case "UpdateTableData":
                handleUpdateTableData(commandJson);
                break;

            case "SetTableSelection":
                handleSetTableSelection(commandJson);
                break;

            case "SetTheme":
                handleSetTheme(commandJson);
                break;

            case "SetColumnVisibility":
                if (_gridApi) {
                    _gridApi.setColumnsVisible([commandJson.column_id], commandJson.visible);
                }
                break;

            case "SetQuickFilter":
                if (_gridApi) {
                    _gridApi.setGridOption("quickFilterText", commandJson.text || "");
                    var input = document.getElementById("table-quick-filter");
                    if (input) input.value = commandJson.text || "";
                }
                break;

            default: {
                console.log("Unhandled command:", type);
                var statusEl = document.getElementById("status");
                if (statusEl) {
                    statusEl.textContent = "Command: " + type;
                }
                break;
          }
        }
    } catch (e) {
        console.error("handleCommand error:", e);
        sendEvent({ type: "Error", message: "handleCommand failed: " + e.message });
    }
}

/**
 * Load an image into the viewer. Creates the OSD viewer on first call.
 * @param {Object} command - The full LoadImage command object.
 */
function loadImage(command) {
    var source = command.source;
    if (!source) {
        sendEvent({ type: "Error", message: "LoadImage command missing source" });
        return;
    }

    // Switch from PDF mode to image mode if needed.
    switchToImageMode();

    // If an Apply operation was pending, the host has responded with the
    // processed image. Reset the button and remove CSS filters since the
    // image itself now reflects the adjustments.
    if (_applyPending) {
        resetApplyButton();
        removeCssFilters();
    }

    // If binarized mode is active, the incoming image is already binarized —
    // do not apply CSS filters.
    if (_binarizedActive) {
        removeCssFilters();
    }

    // When a direct LoadImage is used (not from an image set), clear set state
    // and hide the thumbnail sidebar.
    if (_imageSet === null) {
        var sidebar = document.getElementById("thumb-sidebar");
        if (sidebar) sidebar.style.display = "none";
    }

    var statusEl = document.getElementById("status");

    // Create the OSD viewer if it does not exist (deferred creation).
    if (!window.vitrineViewer) {
        window.vitrineViewer = OpenSeadragon({
            id: "osd-container",
            prefixUrl: "/assets/openseadragon/images/",
            showNavigationControl: true,
            crossOriginPolicy: "Anonymous"
        });
        setupOverlayCanvas();
        attachViewerEventListeners();
    }

    _currentMode = "image";
    var viewer = window.vitrineViewer;

    switch (source.type) {
        case "Iiif":
            viewer.open(source.info_json_url);
            if (statusEl) statusEl.textContent = "IIIF: loading...";
            break;

        case "LocalDirect":
            if (isAbsolutePath(source.file_path)) {
                if (statusEl) statusEl.textContent = "Image: registering...";
                registerFileForServing(source.file_path)
                    .then(function (token) {
                        viewer.open({
                            type: "image",
                            url: "/file/" + token
                        });
                        if (statusEl) statusEl.textContent = "Image: loading...";
                    })
                    .catch(function (err) {
                        sendEvent({
                            type: "Error",
                            message: "Failed to register file: " + err.message
                        });
                    });
            } else {
                viewer.open({
                    type: "image",
                    url: "/raw/" + encodeURIComponent(
                        source.file_path.split("/").pop().split("\\").pop()
                    )
                });
                if (statusEl) statusEl.textContent = "Image: loading...";
            }
            break;

        case "LocalTiled":
            if (statusEl) statusEl.textContent = "Tiled: registering...";
            registerTileSource({ source_type: "image", path: source.file_path })
                .then(function (identifier) {
                    viewer.open(
                        "http://127.0.0.1:" + _serverPort + "/iiif/" + identifier + "/info.json"
                    );
                    if (statusEl) statusEl.textContent = "Tiled: loading...";
                })
                .catch(function (err) {
                    sendEvent({ type: "Error", message: "Failed to register tiled source: " + err.message });
                });
            break;

        default:
            sendEvent({
                type: "Error",
                message: "Unknown image source type: " + source.type
            });
            break;
    }
}

/**
 * Add a single overlay.
 * @param {Object} overlay - Overlay object from the Rust AddOverlay command.
 */
function addOverlay(overlay) {
    window._overlays.push(overlay);
    redrawOverlays();
    rebuildRegionList();
}

/**
 * Add multiple overlays in one batch.
 * @param {Object} command - {overlays: [...]} from the Rust AddOverlays command.
 */
function addOverlays(command) {
    var overlays = command.overlays;
    if (!overlays) return;
    var hasAutoSegment = false;
    for (var i = 0; i < overlays.length; i++) {
        window._overlays.push(overlays[i]);
        if (overlays[i].group === "auto-segment") {
            hasAutoSegment = true;
        }
    }
    redrawOverlays();
    rebuildRegionList();
    // Reset loading state when auto-segment results arrive.
    if (hasAutoSegment) {
        resetAutoSegmentButton();
    }
}

/**
 * Remove an overlay by id.
 * @param {string} id
 */
function removeOverlay(id) {
    window._overlays = window._overlays.filter(function (o) {
        return o.id !== id;
    });
    redrawOverlays();
    rebuildRegionList();
}

/**
 * Clear overlays, optionally filtered by group.
 * @param {string|null} group - If non-null, only remove overlays in this group.
 */
function clearOverlays(group) {
    if (group) {
        window._overlays = window._overlays.filter(function (o) {
            return o.group !== group;
        });
    } else {
        window._overlays = [];
    }
    redrawOverlays();
    rebuildRegionList();
}

/**
 * Navigate the viewport to a specific region.
 * @param {Object} command - {region: {x, y, w, h}, zoom: number|null}
 */
function navigateTo(command) {
    var viewer = window.vitrineViewer;
    if (!viewer || !viewer.viewport) {
        sendEvent({ type: "Error", message: "NavigateTo: viewer not ready" });
        return;
    }

    var region = command.region;
    if (!region) {
        sendEvent({ type: "Error", message: "NavigateTo: missing region" });
        return;
    }

    var vpTopLeft = normalizedToViewport(region.x, region.y);
    var vpBottomRight = normalizedToViewport(region.x + region.w, region.y + region.h);
    var vpRect = new OpenSeadragon.Rect(
        vpTopLeft.x,
        vpTopLeft.y,
        vpBottomRight.x - vpTopLeft.x,
        vpBottomRight.y - vpTopLeft.y
    );

    viewer.viewport.fitBounds(vpRect);
}

/**
 * Briefly highlight a region with a colored overlay that fades out.
 * @param {Object} command - {region, color, duration_ms}
 */
function highlightRegion(command) {
    var region = command.region;
    if (!region) {
        sendEvent({ type: "Error", message: "HighlightRegion: missing region" });
        return;
    }

    var color = command.color || "rgba(255, 255, 0, 0.5)";
    var durationMs = command.duration_ms || 1000;

    var hl = {
        region: region,
        color: color,
        opacity: 1.0,
        timer: null
    };
    _highlights.push(hl);
    redrawOverlays();

    // Fade out over the duration using steps.
    var steps = 20;
    var stepMs = durationMs / steps;
    var step = 0;

    hl.timer = setInterval(function () {
        step++;
        hl.opacity = 1.0 - (step / steps);
        if (step >= steps) {
            clearInterval(hl.timer);
            var idx = _highlights.indexOf(hl);
            if (idx >= 0) {
                _highlights.splice(idx, 1);
            }
        }
        redrawOverlays();
    }, stepMs);
}

// ---------------------------------------------------------------------------
// Drawing mode
// ---------------------------------------------------------------------------

/**
 * Enable or disable drawing mode.
 * @param {Object} command - {enabled, style, group}
 */
 function setDrawingMode(command) {
     _drawingMode = command.enabled;
     _drawingStyle = command.style || { stroke_color: "#ff0000", stroke_width: 2 };
     _drawingGroup = command.group || null;
     var container = document.getElementById("osd-container");
     if (container) {
         container.style.cursor = _drawingMode ? "crosshair" : "default";
     }
     // Disable OSD pan/zoom when drawing, re-enable when not
     if (window.vitrineViewer) {
         window.vitrineViewer.setMouseNavEnabled(!_drawingMode);
     }
     // Cancel any in-progress drawing if mode is turned off.
     if (!_drawingMode) {
         _isDrawing = false;
         _drawStart = null;
         _drawCurrent = null;
         redrawOverlays();
     }
 }

/**
 * Draw the in-progress drawing preview rectangle.
 * Uses the current drawing style so the user sees what the final overlay
 * will look like.
 * @param {CanvasRenderingContext2D} ctx
 */
function drawDrawingPreview(ctx) {
    var sx = Math.min(_drawStart.x, _drawCurrent.x);
    var sy = Math.min(_drawStart.y, _drawCurrent.y);
    var sw = Math.abs(_drawCurrent.x - _drawStart.x);
    var sh = Math.abs(_drawCurrent.y - _drawStart.y);

    ctx.save();
    ctx.strokeStyle = _drawingStyle.stroke_color || "#ff0000";
    ctx.lineWidth = _drawingStyle.stroke_width || 2;
    if (_drawingStyle.fill_color) {
        ctx.fillStyle = _drawingStyle.fill_color;
        ctx.fillRect(sx, sy, sw, sh);
    }
    ctx.strokeRect(sx, sy, sw, sh);
    ctx.restore();
}

/**
 * Complete a drawing gesture: create the overlay and send the event.
 * @param {{x: number, y: number}} endPos - Canvas pixel end point.
 */
function finishDrawing(endPos) {
    var startNorm = canvasPixelToNormalized(_drawStart.x, _drawStart.y);
    var endNorm = canvasPixelToNormalized(endPos.x, endPos.y);

    var minX = Math.min(startNorm.x, endNorm.x);
    var minY = Math.min(startNorm.y, endNorm.y);
    var maxX = Math.max(startNorm.x, endNorm.x);
    var maxY = Math.max(startNorm.y, endNorm.y);

    // Discard rectangles smaller than 5px in either dimension (accidental click).
    var pixelW = Math.abs(endPos.x - _drawStart.x);
    var pixelH = Math.abs(endPos.y - _drawStart.y);
    if (pixelW < 5 || pixelH < 5) {
        _isDrawing = false;
        _drawStart = null;
        _drawCurrent = null;
        redrawOverlays();
        return;
    }

    var overlayId = "user-drawn-" + (++_drawingCounter);
    var overlay = {
        id: overlayId,
        group: _drawingGroup,
        geometry: {
            type: "Rect",
            region: {
                x: minX,
                y: minY,
                w: maxX - minX,
                h: maxY - minY
            }
        },
        style: {
            stroke_color: _drawingStyle.stroke_color || "#ff0000",
            fill_color: _drawingStyle.fill_color || null,
            stroke_width: _drawingStyle.stroke_width || 2
        },
        label: null,
        data: null,
        interactive: true
    };

    window._overlays.push(overlay);

    _isDrawing = false;
    _drawStart = null;
    _drawCurrent = null;
    redrawOverlays();
    rebuildRegionList();

    sendEvent({
        type: "OverlayCreated",
        id: overlayId,
        geometry: overlay.geometry
    });
}

// ---------------------------------------------------------------------------
// Overlay deletion
// ---------------------------------------------------------------------------

/**
 * Delete an overlay by id and send the OverlayDeleted event.
 * @param {string} id - The overlay id to delete.
 * @returns {boolean} Whether an overlay was found and deleted.
 */
function deleteOverlayById(id) {
    var index = -1;
    for (var i = 0; i < window._overlays.length; i++) {
        if (window._overlays[i].id === id) {
            index = i;
            break;
        }
    }
    if (index < 0) return false;

    window._overlays.splice(index, 1);
    redrawOverlays();
    rebuildRegionList();
    sendEvent({ type: "OverlayDeleted", id: id });
    return true;
}

// ---------------------------------------------------------------------------
// Mode switching
// ---------------------------------------------------------------------------

/**
 * Switch the viewer to image/OSD mode. Hides the PDF and table containers
 * and shows the OSD container. Cleans up PDF and table state.
 */
function switchToImageMode() {
    var osdContainer = document.getElementById("osd-container");
    var pdfContainer = document.getElementById("pdf-container");
    var tableContainer = document.getElementById("table-container");
    var tableToolbar = document.getElementById("table-toolbar");
    if (osdContainer) osdContainer.style.display = "";
    if (pdfContainer) {
        pdfContainer.style.display = "none";
        pdfContainer.innerHTML = "";
    }
    if (tableContainer) tableContainer.style.display = "none";
    if (tableToolbar) tableToolbar.style.display = "none";

    // Clean up PDF state.
    if (_pdfDoc) {
        _pdfDoc.destroy();
        _pdfDoc = null;
    }
    _pdfCurrentPage = 0;
    _pdfPageCount = 0;
    _pdfFilename = null;
    _pdfHasText = false;

    // Clean up table state.
    if (_gridApi) {
        _gridApi.destroy();
        _gridApi = null;
    }
    _tableConfig = null;
}

/**
 * Switch the viewer to PDF interactive mode. Hides the OSD and table
 * containers and shows the PDF container.
 */
function switchToPdfMode() {
    var osdContainer = document.getElementById("osd-container");
    var pdfContainer = document.getElementById("pdf-container");
    var tableContainer = document.getElementById("table-container");
    var tableToolbar = document.getElementById("table-toolbar");
    if (osdContainer) osdContainer.style.display = "none";
    if (pdfContainer) pdfContainer.style.display = "";
    if (tableContainer) tableContainer.style.display = "none";
    if (tableToolbar) tableToolbar.style.display = "none";

    // Clean up table state.
    if (_gridApi) {
        _gridApi.destroy();
        _gridApi = null;
    }
    _tableConfig = null;

    _currentMode = "pdf-interactive";
}

/**
 * Switch the viewer to table/AG Grid mode. Hides the OSD and PDF
 * containers and shows the table container. Cleans up OSD/PDF state.
 */
function switchToTableMode() {
    var osdContainer = document.getElementById("osd-container");
    var pdfContainer = document.getElementById("pdf-container");
    var tableContainer = document.getElementById("table-container");
    if (osdContainer) osdContainer.style.display = "none";
    if (pdfContainer) {
        pdfContainer.style.display = "none";
        pdfContainer.innerHTML = "";
    }
    if (tableContainer) tableContainer.style.display = "";

    // Clean up PDF state.
    if (_pdfDoc) {
        _pdfDoc.destroy();
        _pdfDoc = null;
    }
    _pdfCurrentPage = 0;
    _pdfPageCount = 0;
    _pdfFilename = null;
    _pdfHasText = false;

    _currentMode = "table";
}

// ---------------------------------------------------------------------------
// PDF.js rendering (interactive mode)
// ---------------------------------------------------------------------------

/**
 * Load a PDF document, dispatching to interactive or rasterized mode.
 *
 * TODO: Auto-detection — if mode is not specified, fetch /pdf/{filename}/info
 * and use has_text to choose: true → interactive, false → rasterized.
 * For v1, mode must be explicitly specified in the command.
 *
 * @param {Object} command - The full LoadPdf command object.
 */
function loadPdf(command) {
    var filePath = command.path;
    if (!filePath) {
        sendEvent({ type: "Error", message: "LoadPdf command missing path" });
        return;
    }

    var mode = command.mode;
    if (mode && mode.type === "Rasterized") {
        loadPdfRasterized(command);
    } else {
        loadPdfInteractive(command);
    }
}

/**
 * Load a PDF document in interactive mode (PDF.js).
 * @param {Object} command - The full LoadPdf command object.
 */
function loadPdfInteractive(command) {
    if (typeof pdfjsLib === "undefined") {
        sendEvent({ type: "Error", message: "PDF.js library not loaded" });
        return;
    }

    switchToPdfMode();

    var statusEl = document.getElementById("status");
    if (statusEl) statusEl.textContent = "PDF: loading...";

    // Extract filename from path (handle both / and \ separators).
    var filename = extractFilename(command.path);
    _pdfFilename = filename;

    var pdfUrl = "/raw/" + encodeURIComponent(filename);
    var initialPage = (command.initial_page != null) ? command.initial_page : 0;

    fetch(pdfUrl)
        .then(function(response) { return response.arrayBuffer(); })
        .then(function(data) { return pdfjsLib.getDocument({ data: data }).promise; })
        .then(function (doc) {
            _pdfDoc = doc;
            _pdfPageCount = doc.numPages;
            return doc.getPage(1).then(function (page) {
                return page.getTextContent();
            }).then(function (textContent) {
                var hasText = textContent.items.length > 0;
                _pdfHasText = hasText;
                sendEvent({
                    type: "PdfLoaded",
                    page_count: _pdfPageCount,
                    has_text: hasText
                });
                populatePdfIntrinsicMetadata(_pdfPageCount, hasText);
                renderPdfPage(initialPage);
            });
        }).catch(function (err) {
            sendEvent({ type: "Error", message: "Failed to load PDF: " + err.message });
        });
}

/**
 * Load a PDF in rasterized mode: fetch metadata from the server, then
 * display the first page as an image through OpenSeadragon.
 * @param {Object} command - The full LoadPdf command object.
 */
function loadPdfRasterized(command) {
    // console.log("rasterized command:", JSON.stringify(command));
    // console.log("command.path:", command.path);
    var filename = extractFilename(command.path);
   
    // Show OSD container, hide PDF.js container.
    switchToImageMode();
    _pdfFilename = filename;
    // console.log("extracted filename:", filename);
    _currentMode = "pdf-rasterized";

    var statusEl = document.getElementById("status");
    if (statusEl) statusEl.textContent = "PDF (rasterized): loading...";

    var initialPage = (command.initial_page != null) ? command.initial_page : 0;

    fetch("/pdf/" + encodeURIComponent(filename) + "/info")
        .then(function (r) {
            if (!r.ok) throw new Error("PDF info request failed: " + r.status);
            return r.json();
        })
        .then(function (info) {
            _pdfPageCount = info.page_count;
            _pdfHasText = info.has_text;
            _pdfCurrentPage = initialPage;
            sendEvent({
                type: "PdfLoaded",
                page_count: info.page_count,
                has_text: info.has_text
            });
            populatePdfIntrinsicMetadata(info.page_count, info.has_text);
            loadRasterizedPage(_pdfCurrentPage);
        })
        .catch(function (err) {
            sendEvent({ type: "Error", message: "Failed to load PDF info: " + err.message });
        });
}

/**
 * Load a rasterized PDF page into OpenSeadragon as a simple image.
 * Overlays work automatically since the page is displayed as an image.
 * @param {number} pageNum - 0-indexed page number.
 */
function loadRasterizedPage(pageNum) {
    if (pageNum < 0 || pageNum >= _pdfPageCount) {
        sendEvent({
            type: "Error",
            message: "Page " + pageNum + " out of range (0-" + (_pdfPageCount - 1) + ")"
        });
        return;
    }

    _pdfCurrentPage = pageNum;

    // Clear page-specific overlays when navigating.
    window._overlays = [];

    // Create the OSD viewer if it does not exist.
    if (!window.vitrineViewer) {
        window.vitrineViewer = OpenSeadragon({
            id: "osd-container",
            prefixUrl: "/assets/openseadragon/images/",
            showNavigationControl: true,
            crossOriginPolicy: "Anonymous"
        });
        setupOverlayCanvas();
        attachViewerEventListeners();
    }

    var statusEl = document.getElementById("status");
    if (statusEl) {
        statusEl.textContent = "PDF page " + (pageNum + 1) + " of " + _pdfPageCount + " (registering tiles...)";
    }

    // Register the PDF page as a tile source, then load via IIIF.
    registerTileSource({
        source_type: "pdf_page",
        path: _pdfFilename,
        page: pageNum,
        dpi: 300
    })
    .then(function (identifier) {
        var infoUrl = "http://127.0.0.1:" + _serverPort + "/iiif/" + identifier + "/info.json";
        window.vitrineViewer.open(infoUrl);

        sendEvent({
            type: "PdfPageChanged",
            page: pageNum,
            total_pages: _pdfPageCount
        });

        if (statusEl) {
            statusEl.textContent = "PDF page " + (pageNum + 1) + " of " + _pdfPageCount + " (rasterized, tiled)";
        }
    })
    .catch(function (err) {
        sendEvent({ type: "Error", message: "Failed to register PDF page tiles: " + err.message });
    });
}

/**
 * Extract the filename from a file path (handles both / and \ separators).
 * @param {string} filePath
 * @returns {string}
 */
function extractFilename(filePath) {
    var parts = filePath.split("/");
    var filename = parts[parts.length - 1];
    parts = filename.split("\\");
    return parts[parts.length - 1];
}

/**
 * Render a single PDF page into the pdf-container.
 * Clears the container and renders the requested page with a text layer
 * for text selection.
 * @param {number} pageNum - 0-indexed page number.
 */
function renderPdfPage(pageNum) {
    if (!_pdfDoc) {
        sendEvent({ type: "Error", message: "No PDF document loaded" });
        return;
    }

    if (pageNum < 0 || pageNum >= _pdfPageCount) {
        sendEvent({ type: "Error", message: "Page " + pageNum + " out of range (0-" + (_pdfPageCount - 1) + ")" });
        return;
    }

    _pdfCurrentPage = pageNum;

    var container = document.getElementById("pdf-container");
    if (!container) return;

    // Clear previous page rendering.
    container.innerHTML = "";

    // PDF.js uses 1-indexed pages.
    _pdfDoc.getPage(pageNum + 1).then(function (page) {
        var scale = (window.devicePixelRatio || 1) * 1.5;
        var viewport = page.getViewport({ scale: scale });

        // Create a wrapper for the page.
        var pageWrapper = document.createElement("div");
        pageWrapper.style.position = "relative";
        pageWrapper.style.margin = "0 auto";
        pageWrapper.style.width = (viewport.width / scale) + "px";
        pageWrapper.style.height = (viewport.height / scale) + "px";

        // Create the canvas for rendering.
        var canvas = document.createElement("canvas");
        canvas.width = viewport.width;
        canvas.height = viewport.height;
        canvas.style.width = (viewport.width / scale) + "px";
        canvas.style.height = (viewport.height / scale) + "px";

        pageWrapper.appendChild(canvas);

        // Create the text layer div.
        var textLayerDiv = document.createElement("div");
        textLayerDiv.style.position = "absolute";
        textLayerDiv.style.top = "0";
        textLayerDiv.style.left = "0";
        textLayerDiv.style.width = (viewport.width / scale) + "px";
        textLayerDiv.style.height = (viewport.height / scale) + "px";
        textLayerDiv.style.overflow = "hidden";
        textLayerDiv.style.opacity = "0.25";
        textLayerDiv.style.lineHeight = "1.0";
        textLayerDiv.className = "pdf-text-layer";

        pageWrapper.appendChild(textLayerDiv);
        container.appendChild(pageWrapper);

        var ctx = canvas.getContext("2d");
        var renderTask = page.render({
            canvasContext: ctx,
            viewport: viewport
        });

        renderTask.promise.then(function () {
            // Render the text layer for text selection.
            return page.getTextContent();
        }).then(function (textContent) {
            // Build text layer spans for selection.
            renderTextLayer(textContent, textLayerDiv, viewport, scale);

            // Attach text selection listener to this text layer.
            textLayerDiv.addEventListener("mouseup", function () {
                detectTextSelection(pageNum);
            });
        }).catch(function (err) {
            console.error("PDF page render error:", err);
        });

        // Send PdfPageChanged event.
        sendEvent({
            type: "PdfPageChanged",
            page: pageNum,
            total_pages: _pdfPageCount
        });

        var statusEl = document.getElementById("status");
        if (statusEl) {
            statusEl.textContent = "Page " + (pageNum + 1) + " of " + _pdfPageCount;
        }
    }).catch(function (err) {
        sendEvent({ type: "Error", message: "Failed to render page " + pageNum + ": " + err.message });
    });
}

/**
 * Render text layer spans from PDF.js text content for text selection.
 * @param {Object} textContent - PDF.js TextContent object.
 * @param {HTMLElement} container - The text layer div.
 * @param {Object} viewport - PDF.js viewport.
 * @param {number} scale - The rendering scale factor.
 */
function renderTextLayer(textContent, container, viewport, scale) {
    var items = textContent.items;
    for (var i = 0; i < items.length; i++) {
        var item = items[i];
        if (!item.str) continue;

        // Transform item coordinates to viewport space.
        // tx[4] and tx[5] are the x/y translation components of the combined matrix.
        var tx = pdfjsLib.Util.transform(viewport.transform, item.transform);
        var cssLeft = tx[4] / scale;
        var cssTop = tx[5] / scale - item.height;

        var span = document.createElement("span");
        span.textContent = item.str;
        span.style.position = "absolute";
        span.style.left = cssLeft + "px";
        span.style.top = cssTop + "px";
        span.style.fontSize = (item.height) + "px";
        span.style.fontFamily = "sans-serif";
        span.style.whiteSpace = "pre";
        span.style.color = "transparent";
        span.style.userSelect = "text";
        span.style.cursor = "text";

        container.appendChild(span);
    }
}

/**
 * Detect text selection after a mouseup event on the PDF text layer.
 * @param {number} pageNum - 0-indexed page number where selection occurred.
 */
function detectTextSelection(pageNum) {
    var selection = window.getSelection();
    if (!selection || selection.isCollapsed) return;

    var text = selection.toString().trim();
    if (text.length === 0) return;

    sendEvent({
        type: "PdfTextSelected",
        text: text,
        page: pageNum
    });
}

/**
 * Navigate to a specific page in the loaded PDF.
 * @param {number} page - 0-indexed page number.
 */
function pdfGotoPage(page) {
    if (_currentMode === "pdf-rasterized") {
        loadRasterizedPage(page);
    } else if (_currentMode === "pdf-interactive") {
        renderPdfPage(page);
    } else {
        sendEvent({ type: "Error", message: "PdfGotoPage: not in a PDF mode" });
    }
}

/**
 * Search for text in the loaded PDF.
 * Iterates through pages, finds matches, navigates to the first match.
 * @param {string} query - Search text.
 * @param {boolean} highlightAll - Whether to highlight all matches.
 */
function pdfSearch(query, highlightAll) {
    if (_currentMode !== "pdf-interactive" || !_pdfDoc) {
        sendEvent({ type: "Error", message: "PdfSearch: no PDF loaded in interactive mode" });
        return;
    }

    if (!query || query.length === 0) return;

    var totalMatches = 0;
    var firstMatchPage = -1;
    var pagesSearched = 0;
    var queryLower = query.toLowerCase();

    for (var p = 0; p < _pdfPageCount; p++) {
        (function (pageIdx) {
            _pdfDoc.getPage(pageIdx + 1).then(function (page) {
                return page.getTextContent();
            }).then(function (textContent) {
                var pageText = "";
                for (var i = 0; i < textContent.items.length; i++) {
                    pageText += textContent.items[i].str + " ";
                }
                var pageTextLower = pageText.toLowerCase();
                var idx = 0;
                while ((idx = pageTextLower.indexOf(queryLower, idx)) !== -1) {
                    totalMatches++;
                    if (firstMatchPage < 0) {
                        firstMatchPage = pageIdx;
                    }
                    idx += queryLower.length;
                }
                pagesSearched++;
                if (pagesSearched === _pdfPageCount) {
                    // All pages searched — report results and navigate.
                    var statusEl = document.getElementById("status");
                    if (statusEl) {
                        statusEl.textContent = totalMatches + " match(es) for \"" + query + "\"";
                    }
                    if (firstMatchPage >= 0 && firstMatchPage !== _pdfCurrentPage) {
                        renderPdfPage(firstMatchPage);
                    }
                }
            }).catch(function () {
                pagesSearched++;
            });
        })(p);
    }
}

/**
 * Set up keyboard navigation for PDF pages (arrow keys, PgUp/PgDn).
 */
function setupPdfKeyboardNavigation() {
    document.addEventListener("keydown", function (event) {
        var isInteractive = _currentMode === "pdf-interactive" && _pdfDoc;
        var isRasterized = _currentMode === "pdf-rasterized" && _pdfPageCount > 0;
        if (!isInteractive && !isRasterized) return;

        switch (event.key) {
            case "ArrowRight":
            case "PageDown":
                event.preventDefault();
                if (_pdfCurrentPage < _pdfPageCount - 1) {
                    pdfGotoPage(_pdfCurrentPage + 1);
                }
                break;
            case "ArrowLeft":
            case "PageUp":
                event.preventDefault();
                if (_pdfCurrentPage > 0) {
                    pdfGotoPage(_pdfCurrentPage - 1);
                }
                break;
            case "Home":
                event.preventDefault();
                pdfGotoPage(0);
                break;
            case "End":
                event.preventDefault();
                pdfGotoPage(_pdfPageCount - 1);
                break;
        }
    });
}

// Initialize PDF keyboard navigation.
setupPdfKeyboardNavigation();

// ---------------------------------------------------------------------------
// Image set management
// ---------------------------------------------------------------------------

/**
 * Load images from a remote IIIF Presentation API manifest.
 *
 * Emits ManifestLoaded with the manifest's label and canvas count,
 * then populates the thumbnail strip via the image set pipeline.
 * On failure, emits an Error event.
 *
 * @param {Object} command - {manifest_url: string, initial_canvas_id: string|null}
 */
function loadIiifManifest(command) {
    var manifestUrl = command.manifest_url;
    if (!manifestUrl) {
        sendEvent({ type: "Error", message: "LoadIiifManifest: missing manifest_url" });
        return;
    }

    fetch(manifestUrl)
        .then(function (response) {
            if (!response.ok) {
                throw new Error("HTTP " + response.status + " " + response.statusText);
            }
            return response.json();
        })
        .then(function (manifest) {
            var parsed = parseIiifManifest(manifest, manifestUrl);
            if (!parsed) return;

            sendEvent({
                type: "ManifestLoaded",
                label: parsed.label,
                canvas_count: parsed.entries.length,
                manifest_url: manifestUrl
            });

            populateManifestIntrinsicMetadata(
                parsed.label,
                parsed.entries.length,
                null
            );

            // Match initial_canvas_id against parsed canvas IDs.
            var initialCanvasId = null;
            if (command.initial_canvas_id) {
                for (var i = 0; i < parsed.entries.length; i++) {
                    if (parsed.entries[i].id === command.initial_canvas_id) {
                        initialCanvasId = command.initial_canvas_id;
                        break;
                    }
                }
            }

            loadImageSet({
                images: parsed.entries,
                initial_id: initialCanvasId
            });
        })
        .catch(function (err) {
            sendEvent({
                type: "Error",
                message: "Failed to fetch manifest: " + err.message
            });
        });
}

/**
 * Parse a IIIF manifest into a label and ImageSetEntry array.
 *
 * Returns null and emits an Error event if the manifest has an
 * unrecognized @context, no canvases, or no canvases with image services.
 *
 * @param {Object} manifest - The parsed JSON manifest.
 * @param {string} manifestUrl - The URL for error messages.
 * @returns {{label: string, entries: Array<Object>}|null}
 */
function parseIiifManifest(manifest, manifestUrl) {
    var version = detectIiifVersion(manifest);
    if (!version) {
        sendEvent({
            type: "Error",
            message: "Invalid IIIF manifest: unrecognized @context in " + manifestUrl
        });
        return null;
    }

    var label = extractIiifLabel(manifest.label, version);
    var canvases = version === 3
        ? (manifest.items || [])
        : ((manifest.sequences && manifest.sequences[0] && manifest.sequences[0].canvases) || []);

    if (canvases.length === 0) {
        sendEvent({
            type: "Error",
            message: "Invalid IIIF manifest: no canvases found in " + manifestUrl
        });
        return null;
    }

    var entries = [];
    for (var i = 0; i < canvases.length; i++) {
        var entry = canvasToImageSetEntry(canvases[i], i, version);
        if (entry) {
            entries.push(entry);
        } else {
            console.warn("Canvas " + i + " has no image service, skipping");
        }
    }

    if (entries.length === 0) {
        sendEvent({
            type: "Error",
            message: "Invalid IIIF manifest: no canvases with image services in " + manifestUrl
        });
        return null;
    }

    return { label: label, entries: entries };
}

/**
 * Detect IIIF Presentation API version from the manifest's @context.
 *
 * @param {Object} manifest - The parsed JSON manifest.
 * @returns {number|null} 2 for v2.1, 3 for v3.0, or null if unrecognized.
 */
function detectIiifVersion(manifest) {
    var context = manifest["@context"];
    if (!context) return null;

    var contextStr = Array.isArray(context) ? context.join(" ") : String(context);

    if (contextStr.indexOf("http://iiif.io/api/presentation/3") !== -1) {
        return 3;
    }
    if (contextStr.indexOf("http://iiif.io/api/presentation/2") !== -1) {
        return 2;
    }
    return null;
}

/**
 * Extract a human-readable label from a IIIF manifest or canvas label field.
 *
 * v3.0 labels are language maps: {"en": ["Title"]} or {"none": ["Title"]}.
 * v2.1 labels are plain strings, or objects with "@value"/"@language".
 *
 * @param {*} label - The raw label field from the manifest/canvas.
 * @param {number} version - 2 or 3.
 * @returns {string}
 */
function extractIiifLabel(label, version) {
    if (!label) return "(untitled)";

    if (typeof label === "string") return label;

    if (version === 3) {
        // Language map: pick first available language's first value.
        var keys = Object.keys(label);
        if (keys.length > 0) {
            // Prefer "en" if available, otherwise take first key.
            var lang = label["en"] ? "en" : keys[0];
            var values = label[lang];
            if (Array.isArray(values) && values.length > 0) {
                return String(values[0]);
            }
        }
        return "(untitled)";
    }

    // v2.1: could be {"@value": "Title", "@language": "en"} or array thereof.
    if (label["@value"]) return String(label["@value"]);
    if (Array.isArray(label) && label.length > 0) {
        var first = label[0];
        if (typeof first === "string") return first;
        if (first && first["@value"]) return String(first["@value"]);
    }

    return "(untitled)";
}

/**
 * Convert a IIIF canvas to an ImageSetEntry object.
 *
 * Returns null if the canvas has no usable image service.
 *
 * @param {Object} canvas - A IIIF canvas object.
 * @param {number} index - 0-based index for fallback label.
 * @param {number} version - 2 or 3.
 * @returns {Object|null} An ImageSetEntry, or null if no image service found.
 */
function canvasToImageSetEntry(canvas, index, version) {
    var canvasId = canvas["@id"] || canvas.id || ("canvas-" + index);
    var canvasLabel = extractIiifLabel(canvas.label, version) ||
        ("Canvas " + (index + 1));

    var serviceUrl = null;

    if (version === 3) {
        // v3: canvas.items[0].items[0].body.service[0].id
        serviceUrl = extractServiceUrlV3(canvas);
    } else {
        // v2.1: canvas.images[0].resource.service["@id"]
        serviceUrl = extractServiceUrlV2(canvas);
    }

    if (!serviceUrl) return null;

    // Normalize service URL: remove trailing slash.
    serviceUrl = serviceUrl.replace(/\/+$/, "");

    var infoJsonUrl = serviceUrl + "/info.json";

    var thumbnailUrl = extractThumbnailUrl(canvas, version);
    if (!thumbnailUrl) {
        // Construct thumbnail from the image service.
        thumbnailUrl = serviceUrl + "/full/,120/0/default.jpg";
    }

    return {
        id: canvasId,
        source: { type: "Iiif", info_json_url: infoJsonUrl },
        label: canvasLabel,
        thumbnail_url: thumbnailUrl
    };
}

/**
 * Extract image service URL from a v3.0 canvas.
 *
 * Returns null if the canvas structure is missing or has no service.
 *
 * @param {Object} canvas
 * @returns {string|null}
 */
function extractServiceUrlV3(canvas) {
    try {
        var body = canvas.items[0].items[0].body;
        if (!body) return null;

        var service = body.service;
        if (!service) return null;

        // service can be an array or a single object.
        var svc = Array.isArray(service) ? service[0] : service;
        if (!svc) return null;

        return svc.id || svc["@id"] || null;
    } catch (e) {
        return null;
    }
}

/**
 * Extract image service URL from a v2.1 canvas.
 *
 * Returns null if the canvas structure is missing or has no service.
 *
 * @param {Object} canvas
 * @returns {string|null}
 */
function extractServiceUrlV2(canvas) {
    try {
        var resource = canvas.images[0].resource;
        if (!resource) return null;

        var service = resource.service;
        if (!service) return null;

        // service can be an array or a single object.
        var svc = Array.isArray(service) ? service[0] : service;
        if (!svc) return null;

        return svc["@id"] || svc.id || null;
    } catch (e) {
        return null;
    }
}

/**
 * Extract a thumbnail URL from a canvas, if one is specified.
 *
 * @param {Object} canvas
 * @param {number} version - 2 or 3.
 * @returns {string|null} The thumbnail URL, or null if none specified.
 */
function extractThumbnailUrl(canvas, version) {
    var thumb = canvas.thumbnail;
    if (!thumb) return null;

    if (version === 3) {
        if (Array.isArray(thumb) && thumb.length > 0) {
            return thumb[0].id || null;
        }
        return null;
    }

    // v2.1
    if (typeof thumb === "string") return thumb;
    if (thumb["@id"]) return thumb["@id"];
    if (Array.isArray(thumb) && thumb.length > 0) {
        return thumb[0]["@id"] || thumb[0].id || null;
    }
    return null;
}

// ---------------------------------------------------------------------------
// Image set loading
// ---------------------------------------------------------------------------

/**
 * Load a batch of images with a navigable thumbnail strip.
 * Stores the set, renders thumbnails in the sidebar, and loads the initial image.
 * @param {Object} command - {images: [...], initial_id: string|null}
 */
function loadImageSet(command) {
    var images = command.images;
    if (!images || images.length === 0) {
        sendEvent({ type: "Error", message: "LoadImageSet: empty image set" });
        return;
    }

    _imageSet = images;

    // Default to first image; override if initial_id matches an entry.
    var initialIndex = 0;
    if (command.initial_id) {
        for (var i = 0; i < images.length; i++) {
            if (images[i].id === command.initial_id) {
                initialIndex = i;
                break;
            }
        }
    }

    var sidebar = document.getElementById("thumb-sidebar");
    if (sidebar) {
        sidebar.style.display = "";
        sidebar.innerHTML = "";
        for (var j = 0; j < images.length; j++) {
            sidebar.appendChild(createThumbItem(images[j], j));
        }
    }

    _imageSetActiveIndex = initialIndex;
    loadImageSetEntry(initialIndex);
    updateActiveThumb(initialIndex);

    sendEvent({
        type: "ImageSetLoaded",
        count: images.length,
        active_id: images[initialIndex].id
    });
}

/**
 * Create a thumbnail sidebar item element for an image set entry.
 * @param {Object} entry - ImageSetEntry from the set.
 * @param {number} index - Index in the set.
 * @returns {HTMLElement}
 */
function createThumbItem(entry, index) {
    var item = document.createElement("div");
    item.className = "thumb-item";
    item.dataset.index = index;
    item.dataset.id = entry.id;

    var img = document.createElement("img");
    img.src = thumbnailUrlForEntry(entry);
    img.alt = entry.label || entry.id;
    item.appendChild(img);

    var label = document.createElement("div");
    label.className = "thumb-label";
    label.textContent = entry.label || entry.id;
    item.appendChild(label);

    item.addEventListener("click", function () {
        selectImageByIndex(index);
    });

    return item;
}

/**
 * Compute the thumbnail URL for an image set entry.
 * Uses the explicit thumbnail_url if provided, otherwise constructs one
 * from the source type.
 * @param {Object} entry - ImageSetEntry
 * @returns {string}
 */
function thumbnailUrlForEntry(entry) {
    if (entry.thumbnail_url) {
        return entry.thumbnail_url;
    }

    var source = entry.source;
    switch (source.type) {
        case "LocalDirect":
        case "LocalTiled": {
            var filename = extractFilename(source.file_path);
            return "/thumb/" + encodeURIComponent(filename) + "?h=120";
        }
        case "Iiif": {
            // IIIF Image API thumbnail: full region, height 120
            var baseUrl = source.info_json_url.replace(/\/info\.json$/, "");
            return baseUrl + "/full/,120/0/default.jpg";
        }
        default:
            return "";
    }
}

/**
 * Load the image at the given index in the current set.
 * Clears overlays and loads via the existing loadImage path.
 * @param {number} index - 0-based index in _imageSet.
 */
function loadImageSetEntry(index) {
    if (!_imageSet || index < 0 || index >= _imageSet.length) return;

    // Clear overlays and metadata from previous image.
    window._overlays = [];
    redrawOverlays();
    clearMetadata();

    var entry = _imageSet[index];
    loadImage({ source: entry.source });
}

/**
 * Select an image by its id in the current set.
 * @param {string} id - The entry id.
 */
function selectImageById(id) {
    if (!_imageSet) {
        sendEvent({ type: "Error", message: "SelectImage: no image set loaded" });
        return;
    }

    for (var i = 0; i < _imageSet.length; i++) {
        if (_imageSet[i].id === id) {
            selectImageByIndex(i);
            return;
        }
    }
    sendEvent({ type: "Error", message: "SelectImage: id not found: " + id });
}

/**
 * Select an image by its index in the current set.
 * Updates the active thumbnail, loads the image, and emits ImageSelected.
 * @param {number} index - 0-based index.
 */
function selectImageByIndex(index) {
    if (!_imageSet || index < 0 || index >= _imageSet.length) return;
    // Skip re-selection to avoid redundant image reload and event noise.
    if (index === _imageSetActiveIndex) return;

    _imageSetActiveIndex = index;
    loadImageSetEntry(index);
    updateActiveThumb(index);

    sendEvent({
        type: "ImageSelected",
        id: _imageSet[index].id,
        index: index
    });
}

/**
 * Update the active thumbnail highlight in the sidebar.
 * @param {number} activeIndex - Index of the now-active thumbnail.
 */
function updateActiveThumb(activeIndex) {
    var sidebar = document.getElementById("thumb-sidebar");
    if (!sidebar) return;

    var items = sidebar.getElementsByClassName("thumb-item");
    for (var i = 0; i < items.length; i++) {
        if (i === activeIndex) {
            items[i].classList.add("active");
        } else {
            items[i].classList.remove("active");
        }
    }

    // Scroll the active thumbnail into view.
    if (items[activeIndex]) {
        items[activeIndex].scrollIntoView({ block: "nearest" });
    }
}

/**
 * Set up keyboard navigation for image sets (arrow keys).
 * Stops at boundaries (no wrapping).
 */
function setupImageSetKeyboardNavigation() {
    document.addEventListener("keydown", function (event) {
        if (!_imageSet || _imageSet.length <= 1) return;
        // Only handle arrow keys when in image mode (not PDF modes).
        if (_currentMode !== "image") return;

        switch (event.key) {
            case "ArrowRight":
            case "ArrowDown":
                event.preventDefault();
                if (_imageSetActiveIndex < _imageSet.length - 1) {
                    selectImageByIndex(_imageSetActiveIndex + 1);
                }
                break;
            case "ArrowLeft":
            case "ArrowUp":
                event.preventDefault();
                if (_imageSetActiveIndex > 0) {
                    selectImageByIndex(_imageSetActiveIndex - 1);
                }
                break;
        }
    });
}

// Initialize image set keyboard navigation.
setupImageSetKeyboardNavigation();

// Initialize metadata panel toggle button.
setupMetadataToggle();

// ---------------------------------------------------------------------------
// Metadata panel
// ---------------------------------------------------------------------------

/**
 * Handle the SetMetadata command — replace app-provided metadata sections.
 * @param {Object} command - {sections: [...]}
 */
function setMetadata(command) {
    _metadataSections = command.sections || [];
    renderMetadataPanel();
}

/**
 * Show or hide the metadata panel programmatically.
 * @param {boolean} visible
 */
function setMetadataVisible(visible) {
    _metadataPanelVisible = !!visible;
    var panel = document.getElementById("metadata-panel");
    if (panel) {
        panel.style.display = _metadataPanelVisible ? "" : "none";
    }
    resizeViewerForPanels();
    sendEvent({ type: "MetadataPanelToggled", visible: _metadataPanelVisible });
}

/**
 * Set up the metadata toggle button click handler.
 */
function setupMetadataToggle() {
    var btn = document.getElementById("metadata-toggle");
    if (btn) {
        btn.addEventListener("click", function () {
            setMetadataVisible(!_metadataPanelVisible);
        });
    }
}

/**
 * Set intrinsic viewer metadata (auto-populated, not overwritten by SetMetadata).
 * @param {Array<Object>} sections - Intrinsic metadata sections.
 */
function setIntrinsicMetadata(sections) {
    _intrinsicMetadataSections = sections;
    renderMetadataPanel();
}

/**
 * Render all metadata sections into the panel DOM.
 * Intrinsic "Viewer" sections appear first, then app-provided sections.
 */
function renderMetadataPanel() {
    var content = document.getElementById("metadata-content");
    if (!content) return;

    content.innerHTML = "";

    var allSections = _intrinsicMetadataSections.concat(_metadataSections);

    for (var i = 0; i < allSections.length; i++) {
        var section = allSections[i];
        if (!section.entries || section.entries.length === 0) continue;

        var heading = document.createElement("div");
        heading.className = "metadata-section-heading";
        heading.textContent = section.heading || "";
        content.appendChild(heading);

        for (var j = 0; j < section.entries.length; j++) {
            var entry = section.entries[j];
            var entryDiv = document.createElement("div");
            entryDiv.className = "metadata-entry";

            var keyEl = document.createElement("span");
            keyEl.className = "metadata-key";
            keyEl.textContent = entry.key || "";
            entryDiv.appendChild(keyEl);

            var valueEl = document.createElement("span");
            valueEl.className = "metadata-value";
            valueEl.textContent = entry.value || "";
            entryDiv.appendChild(valueEl);

            content.appendChild(entryDiv);
        }
    }
}

/**
 * Resize the viewer container to account for visible sidebars.
 * Called when the metadata panel, controls panel, or thumbnail sidebar shows/hides.
 */
function resizeViewerForPanels() {
    // The flex layout handles sizing automatically, but OSD needs a
    // resize notification to adjust its viewport.
    // Delay to let the flex layout settle before telling OSD to resize.
    setTimeout(function () {
        var container = document.getElementById("osd-container");
        if (!container || !window.vitrineViewer || !window.vitrineViewer.viewport) return;
        var newSize = new OpenSeadragon.Point(container.clientWidth, container.clientHeight);
        window.vitrineViewer.viewport.resize(newSize);
        window.vitrineViewer.viewport.goHome(true);
        resizeOverlayCanvas();
        redrawOverlays();
    }, 50);
}

/**
 * Auto-populate intrinsic metadata for an image load.
 * @param {number} width - Image width in pixels.
 * @param {number} height - Image height in pixels.
 */
function populateImageIntrinsicMetadata(width, height) {
    var sourceType = "Unknown";
    if (_imageSet && _imageSetActiveIndex >= 0) {
        var entry = _imageSet[_imageSetActiveIndex];
        if (entry && entry.source) {
            sourceType = formatSourceType(entry.source.type);
        }
    } else if (_currentMode === "image") {
        // Infer from the last loadImage call — no image set active.
        sourceType = "Image";
    }

    setIntrinsicMetadata([{
        heading: "Viewer",
        entries: [
            { key: "Dimensions", value: width + " \u00d7 " + height + " px" },
            { key: "Source", value: sourceType }
        ]
    }]);
}

/**
 * Auto-populate intrinsic metadata for a IIIF manifest load.
 * @param {string} label - Manifest label.
 * @param {number} canvasCount - Number of canvases.
 * @param {string} [canvasLabel] - Current canvas label.
 */
function populateManifestIntrinsicMetadata(label, canvasCount, canvasLabel) {
    var entries = [
        { key: "Manifest", value: label || "(untitled)" },
        { key: "Canvases", value: String(canvasCount) }
    ];
    if (canvasLabel) {
        entries.push({ key: "Current canvas", value: canvasLabel });
    }
    setIntrinsicMetadata([{
        heading: "Viewer",
        entries: entries
    }]);
}

/**
 * Auto-populate intrinsic metadata for a PDF load.
 * @param {number} pageCount - Number of pages.
 * @param {boolean} hasText - Whether the PDF has extractable text.
 */
function populatePdfIntrinsicMetadata(pageCount, hasText) {
    setIntrinsicMetadata([{
        heading: "Viewer",
        entries: [
            { key: "Pages", value: String(pageCount) },
            { key: "Text content", value: hasText ? "Yes" : "No" }
        ]
    }]);
}

/**
 * Format an ImageSource type string for display.
 * @param {string} sourceType - "Iiif", "LocalTiled", or "LocalDirect".
 * @returns {string}
 */
function formatSourceType(sourceType) {
    switch (sourceType) {
        case "Iiif": return "IIIF";
        case "LocalTiled": return "Local Tiled";
        case "LocalDirect": return "Local Direct";
        default: return sourceType || "Unknown";
    }
}

/**
 * Clear intrinsic and app-provided metadata (called on image switch).
 * Does not hide the panel — only clears the displayed data.
 */
function clearMetadata() {
    _metadataSections = [];
    _intrinsicMetadataSections = [];
    renderMetadataPanel();
}

// ---------------------------------------------------------------------------
// Coordinate round-trip validation (SPEC Risk 3)
// ---------------------------------------------------------------------------

/**
 * Self-test: verify coordinate conversion round-trips correctly.
 * Runs after the first image loads. Logs result to console and sends
 * an Error event if the test fails.
 */
function testCoordinateRoundTrip() {
    var testX = 0.3;
    var testY = 0.7;
    var tolerance = 1e-10;

    // normalized -> viewport -> normalized
    var vp = normalizedToViewport(testX, testY);
    var back = viewportToNormalized(vp.x, vp.y);

    var dx = Math.abs(back.x - testX);
    var dy = Math.abs(back.y - testY);

    if (dx < tolerance && dy < tolerance) {
        console.log("Coordinate round-trip test: PASS (delta x=" + dx + ", y=" + dy + ")");
    } else {
        var msg = "Coordinate round-trip test: FAIL (expected " +
            testX + "," + testY + " got " + back.x + "," + back.y +
            " delta x=" + dx + " y=" + dy + ")";
        console.error(msg);
        sendEvent({ type: "Error", message: msg });
    }

    // Also test the full canvas pixel round-trip if viewer is available.
    var viewer = window.vitrineViewer;
    if (viewer && viewer.viewport) {
        var canvasPt = normalizedToCanvasPixel(testX, testY);
        var backFull = canvasPixelToNormalized(canvasPt.x, canvasPt.y);

        var dxFull = Math.abs(backFull.x - testX);
        var dyFull = Math.abs(backFull.y - testY);

        if (dxFull < 1e-6 && dyFull < 1e-6) {
            console.log("Canvas pixel round-trip test: PASS (delta x=" + dxFull + ", y=" + dyFull + ")");
        } else {
            var msgFull = "Canvas pixel round-trip test: FAIL (expected " +
                testX + "," + testY + " got " + backFull.x + "," + backFull.y +
                " delta x=" + dxFull + " y=" + dyFull + ")";
            console.error(msgFull);
            sendEvent({ type: "Error", message: msgFull });
        }
    }
}

// ---------------------------------------------------------------------------
// Controls panel
// ---------------------------------------------------------------------------

/**
 * Show or hide the controls panel programmatically.
 * @param {boolean} visible
 */
function setControlsVisible(visible) {
    _controlsPanelVisible = !!visible;
    var panel = document.getElementById("controls-panel");
    var toggle = document.getElementById("controls-toggle");
    if (panel) {
        panel.style.display = _controlsPanelVisible ? "" : "none";
    }
    if (toggle) {
        toggle.style.display = _controlsPanelVisible ? "none" : "";
    }
    resizeViewerForPanels();
    sendEvent({ type: "ControlsPanelToggled", visible: _controlsPanelVisible });
}

/**
 * Set up event listeners for the controls panel UI elements.
 * Called once during bootstrap.
 */
function setupControlsPanel() {
    // Collapse button hides the panel.
    var collapseBtn = document.getElementById("controls-collapse");
    if (collapseBtn) {
        collapseBtn.addEventListener("click", function () {
            setControlsVisible(false);
        });
    }

    // Toggle button shows the panel (visible when panel is hidden).
    var toggleBtn = document.getElementById("controls-toggle");
    if (toggleBtn) {
        toggleBtn.addEventListener("click", function () {
            setControlsVisible(true);
        });
    }

    // Display mode radio buttons.
    var radios = document.querySelectorAll('input[name="display-mode"]');
    for (var i = 0; i < radios.length; i++) {
        radios[i].addEventListener("change", function () {
            handleDisplayModeChange(this.value);
        });
    }

    // Sliders — live CSS filter preview on input.
    var contrastSlider = document.getElementById("contrast-slider");
    var brightnessSlider = document.getElementById("brightness-slider");
    var rotationSlider = document.getElementById("rotation-slider");

    if (contrastSlider) {
        contrastSlider.addEventListener("input", function () {
            _contrastValue = parseFloat(this.value);
            document.getElementById("contrast-value").textContent = _contrastValue.toFixed(2);
            onSliderChange();
        });
    }

    if (brightnessSlider) {
        brightnessSlider.addEventListener("input", function () {
            _brightnessValue = parseInt(this.value, 10);
            document.getElementById("brightness-value").textContent = _brightnessValue;
            onSliderChange();
        });
    }

    if (rotationSlider) {
        rotationSlider.addEventListener("input", function () {
            _rotationValue = parseFloat(this.value);
            document.getElementById("rotation-value").textContent = _rotationValue.toFixed(1) + "\u00b0";
            onSliderChange();
        });
    }

    // Apply button.
    var applyBtn = document.getElementById("apply-btn");
    if (applyBtn) {
        applyBtn.addEventListener("click", function () {
            _applyPending = true;
            applyBtn.textContent = "Applying\u2026";
            applyBtn.disabled = true;
            sendEvent({
                type: "PreprocessingApplied",
                contrast: _contrastValue,
                brightness: _brightnessValue,
                rotation: _rotationValue
            });
        });
    }

    // Reset button.
    var resetBtn = document.getElementById("reset-btn");
    if (resetBtn) {
        resetBtn.addEventListener("click", function () {
            resetPreprocessing();
            sendEvent({ type: "PreprocessingReset" });
        });
    }

    // Crop button.
    var cropBtn = document.getElementById("crop-btn");
    if (cropBtn) {
        cropBtn.addEventListener("click", function () {
            startCropMode();
        });
    }

    // Crop confirm button.
    var cropConfirmBtn = document.getElementById("crop-confirm-btn");
    if (cropConfirmBtn) {
        cropConfirmBtn.addEventListener("click", function () {
            confirmCrop();
        });
    }

    // Crop cancel button.
    var cropCancelBtn = document.getElementById("crop-cancel-btn");
    if (cropCancelBtn) {
        cropCancelBtn.addEventListener("click", function () {
            cancelCrop();
        });
    }

    // Revert button.
    var revertBtn = document.getElementById("revert-btn");
    if (revertBtn) {
        revertBtn.addEventListener("click", function () {
            sendEvent({ type: "RevertRequested" });
        });
    }
}

/**
 * Handle a display mode radio button change.
 * @param {string} mode - "original", "processed", or "binarized".
 */
function handleDisplayModeChange(mode) {
    _displayMode = mode;

    if (mode === "original") {
        removeCssFilters();
        _binarizedActive = false;
    } else if (mode === "processed") {
        applyCssFilters();
        _binarizedActive = false;
    } else if (mode === "binarized") {
        removeCssFilters();
        _binarizedActive = true;
        sendEvent({ type: "DisplayModeChanged", mode: "binarized" });
    }

    if (mode !== "binarized") {
        sendEvent({ type: "DisplayModeChanged", mode: mode });
    }
}

/**
 * Called when any preprocessing slider changes value.
 * Applies live CSS filter preview and auto-switches to "processed" mode
 * if any value differs from default. Switches back to "original" if all
 * values return to defaults.
 */
function onSliderChange() {
    var isDefault = Math.abs(_contrastValue - 1.0) < 0.001 &&
                    _brightnessValue === 0 &&
                    Math.abs(_rotationValue) < 0.001;

    if (isDefault && _displayMode === "processed") {
        setDisplayModeRadio("original");
        _displayMode = "original";
        removeCssFilters();
        sendEvent({ type: "DisplayModeChanged", mode: "original" });
    } else if (!isDefault && _displayMode === "original") {
        setDisplayModeRadio("processed");
        _displayMode = "processed";
        applyCssFilters();
        sendEvent({ type: "DisplayModeChanged", mode: "processed" });
    } else if (_displayMode === "processed") {
        applyCssFilters();
    }
}

/**
 * Apply CSS filters to the OSD container based on current slider values.
 *
 * CSS filter mapping:
 * - contrast: direct pass-through (CSS contrast(1.0) = identity)
 * - brightness: map -50..50 to 0.5..1.5 (CSS brightness(1.0) = identity)
 * - rotation: CSS transform rotate() on the container
 */
function applyCssFilters() {
    var container = document.getElementById("osd-container");
    if (!container) return;

    // CSS brightness maps: -50 → 0.5, 0 → 1.0, 50 → 1.5
    var cssBrightness = 1.0 + (_brightnessValue / 100.0);
    var filterStr = "contrast(" + _contrastValue + ") brightness(" + cssBrightness + ")";
    container.style.filter = filterStr;

    // Rotation via CSS transform.
    // This may interact with OSD coordinate system — if it causes problems
    // with overlays, defer rotation preview (see session spec note).
    if (Math.abs(_rotationValue) > 0.001) {
        container.style.transform = "rotate(" + _rotationValue + "deg)";
    } else {
        container.style.transform = "";
    }
}

/**
 * Remove all CSS filters and transforms from the OSD container.
 */
function removeCssFilters() {
    var container = document.getElementById("osd-container");
    if (!container) return;
    container.style.filter = "";
    container.style.transform = "";
}

/**
 * Set the display mode radio button to match a given mode.
 * @param {string} mode - "original", "processed", or "binarized".
 */
function setDisplayModeRadio(mode) {
    var radios = document.querySelectorAll('input[name="display-mode"]');
    for (var i = 0; i < radios.length; i++) {
        radios[i].checked = (radios[i].value === mode);
    }
}

/**
 * Reset all preprocessing sliders to defaults and remove CSS filters.
 */
function resetPreprocessing() {
    _contrastValue = 1.0;
    _brightnessValue = 0;
    _rotationValue = 0.0;
    _displayMode = "original";
    _binarizedActive = false;

    var contrastSlider = document.getElementById("contrast-slider");
    var brightnessSlider = document.getElementById("brightness-slider");
    var rotationSlider = document.getElementById("rotation-slider");

    if (contrastSlider) contrastSlider.value = "1.0";
    if (brightnessSlider) brightnessSlider.value = "0";
    if (rotationSlider) rotationSlider.value = "0";

    document.getElementById("contrast-value").textContent = "1.00";
    document.getElementById("brightness-value").textContent = "0";
    document.getElementById("rotation-value").textContent = "0.0\u00b0";

    setDisplayModeRadio("original");
    removeCssFilters();
    resetApplyButton();
}

/**
 * Reset the Apply button to its default state.
 */
function resetApplyButton() {
    _applyPending = false;
    var applyBtn = document.getElementById("apply-btn");
    if (applyBtn) {
        applyBtn.textContent = "Apply";
        applyBtn.disabled = false;
    }
}

/**
 * Set preprocessing slider values programmatically (from SetPreprocessingValues command).
 * @param {number} contrast - Contrast multiplier.
 * @param {number} brightness - Brightness offset.
 * @param {number} rotation - Rotation in degrees.
 */
function setPreprocessingValues(contrast, brightness, rotation) {
    _contrastValue = contrast;
    _brightnessValue = brightness;
    _rotationValue = rotation;

    var contrastSlider = document.getElementById("contrast-slider");
    var brightnessSlider = document.getElementById("brightness-slider");
    var rotationSlider = document.getElementById("rotation-slider");

    if (contrastSlider) contrastSlider.value = String(contrast);
    if (brightnessSlider) brightnessSlider.value = String(brightness);
    if (rotationSlider) rotationSlider.value = String(rotation);

    document.getElementById("contrast-value").textContent = contrast.toFixed(2);
    document.getElementById("brightness-value").textContent = String(Math.round(brightness));
    document.getElementById("rotation-value").textContent = rotation.toFixed(1) + "\u00b0";

    var isDefault = Math.abs(contrast - 1.0) < 0.001 &&
                    brightness === 0 &&
                    Math.abs(rotation) < 0.001;

    if (isDefault) {
        setDisplayModeRadio("original");
        _displayMode = "original";
        removeCssFilters();
    } else {
        setDisplayModeRadio("processed");
        _displayMode = "processed";
        applyCssFilters();
    }
}

// ---------------------------------------------------------------------------
// Crop mode
// ---------------------------------------------------------------------------

/**
 * Enter crop mode: show instructions, wait for RegionSelected event.
 */
function startCropMode() {
    _cropMode = true;
    _pendingCropRegion = null;
    var instructions = document.getElementById("crop-instructions");
    var confirm = document.getElementById("crop-confirm");
    if (instructions) instructions.style.display = "";
    if (confirm) confirm.style.display = "none";
    // Disable OSD pan/zoom so normal drag creates the crop selection.
    if (window.vitrineViewer) {
        window.vitrineViewer.setMouseNavEnabled(false);
    }
}

/**
 * Called when a RegionSelected event arrives while crop mode is active.
 * Shows the confirm/cancel UI with the selected coordinates.
 * @param {Object} region - {x, y, w, h} in normalized coordinates.
 */
function onCropRegionSelected(region) {
    _pendingCropRegion = region;
    var instructions = document.getElementById("crop-instructions");
    var confirm = document.getElementById("crop-confirm");
    var coords = document.getElementById("crop-coords");

    if (instructions) instructions.style.display = "none";
    if (confirm) confirm.style.display = "";
    if (coords) {
        coords.textContent = "x:" + region.x.toFixed(3) +
            " y:" + region.y.toFixed(3) +
            " w:" + region.w.toFixed(3) +
            " h:" + region.h.toFixed(3);
    }
}

/**
 * Confirm the pending crop and send the CropRequested event.
 */
function confirmCrop() {
    if (_pendingCropRegion) {
        sendEvent({
            type: "CropRequested",
            region: _pendingCropRegion
        });
    }
    exitCropMode();
}

/**
 * Cancel the pending crop without sending an event.
 */
function cancelCrop() {
    exitCropMode();
}

/**
 * Exit crop mode: hide instructions and confirm UI, reset state.
 */
function exitCropMode() {
    _cropMode = false;
    _pendingCropRegion = null;
    _cropSelection = null;
    var instructions = document.getElementById("crop-instructions");
    var confirm = document.getElementById("crop-confirm");
    if (instructions) instructions.style.display = "none";
    if (confirm) confirm.style.display = "none";
    // Re-enable OSD pan/zoom unless drawing mode is still active.
    if (window.vitrineViewer && !_drawingMode) {
        window.vitrineViewer.setMouseNavEnabled(true);
    }
    redrawOverlays();
}

// ---------------------------------------------------------------------------
// Segmentation region list and action buttons
// ---------------------------------------------------------------------------

/** @type {boolean} Whether an auto-segment request is pending (loading indicator). */
var _autoSegmentPending = false;

/** @type {boolean} Whether an extract-features request is pending (loading indicator). */
var _extractPending = false;

/**
 * Test whether an overlay belongs to the segmentation workflow.
 * Only Rect overlays in groups "segmentation" or "auto-segment" are listed.
 * @param {Object} overlay
 * @returns {boolean}
 */
function isSegmentationOverlay(overlay) {
    if (!overlay || !overlay.geometry || overlay.geometry.type !== "Rect") return false;
    var group = overlay.group;
    return group === "segmentation" || group === "auto-segment";
}

/**
 * Get all segmentation overlays from the overlay array.
 * @returns {Array<Object>}
 */
function getSegmentationOverlays() {
    var result = [];
    for (var i = 0; i < window._overlays.length; i++) {
        if (isSegmentationOverlay(window._overlays[i])) {
            result.push(window._overlays[i]);
        }
    }
    return result;
}

/**
 * Rebuild the region list in the controls panel from current overlays.
 * Called whenever overlays are added, removed, or resized.
 */
function rebuildRegionList() {
    var listEl = document.getElementById("region-list");
    if (!listEl) return;

    listEl.innerHTML = "";
    var regions = getSegmentationOverlays();

    for (var i = 0; i < regions.length; i++) {
        var overlay = regions[i];
        var item = createRegionListItem(overlay, i + 1);
        listEl.appendChild(item);
    }

    updateRegionCountBadge(regions.length);
}

/**
 * Create a DOM element for a single region list item.
 * @param {Object} overlay - The overlay object.
 * @param {number} index - 1-based display index.
 * @returns {HTMLElement}
 */
function createRegionListItem(overlay, index) {
    var item = document.createElement("div");
    item.className = "region-item";
    item.dataset.overlayId = overlay.id;
    if (overlay.id === _selectedOverlayId) {
        item.className += " selected";
    }

    var origin = (overlay.group === "auto-segment") ? "auto" : "drawn";
    var label = overlay.label || ("Region " + index);
    var region = overlay.geometry.region;
    var dimensionStr = Math.round(region.w * 1000) / 1000 + " \u00d7 " +
                       Math.round(region.h * 1000) / 1000;

    var infoDiv = document.createElement("div");
    infoDiv.className = "region-item-info";

    var labelSpan = document.createElement("span");
    labelSpan.className = "region-item-label";
    labelSpan.textContent = label;
    infoDiv.appendChild(labelSpan);

    var detailSpan = document.createElement("span");
    detailSpan.className = "region-item-detail";
    detailSpan.textContent = origin + " \u00b7 " + dimensionStr;
    infoDiv.appendChild(detailSpan);

    item.appendChild(infoDiv);

    var deleteBtn = document.createElement("button");
    deleteBtn.className = "region-item-delete";
    deleteBtn.title = "Delete region";
    deleteBtn.textContent = "\u00d7";
    deleteBtn.addEventListener("click", function (e) {
        e.stopPropagation();
        deleteOverlayById(overlay.id);
        rebuildRegionList();
    });
    item.appendChild(deleteBtn);

    item.addEventListener("click", function () {
        selectAndNavigateToOverlay(overlay.id);
    });

    return item;
}

/**
 * Update the region count badge in the controls panel header.
 * @param {number} count
 */
function updateRegionCountBadge(count) {
    var badge = document.getElementById("region-count-badge");
    if (badge) {
        badge.textContent = count > 0 ? "(" + count + ")" : "";
    }
}

/**
 * Select an overlay and navigate the viewer to show it.
 * Used when clicking a region list item or programmatically.
 * @param {string} overlayId
 */
function selectAndNavigateToOverlay(overlayId) {
    var overlay = findOverlayById(overlayId);
    if (!overlay || !overlay.geometry || overlay.geometry.type !== "Rect") return;

    _selectedOverlayId = overlayId;
    redrawOverlays();
    rebuildRegionList();

    // Navigate viewer to the overlay with 20% padding.
    var region = overlay.geometry.region;
    var padX = region.w * 0.2;
    var padY = region.h * 0.2;
    var paddedRegion = {
        x: Math.max(0, region.x - padX),
        y: Math.max(0, region.y - padY),
        w: Math.min(1.0 - Math.max(0, region.x - padX), region.w + 2 * padX),
        h: Math.min(1.0 - Math.max(0, region.y - padY), region.h + 2 * padY)
    };

    var viewer = window.vitrineViewer;
    if (viewer && viewer.viewport) {
        var vpTopLeft = normalizedToViewport(paddedRegion.x, paddedRegion.y);
        var vpBottomRight = normalizedToViewport(
            paddedRegion.x + paddedRegion.w,
            paddedRegion.y + paddedRegion.h
        );
        var vpRect = new OpenSeadragon.Rect(
            vpTopLeft.x,
            vpTopLeft.y,
            vpBottomRight.x - vpTopLeft.x,
            vpBottomRight.y - vpTopLeft.y
        );
        viewer.viewport.fitBounds(vpRect);
    }

    // Brief highlight flash on the selected region.
    highlightRegion({
        region: region,
        color: "rgba(91, 155, 213, 0.4)",
        duration_ms: 400
    });
}

/**
 * Clear all segmentation overlays and send AllRegionsCleared event.
 */
function clearAllSegmentationRegions() {
    var toRemove = [];
    for (var i = window._overlays.length - 1; i >= 0; i--) {
        if (isSegmentationOverlay(window._overlays[i])) {
            toRemove.push(window._overlays[i].id);
            window._overlays.splice(i, 1);
        }
    }

    if (_selectedOverlayId && toRemove.indexOf(_selectedOverlayId) >= 0) {
        _selectedOverlayId = null;
    }

    redrawOverlays();
    rebuildRegionList();

    if (toRemove.length > 0) {
        sendEvent({ type: "AllRegionsCleared" });
    }
}

/**
 * Set up event listeners for segmentation buttons.
 * Called once during bootstrap.
 */
function setupSegmentationControls() {
    var autoSegBtn = document.getElementById("auto-segment-btn");
    if (autoSegBtn) {
        autoSegBtn.addEventListener("click", function () {
            if (_autoSegmentPending) return;
            _autoSegmentPending = true;
            autoSegBtn.textContent = "Segmenting\u2026";
            autoSegBtn.disabled = true;
            sendEvent({ type: "AutoSegmentRequested" });
        });
    }

    var extractBtn = document.getElementById("extract-btn");
    if (extractBtn) {
        extractBtn.addEventListener("click", function () {
            if (_extractPending) return;
            _extractPending = true;
            extractBtn.textContent = "Extracting\u2026";
            extractBtn.disabled = true;
            var resultEl = document.getElementById("extract-result");
            if (resultEl) resultEl.style.display = "none";
            sendEvent({ type: "ExtractFeaturesRequested" });
        });
    }

    var clearBtn = document.getElementById("clear-regions-btn");
    if (clearBtn) {
        clearBtn.addEventListener("click", function () {
            clearAllSegmentationRegions();
        });
    }
}

/**
 * Handle the ExtractionComplete command from the host app.
 * Clears the loading state and shows a result message.
 * @param {boolean} success
 * @param {string} message
 */
function handleExtractionComplete(success, message) {
    _extractPending = false;
    var extractBtn = document.getElementById("extract-btn");
    if (extractBtn) {
        extractBtn.textContent = "Extract Features";
        extractBtn.disabled = false;
    }

    var resultEl = document.getElementById("extract-result");
    if (resultEl) {
        resultEl.textContent = message;
        resultEl.className = "extract-result " + (success ? "success" : "error");
        resultEl.style.display = "";

        // Auto-hide after 5 seconds.
        setTimeout(function () {
            resultEl.style.display = "none";
        }, 5000);
    }
}

/**
 * Reset the auto-segment button loading state.
 * Called when AddOverlays arrives with auto-segment group.
 */
function resetAutoSegmentButton() {
    _autoSegmentPending = false;
    var btn = document.getElementById("auto-segment-btn");
    if (btn) {
        btn.textContent = "Auto-segment";
        btn.disabled = false;
    }
}

// ---------------------------------------------------------------------------
// AG Grid table handlers
// ---------------------------------------------------------------------------

/**
 * Map a ColumnType string to the appropriate AG Grid filter type.
 * @param {string} columnType - One of "Text", "Number", "Date", "Boolean", "Tag".
 * @returns {string|boolean} AG Grid filter identifier or true for default.
 */
function agGridFilterForColumnType(columnType) {
    switch (columnType) {
        case "Number":
            return "agNumberColumnFilter";
        case "Date":
            return "agDateColumnFilter";
        case "Text":
            return "agTextColumnFilter";
        default:
            return true;
    }
}

/**
 * Emit a TableColumnsChanged event with the current column state.
 * Called after column visibility or resize changes in AG Grid.
 */
function emitTableColumnsChanged() {
    if (!_gridApi) return;
    var colState = _gridApi.getColumnState();
    var columns = colState.map(function (cs) {
        return {
            column_id: cs.colId,
            visible: !cs.hide,
            width: cs.width || 0
        };
    });
    sendEvent({
        type: "TableColumnsChanged",
        columns: columns
    });
}

/**
 * Escape HTML special characters to prevent XSS in cell renderers.
 * @param {string} text - Raw text to escape.
 * @returns {string} HTML-safe string.
 */
function escapeHtml(text) {
    var div = document.createElement("div");
    div.appendChild(document.createTextNode(text));
    return div.innerHTML;
}

/**
 * Render a source type value as a styled badge.
 * @param {Object} params - AG Grid cell renderer params.
 * @returns {string} HTML string for the cell.
 */
function typeBadgeCellRenderer(params) {
    if (!params.value) return "";
    var badgeClass = "type-badge type-badge-" +
        String(params.value).toLowerCase().replace(/[^a-z0-9]/g, "-");
    return '<span class="' + badgeClass + '">' +
        escapeHtml(params.value) + '</span>';
}

/**
 * Render a boolean value as a checkmark or empty.
 * @param {Object} params - AG Grid cell renderer params.
 * @returns {string} HTML string for the cell.
 */
function booleanCellRenderer(params) {
    var val = String(params.value || "").toLowerCase();
    if (val === "true" || val === "checked" || val === "yes" || val === "1") {
        return '<span class="bool-check">&#10003;</span>';
    }
    if (val === "false" || val === "unchecked" || val === "no" || val === "0") {
        return '<span class="bool-empty">&#x2013;</span>';
    }
    return escapeHtml(params.value || "");
}

/**
 * Handle the LoadTable command. Switches to table mode, creates an AG Grid
 * with the specified columns and rows, and emits TableReady.
 * @param {Object} command - The full LoadTable command object.
 */
function handleLoadTable(command) {
    switchToTableMode();

    var config = command.config || {};
    _tableConfig = config;

    var frozenCount = config.frozen_columns || 0;

    // Map Vitrine TableColumn definitions to AG Grid columnDefs.
    var columnDefs = (command.columns || []).map(function (col, index) {
        var def = {
            field: col.id,
            headerName: col.label,
            sortable: col.sortable !== false,
            filter: col.filterable !== false ? agGridFilterForColumnType(col.column_type) : false,
            editable: col.editable || false,
            hide: col.visible === false,
            resizable: true
        };
        if (col.width != null) {
            def.width = col.width;
        }
        if (index < frozenCount) {
            def.pinned = "left";
        }
        if (col.column_type === "Boolean") {
            def.cellRenderer = booleanCellRenderer;
        }
        if (col.id === "source_type" || col.column_type === "Tag") {
            def.cellRenderer = typeBadgeCellRenderer;
        }
        return def;
    });

    // Map Vitrine TableRow data to AG Grid rowData objects.
    var rowData = (command.rows || []).map(function (row) {
        var obj = { _rowId: row.id };
        if (row.cells) {
            for (var key in row.cells) {
                if (row.cells.hasOwnProperty(key)) {
                    obj[key] = row.cells[key];
                }
            }
        }
        return obj;
    });

    var gridOptions = {
        columnDefs: columnDefs,
        rowData: rowData,
        defaultColDef: { resizable: true, sortable: true },
        cacheQuickFilter: true,
        statusBar: {
            statusPanels: [
                {
                    statusPanel: "agTotalAndFilteredRowCountComponent",
                    align: "left",
                },
                {
                    statusPanel: "agSelectedRowCountComponent",
                    align: "right",
                },
            ],
        },
        rowSelection: config.enable_multi_select ? "multiple" : "single",
        getRowId: function (params) { return params.data._rowId; },
        onRowClicked: function (event) {
            sendEvent({ type: "TableRowClicked", row_id: event.data._rowId });
        },
        onRowDoubleClicked: function (event) {
            sendEvent({ type: "TableRowDoubleClicked", row_id: event.data._rowId });
        },
        onSortChanged: function (event) {
            var sortState = event.api.getColumnState()
                .filter(function (c) { return c.sort; });
            if (sortState.length > 0) {
                sendEvent({
                    type: "TableSortChanged",
                    column_id: sortState[0].colId,
                    ascending: sortState[0].sort === "asc"
                });
            }
        },
        onFilterChanged: function (event) {
            var filterModel = event.api.getFilterModel();
            for (var col in filterModel) {
                if (filterModel.hasOwnProperty(col)) {
                    sendEvent({
                        type: "TableFilterChanged",
                        column_id: col,
                        value: filterModel[col].filter || ""
                    });
                }
            }
        },
        onCellValueChanged: function (event) {
            if (event.oldValue !== event.newValue) {
                sendEvent({
                    type: "TableCellEdited",
                    row_id: event.data._rowId,
                    column_id: event.colDef.field,
                    old_value: String(event.oldValue || ""),
                    new_value: String(event.newValue || "")
                });
            }
        },
        onSelectionChanged: function (event) {
            var selectedIds = event.api.getSelectedRows()
                .map(function (row) { return row._rowId; });
            sendEvent({
                type: "TableSelectionChanged",
                row_ids: selectedIds
            });
        },
        onColumnVisible: function () {
            emitTableColumnsChanged();
        },
        onColumnResized: function (event) {
            if (event.finished) {
                emitTableColumnsChanged();
            }
        }
    };

    if (config.row_height != null) {
        gridOptions.rowHeight = config.row_height;
    }

    // Destroy any existing grid before creating a new one.
    if (_gridApi) {
        _gridApi.destroy();
        _gridApi = null;
    }

    var container = document.getElementById("table-container");
    container.innerHTML = "";
    container.className = "ag-theme-alpine";
    _gridApi = agGrid.createGrid(container, gridOptions);

    // Show the quick filter toolbar and wire up the search input.
    var toolbar = document.getElementById("table-toolbar");
    if (toolbar) toolbar.style.display = "block";

    var quickFilterInput = document.getElementById("table-quick-filter");
    if (quickFilterInput) {
        quickFilterInput.value = "";
        quickFilterInput.addEventListener("input", function () {
            if (_gridApi) {
                _gridApi.setGridOption("quickFilterText", this.value);
            }
        });
    }

    sendEvent({
        type: "TableReady",
        row_count: rowData.length,
        column_count: columnDefs.length
    });

    var statusEl = document.getElementById("status");
    if (statusEl) {
        statusEl.textContent = "Table: " + rowData.length + " rows, " + columnDefs.length + " columns";
    }
}

/**
 * Handle the UpdateTableData command. Replaces row data in the current grid.
 * @param {Object} command - The UpdateTableData command with rows array.
 */
function handleUpdateTableData(command) {
    if (!_gridApi) {
        sendEvent({ type: "Error", message: "UpdateTableData: no table loaded" });
        return;
    }

    var newRowData = (command.rows || []).map(function (row) {
        var obj = { _rowId: row.id };
        if (row.cells) {
            for (var key in row.cells) {
                if (row.cells.hasOwnProperty(key)) {
                    obj[key] = row.cells[key];
                }
            }
        }
        return obj;
    });

    _gridApi.setGridOption("rowData", newRowData);
}

/**
 * Handle the SetTableSelection command. Selects rows by their IDs.
 * @param {Object} command - The SetTableSelection command with row_ids array.
 */
function handleSetTableSelection(command) {
    if (!_gridApi) {
        sendEvent({ type: "Error", message: "SetTableSelection: no table loaded" });
        return;
    }

    var targetIds = command.row_ids || [];
    var targetSet = {};
    for (var i = 0; i < targetIds.length; i++) {
        targetSet[targetIds[i]] = true;
    }

    _gridApi.forEachNode(function (node) {
        var isTarget = node.data && targetSet[node.data._rowId];
        node.setSelected(!!isTarget);
    });
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

/**
 * Apply CSS custom properties to the document root.
 *
 * Tokens are set on document.documentElement so they cascade to all
 * content. Also sets document.body.backgroundColor from the surface
 * primary token if present, so the window background matches.
 *
 * @param {Object} command - The SetTheme command with a tokens object.
 */
function handleSetTheme(command) {
    var tokens = command.tokens;
    if (!tokens) return;

    var root = document.documentElement;
    for (var key in tokens) {
        if (tokens.hasOwnProperty(key)) {
            root.style.setProperty(key, tokens[key]);
        }
    }

    // Match window/body background to the primary surface
    var bg = tokens["--pf-surface-primary"];
    if (bg) {
        document.body.style.backgroundColor = bg;
    }
}

// ---------------------------------------------------------------------------
// Bootstrap
// ---------------------------------------------------------------------------

// Expose handleCommand globally for wry's evaluate_script.
window.handleCommand = handleCommand;

// Set up the controls panel event listeners.
setupControlsPanel();

// Set up segmentation controls.
setupSegmentationControls();

// Send Ready event on page load.
if (document.readyState === "complete" || document.readyState === "interactive") {
    sendEvent({ type: "Ready" });
} else {
    document.addEventListener("DOMContentLoaded", function () {
        sendEvent({ type: "Ready" });
    });
}

console.log("Bridge loaded, IPC ready");
