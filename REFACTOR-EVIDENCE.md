# REFACTOR-EVIDENCE.md — Session 13

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (ImageSetEntry, LoadImageSet,
SelectImage, ImageSetLoaded, ImageSelected), `crates/vitrine-server/src/lib.rs`
(serve_thumbnail, ThumbQuery, /thumb/ route), `assets/bridge.js` (loadImageSet,
selectImageById, selectImageByIndex, createThumbItem, thumbnailUrlForEntry,
updateActiveThumb, loadImageSetEntry, setupImageSetKeyboardNavigation),
`assets/viewer.html` (thumb-sidebar layout), `assets/viewer.css` (sidebar styles).

**Design Process Checklist (Part III):**

- **What complexity does `serve_thumbnail` hide?** Image decoding via the
  `image` crate, aspect-ratio-preserving resize to a target height, JPEG
  encoding at quality 80, and blocking-thread management via `spawn_blocking`.
  Callers (bridge.js) see only `GET /thumb/{filename}?h=N`. Deep handler.

- **What complexity does `loadImageSet` hide?** Initial-index resolution from
  `initial_id`, sidebar DOM construction with thumbnail images, entry loading
  via the existing `loadImage` path, active-thumbnail highlight management,
  and `ImageSetLoaded` event emission. The handleCommand dispatch sees a
  single function call. Deep function.

- **ImageSetEntry depth:** Wraps `ImageSource` with set-specific metadata
  (id, label, thumbnail_url). It carries domain semantics — the id enables
  round-trip to the app's domain model, thumbnail_url enables Session 12
  IIIF manifest thumbnails. Justified.

- **ThumbQuery:** One-field struct wrapping `Option<u32>`. Shallow, but
  required by axum's `Query` extractor. Acceptable framework boilerplate.

- **Does any public function leak internal types?** No. `ImageSetEntry` is
  pub, but it uses only pub types (`ImageSource`, `String`, `Option`).
  `serve_thumbnail`, `ThumbQuery`, and all JS functions are internal.

- **Does every function do one thing?** Yes. `selectImageByIndex` selects;
  `updateActiveThumb` highlights; `thumbnailUrlForEntry` computes a URL;
  `createThumbItem` builds DOM. No "and" needed.

**Red Flags checked:** All 13.

**Finding — Repetition (pre-existing, not new to Session 13):**
The path-traversal guard + path-resolve pattern is repeated in `serve_raw_file`,
`serve_thumbnail`, `serve_pdf_info`, and `serve_pdf_page`. A
`resolve_image_path()` helper would eliminate 4 copies of:
```rust
if contains_path_traversal(&filename) {
    return (StatusCode::BAD_REQUEST, "invalid filename").into_response();
}
let file_path = state.image_directory.join(&filename);
```
Deferred to a future refactoring session — touching all handlers is out of
scope for Session 13.

**Changes:** None required for Session 13 scope.

## Pass 2 — ARC names (surface)

**Examined:** Every new name introduced in Session 13.

**Misunderstanding test:**

- `ImageSetEntry` — "entry in an image set." Could not mean anything else.
  The word "entry" is a standard collection term. Pass.
- `LoadImageSet` — command to "load an image set." Clear action + noun. Pass.
- `SelectImage` — command to "select an image." Clear. Pass.
- `ImageSetLoaded` — event: "the image set has been loaded." Past-tense
  event pattern consistent with existing `ImageLoaded`, `PdfLoaded`. Pass.
- `ImageSelected` — event: "an image was selected." Consistent pattern. Pass.
- `thumbnail_url` — URL for a thumbnail. Clear. Pass.
- `initial_id` — the id of the initially displayed image. Clear. Pass.
- `serve_thumbnail` — serves a thumbnail. Consistent with `serve_raw_file`,
  `serve_pdf_page`. Pass.
- `ThumbQuery` — query parameters for the thumbnail endpoint. "Thumb" is
  an established abbreviation (used in URL `/thumb/`). Pass.
- `DEFAULT_THUMB_HEIGHT` — default height for thumbnails. Clear constant. Pass.
- `THUMB_JPEG_QUALITY` — JPEG quality for thumbnails. Clear constant. Pass.
- `_imageSet` (JS) — module-level state following existing `_pdfDoc` etc.
  convention. Pass.
- `_imageSetActiveIndex` (JS) — index of the active image in the set. Pass.
- `loadImageSet` (JS) — matches Rust `LoadImageSet` command name. Pass.
- `selectImageById` (JS) — clear: select by id. Pass.
- `selectImageByIndex` (JS) — clear: select by index. Pass.
- `createThumbItem` (JS) — creates a thumbnail sidebar item element. Pass.
- `thumbnailUrlForEntry` (JS) — computes thumbnail URL for an entry. Pass.
- `updateActiveThumb` (JS) — updates the active thumbnail highlight. Pass.
- `loadImageSetEntry` (JS) — loads an image set entry. Pass.
- `setupImageSetKeyboardNavigation` (JS) — consistent with existing
  `setupPdfKeyboardNavigation`. Pass.

**Banned words check:** No use of "data", "info", "item", "thing",
"process", "handle" as standalone names. "item" appears in CSS class
`thumb-item` which is a standard DOM naming pattern, not a variable name.

**Scope proportionality:** All names are proportional to their scope.
Constants are SCREAMING_CASE. Module-level JS state uses underscore prefix.

**Changes:**
- Renamed `ThumbQuery::h` → `ThumbQuery::height` with `#[serde(rename = "h")]`
  to keep the URL parameter short while making the Rust field readable.

## Pass 3 — ARC expression (surface)

**Examined:** All new Rust code, JS functions, HTML, and CSS.

**Guard clauses:**
- `serve_thumbnail`: path traversal → 400 (early return). Good.
- `loadImageSet`: empty images → Error event (early return). Good.
- `selectImageById`: no set → Error event (early return). Good.
- `selectImageByIndex`: out of bounds or same index → silent return. Good.
- `loadImageSetEntry`: null set or out of bounds → silent return. Good.

**Comments audit:**
- No comments restating code found.
- Decision comments present: "Clear overlays from previous image" in
  `loadImageSetEntry`, "Direct LoadImage clears any active image set" in
  handleCommand, "Only active in image mode to avoid conflict with PDF
  arrow key navigation" in keyboard handler.
- All section separators follow existing bridge.js convention.

**Nesting:** Maximum nesting depth is 2 (loop inside function). No deeply
nested code in any new function.

**One function, one thing:** Verified. `loadImageSet` could be argued to do
multiple things (store set, render sidebar, load image, emit event), but
these are sequential steps of a single coherent action. Splitting would
create temporal coupling. Acceptable.

**Changes:**
- Removed 3 restating comments in `loadImageSet` (lines 1749, 1760, 1770)
  and replaced one with a decision comment explaining default-then-override.
- Added decision comment on `selectImageByIndex` re-select guard (line 1882).
- Added decision comment on `DEFAULT_THUMB_HEIGHT = 120` explaining the
  relationship to CSS `max-height: 100px` (retina overshoot).
- Added decision comment on `FilterType::Triangle` choice (quality/speed
  tradeoff for thumbnail-sized images).
