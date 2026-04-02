# REFACTOR-EVIDENCE.md — Session 18

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (new ViewerCommand/ViewerEvent
variants), `assets/bridge.js` (controls panel functions), `assets/viewer.html`
(panel structure), `assets/viewer.css` (panel styles),
`crates/vitrine/examples/basic_viewer.rs` (ToggleControls).

**Design Process Checklist (Part III):**

- **What complexity does the controls panel hide?** The entire CSS filter
  preview system (brightness mapping formula, display mode state machine,
  crop selection flow) is hidden behind the IPC boundary. The host app
  sends `SetControlsVisible` and receives `PreprocessingApplied` with
  values — it never touches CSS, DOM, or slider state.
- **Is each module deeper after this change?** `bridge.js` gained
  significant hidden complexity (slider→CSS mapping, mode switching
  logic, crop state machine) behind two new command handlers. The
  `vitrine-types` additions are vocabulary entries (new variants on
  existing deep enums) — shallow by design, justified by ADR-001.
- **Any Red Flags?** Checked all 13. No violations:
  - RF1 (Shallow Module): No new modules created. New JS functions are
    implementation details called internally.
  - RF2 (Information Leakage): CSS brightness formula (−50..50 → 0.5..1.5)
    documented in `applyCssFilters` JSDoc. Host app needs this mapping to
    replicate accurately — this is a documented contract, not a leak.
  - RF7 (Hard to Describe): Every function does one thing: `applyCssFilters`
    applies, `removeCssFilters` removes, `onSliderChange` reacts to slider
    input. No "and" in any function name.
  - RF9 (Temporal Decomposition): Crop flow (start → select → confirm) is
    driven by user actions and events, not by a caller sequence. Each
    function stands alone and can be called independently.

**Changes made:** None. Structure is clean as-is.

## Pass 2 — ARC names (surface)

**Examined:** All new names in Rust types and JavaScript functions.

**Misunderstanding test results:**

| Name | Could someone misunderstand this? | Verdict |
|---|---|---|
| `PreprocessingApplied` | "preprocessing" + "applied" clearly means the user confirmed slider adjustments | Pass |
| `PreprocessingReset` | Clear: all preprocessing values returned to defaults | Pass |
| `CropRequested` | Clear: user wants to crop (not "crop completed") | Pass |
| `RevertRequested` | Clear: user wants the original back | Pass |
| `DisplayModeChanged` | Clear: the display mode radio changed | Pass |
| `ControlsPanelToggled` | Could be confused with SetControlsVisible — but matches MetadataPanelToggled pattern (user toggled) vs Set (programmatic). Consistent. | Pass |
| `SetControlsVisible` | Matches `SetMetadataVisible` — command pattern | Pass |
| `SetPreprocessingValues` | Clear: set slider positions programmatically | Pass |
| `applyCssFilters` | Clear: applies CSS filters to DOM | Pass |
| `removeCssFilters` | Clear: removes CSS filters | Pass |
| `onSliderChange` | Clear: callback for slider input events | Pass |
| `handleDisplayModeChange` | Clear: handles radio button change | Pass |
| `onCropRegionSelected` | Clear: callback when a crop region is selected | Pass |
| `setPreprocessingValues` | JS version of the command handler | Pass |
| `_binarizedActive` | Clear: flag for whether binarized image is showing | Pass |
| `_cropMode` | Clear: whether we're waiting for a crop selection | Pass |
| `_pendingCropRegion` | Clear: the selected region awaiting confirmation | Pass |
| `_applyPending` | Clear: Apply clicked, waiting for host response | Pass |

**Banned words check:** No "data", "info", "handle", "process", "manager" in
new names (except `handleDisplayModeChange` which follows the existing
`handleCommand` pattern in bridge.js).

**Changes made:** None. All names pass.

## Pass 3 — ARC expression (surface)

**Examined:** All new code in bridge.js, viewer.html, viewer.css, lib.rs.

**Comments audit:**
- `applyCssFilters` has a decision comment documenting the brightness mapping
  formula — this is a non-obvious mapping that the host app must replicate.
  Appropriate decision comment.
- CSS rotation comment documents the known risk of OSD coordinate interaction.
  Appropriate warning comment.
- No comments that restate code. Each JSDoc describes what the function does,
  not how.

**Guard clauses:**
- `applyCssFilters`: guard clause `if (!container) return;` at top
- `removeCssFilters`: guard clause `if (!container) return;` at top
- `setControlsVisible`: No guard needed (DOM queries are safe on null)
- `onCropRegionSelected`: No deep nesting

**One function, one thing:**
- `applyCssFilters`: applies CSS filters (one thing)
- `removeCssFilters`: removes CSS filters (one thing)
- `onSliderChange`: decides whether to switch display mode (one thing)
- `handleDisplayModeChange`: applies the selected display mode (one thing)
- `startCropMode` / `onCropRegionSelected` / `confirmCrop` / `cancelCrop` /
  `exitCropMode`: each handles one step of the crop state machine

**Changes made:** None. Expression is clean.
