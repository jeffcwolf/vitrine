# REFACTOR-EVIDENCE.md — Session 12

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (LoadIiifManifest command
variant, ManifestLoaded event variant), `assets/bridge.js` (loadIiifManifest,
parseIiifManifest, detectIiifVersion, extractIiifLabel, canvasToImageSetEntry,
extractServiceUrlV3, extractServiceUrlV2, extractThumbnailUrl, handleCommand
dispatch), `crates/vitrine/examples/basic_viewer.rs` (manifest URL input,
LoadManifest message, load_manifest method).

**Design Process Checklist (Part III):**

- **What complexity does `loadIiifManifest` hide?** HTTP fetch of a remote
  manifest, version detection (v2.1 vs v3.0), canvas extraction from different
  manifest structures, label extraction from language maps, image service URL
  extraction from deeply nested objects, thumbnail URL extraction with multiple
  fallback strategies, ManifestLoaded event emission, and delegation to the
  existing loadImageSet pipeline. Callers see one function call. Deep function.

- **What complexity does `parseIiifManifest` hide?** Version-specific canvas
  extraction, per-canvas service URL resolution, thumbnail extraction, and
  error handling for manifests with no valid canvases. Returns a simple
  {label, entries} object. Deep function.

- **What complexity does `detectIiifVersion` hide?** @context field parsing
  including arrays (v3.0 uses array contexts) and string comparison against
  both v2 and v3 URI prefixes. Callers get 2, 3, or null.

- **What complexity does `extractIiifLabel` hide?** Four distinct label
  formats: plain string, v3.0 language map with preferred-language selection,
  v2.1 @value object, and v2.1 array of @value objects. Callers get a string.

- **LoadIiifManifest/ManifestLoaded depth:** These are data variants on
  existing enums (ViewerCommand, ViewerEvent). They carry enough fields
  to fulfill their contract without leaking internal parsing details.
  The manifest parsing happens entirely in bridge.js — Rust types only
  carry the URL in and metadata out.

**Red Flags checked:**
1. Information leakage — None. The manifest JSON structure never appears in Rust types.
2. Temporal decomposition — None. Parsing is a single atomic operation.
3. Overexposure — None. Only manifest_url and initial_canvas_id exposed to Rust.
4. Hard to name — No naming difficulties encountered.
5. Hard to describe — Every function does one thing.
6. Nonobvious code — Version detection via @context is non-obvious but explained in JSDoc.

**No violations found.**

## Pass 2 — ARC names (surface)

**Names reviewed:**
- `LoadIiifManifest` — IIIF is the standard abbreviation, Manifest is the
  domain term. Passes misunderstanding test.
- `ManifestLoaded` — follows established pattern (ImageLoaded, PdfLoaded,
  ImageSetLoaded). Passes.
- `manifest_url` — specific, distinguishes from info_json_url. Passes.
- `initial_canvas_id` — mirrors initial_id from LoadImageSet. Passes.
- `canvas_count` — clear meaning. Passes.
- `loadIiifManifest` — JS naming convention, matches the command name. Passes.
- `parseIiifManifest` — "parse" is the correct verb for structured data extraction.
- `detectIiifVersion` — "detect" not "get" because it's heuristic (pattern matching).
- `extractIiifLabel` — "extract" because it pulls a value from a complex structure.
- `canvasToImageSetEntry` — conversion function naming pattern. Passes.
- `extractServiceUrlV3/V2` — version suffix eliminates ambiguity. Passes.
- `extractThumbnailUrl` — same pattern. Passes.
- `load_manifest` (Rust) — follows existing load_image_set pattern. Passes.
- `ManifestUrlChanged` (Rust) — follows ImagePathChanged pattern. Passes.

**No banned words. No placeholder names. All pass misunderstanding test.**

## Pass 3 — ARC expression (surface)

- All JSDoc comments describe contracts (what the function does, parameters,
  return values), not restating code.
- Rust doc comments on LoadIiifManifest explain the full lifecycle: fetch,
  parse, feed into LoadImageSet, ManifestLoaded before ImageSetLoaded.
- Guard clauses used throughout: early returns on missing manifest_url,
  empty canvases, no image service.
- No nested conditionals deeper than 2 levels.
- Each function does one thing at one level of abstraction.
- Decision comment added on version detection heuristic (@context matching).

**No violations found.**
