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
    var container = document.getElementById("viewer");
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
    var container = document.getElementById("viewer");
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

    // Emit ImageLoaded when the first image opens.
    viewer.addHandler("open", function () {
        var tiledImage = viewer.world.getItemAt(0);
        if (tiledImage) {
            var size = tiledImage.getContentSize();
            sendEvent({
                type: "ImageLoaded",
                width: size.x,
                height: size.y
            });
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

    var container = document.getElementById("viewer");
    if (!container) return;

    ctx.clearRect(0, 0, container.clientWidth, container.clientHeight);

    // Draw persistent overlays.
    for (var i = 0; i < window._overlays.length; i++) {
        drawOverlay(ctx, window._overlays[i]);
    }

    // Draw active highlights.
    for (var h = 0; h < _highlights.length; h++) {
        drawHighlight(ctx, _highlights[h]);
    }

    // Draw region selection rubber band.
    if (_regionSelecting && _regionStart && _regionCurrent) {
        drawSelectionRubberBand(ctx);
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
// Hit testing
// ---------------------------------------------------------------------------

/**
 * Hit-test a canvas pixel point against all interactive overlays.
 * Returns the first interactive overlay that contains the point, or null.
 * @param {number} cx - Canvas pixel x
 * @param {number} cy - Canvas pixel y
 * @returns {Object|null}
 */
function hitTestOverlays(cx, cy) {
    var norm = canvasPixelToNormalized(cx, cy);
    var hitTolerance = 5; // pixels of tolerance for thin strokes

    // Iterate in reverse so topmost (last-drawn) overlays are tested first.
    for (var i = window._overlays.length - 1; i >= 0; i--) {
        var overlay = window._overlays[i];
        if (!overlay.interactive) continue;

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
// Interaction handlers (click, region selection)
// ---------------------------------------------------------------------------

/**
 * Set up OSD MouseTracker for overlay click detection, region selection,
 * and drawing mode gestures.
 */
function setupInteractionHandlers() {
    var viewer = window.vitrineViewer;
    if (!viewer) return;

    new OpenSeadragon.MouseTracker({
        element: viewer.canvas,
        clickHandler: function (event) {
            var pos = event.position;
            var hit = hitTestOverlays(pos.x, pos.y);
            if (hit) {
                _selectedOverlayId = hit.id;
                sendEvent({
                    type: "OverlayClicked",
                    id: hit.id,
                    data: hit.data || null
                });
            } else {
                _selectedOverlayId = null;
            }
        },
        pressHandler: function (event) {
            var isShift = event.originalEvent && event.originalEvent.shiftKey;

            // Shift+drag always starts region selection (even in drawing mode).
            if (isShift) {
                _regionSelecting = true;
                _regionStart = { x: event.position.x, y: event.position.y };
                _regionCurrent = { x: event.position.x, y: event.position.y };
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "auto";
                }
                return;
            }

            // Non-shift press in drawing mode starts a drawing gesture.
            if (_drawingMode) {
                _isDrawing = true;
                _drawStart = { x: event.position.x, y: event.position.y };
                _drawCurrent = { x: event.position.x, y: event.position.y };
                if (window._overlayCanvas) {
                    window._overlayCanvas.style.pointerEvents = "auto";
                }
            }
        },
        moveHandler: function (event) {
            if (_regionSelecting && _regionStart) {
                _regionCurrent = { x: event.position.x, y: event.position.y };
                redrawOverlays();
            } else if (_isDrawing && _drawStart) {
                _drawCurrent = { x: event.position.x, y: event.position.y };
                redrawOverlays();
            }
        },
        releaseHandler: function (event) {
            // Region selection release.
            if (_regionSelecting && _regionStart) {
                var endPos = { x: event.position.x, y: event.position.y };

                var startNorm = canvasPixelToNormalized(_regionStart.x, _regionStart.y);
                var endNorm = canvasPixelToNormalized(endPos.x, endPos.y);

                var minX = Math.min(startNorm.x, endNorm.x);
                var minY = Math.min(startNorm.y, endNorm.y);
                var maxX = Math.max(startNorm.x, endNorm.x);
                var maxY = Math.max(startNorm.y, endNorm.y);

                var selW = maxX - minX;
                var selH = maxY - minY;

                if (selW > 0.001 && selH > 0.001) {
                    sendEvent({
                        type: "RegionSelected",
                        region: {
                            x: minX,
                            y: minY,
                            w: selW,
                            h: selH
                        }
                    });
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
                var drawEnd = { x: event.position.x, y: event.position.y };
                finishDrawing(drawEnd);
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
    var container = document.getElementById("viewer");
    if (container) {
        container.addEventListener("contextmenu", function (event) {
            var rect = container.getBoundingClientRect();
            var cx = event.clientX - rect.left;
            var cy = event.clientY - rect.top;

            // Hit-test against all overlays (not just interactive ones).
            var norm = canvasPixelToNormalized(cx, cy);
            var hitOverlay = null;
            for (var i = window._overlays.length - 1; i >= 0; i--) {
                var overlay = window._overlays[i];
                if (hitTestGeometry(overlay.geometry, norm, cx, cy, 5)) {
                    hitOverlay = overlay;
                    break;
                }
            }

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
                loadImage(commandJson);
                break;

            case "AddOverlay":
                addOverlay(commandJson);
                break;

            case "AddOverlays":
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

            case "SetDrawingMode":
                setDrawingMode(commandJson);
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

    var statusEl = document.getElementById("status");

    // Create the OSD viewer if it does not exist (deferred creation).
    if (!window.vitrineViewer) {
        window.vitrineViewer = OpenSeadragon({
            id: "viewer",
            prefixUrl: "/assets/openseadragon/images/",
            showNavigationControl: true,
            crossOriginPolicy: "Anonymous"
        });
        setupOverlayCanvas();
        attachViewerEventListeners();
    }

    var viewer = window.vitrineViewer;

    switch (source.type) {
        case "Iiif":
            viewer.open(source.info_json_url);
            if (statusEl) statusEl.textContent = "IIIF: loading...";
            break;

        case "LocalDirect":
            viewer.open({
                type: "image",
                url: "/raw/" + encodeURIComponent(
                    source.file_path.split("/").pop().split("\\").pop()
                )
            });
            if (statusEl) statusEl.textContent = "Image: loading...";
            break;

        case "LocalTiled":
            sendEvent({ type: "Error", message: "LocalTiled not yet implemented" });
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
}

/**
 * Add multiple overlays in one batch.
 * @param {Object} command - {overlays: [...]} from the Rust AddOverlays command.
 */
function addOverlays(command) {
    var overlays = command.overlays;
    if (!overlays) return;
    for (var i = 0; i < overlays.length; i++) {
        window._overlays.push(overlays[i]);
    }
    redrawOverlays();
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

    var container = document.getElementById("viewer");
    if (container) {
        container.style.cursor = _drawingMode ? "crosshair" : "default";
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
    sendEvent({ type: "OverlayDeleted", id: id });
    return true;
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
// Bootstrap
// ---------------------------------------------------------------------------

// Expose handleCommand globally for wry's evaluate_script.
window.handleCommand = handleCommand;

// Send Ready event on page load.
if (document.readyState === "complete" || document.readyState === "interactive") {
    sendEvent({ type: "Ready" });
} else {
    document.addEventListener("DOMContentLoaded", function () {
        sendEvent({ type: "Ready" });
    });
}

console.log("Bridge loaded, IPC ready");
