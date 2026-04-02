# REFACTOR-EVIDENCE.md — Session 20

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (4 new IPC variants),
`assets/bridge.js` (region list, segmentation buttons, navigation),
`assets/viewer.html` (new DOM structure), `assets/viewer.css` (new styles),
`crates/vitrine/examples/basic_viewer.rs` (event handling).

**Design Process Checklist (Part III):**

- **What complexity does each new function hide?**
  - `rebuildRegionList`: DOM construction from overlay state, filtering by
    group, selected-state tracking, delete button wiring. Callers just call
    it after any overlay mutation.
  - `selectAndNavigateToOverlay`: combines selection, viewport navigation
    (with 20% padding calculation and coordinate conversion), and highlight
    flash. Callers provide only an overlay id.
  - `clearAllSegmentationRegions`: backward iteration over array for safe
    splice, selection cleanup, event dispatch. Callers click one button.
  - `handleExtractionComplete`: loading state reset, result message display
    with auto-hide timer. Called from one place in the command handler.

- **Is each module deeper after this change?** `bridge.js` gained the
  segmentation workflow (region list, 3 action buttons, extraction result
  display, auto-segment loading state) behind the existing IPC protocol.
  The `vitrine-types` additions are vocabulary entries on existing deep
  enums — shallow by design, justified by ADR-001.

- **Any Red Flags?** Checked all 13. No violations:
  - RF1 (Shallow Module): No new modules. Functions add genuine behavior.
  - RF2 (Information Leakage): Group names "segmentation" and "auto-segment"
    are shared between host and viewer — this is the IPC contract, not leakage.
  - RF5 (Vague Name): No `Manager`, `Handler`, `Data` names.
  - RF7 (Hard to Describe): `selectAndNavigateToOverlay` contains "and" but
    this is deliberate coordination — splitting would require callers to
    perform a 3-step sequence. This is the Ousterhout principle: encapsulate
    the sequence.
  - RF8 (Pass-through): No pass-through methods.

## Pass 2 — ARC names (surface)

**Examined:** All 20 new names across Rust and JavaScript.

**Misunderstanding test applied:**

| Name | Could it be misunderstood? | Verdict |
|---|---|---|
| `AutoSegmentRequested` | No — clear that the user requested auto-segmentation | Pass |
| `ExtractFeaturesRequested` | No — clear that the user requested extraction | Pass |
| `AllRegionsCleared` | Could mean "all overlays" — but doc comment specifies segmentation groups only | Pass (doc clarifies) |
| `ExtractionComplete` | No — clear completion notification | Pass |
| `isSegmentationOverlay` | No — predicate, group-based filter | Pass |
| `getSegmentationOverlays` | "get" is acceptable for a filter/collect | Pass |
| `rebuildRegionList` | "rebuild" clearly means full reconstruction | Pass |
| `createRegionListItem` | Concrete — creates one DOM element | Pass |
| `updateRegionCountBadge` | Concrete — updates the count text | Pass |
| `selectAndNavigateToOverlay` | "and" is intentional coordination | Pass |
| `clearAllSegmentationRegions` | Scope is clear from "segmentation" qualifier | Pass |
| `setupSegmentationControls` | Follows `setupControlsPanel` pattern | Pass |
| `handleExtractionComplete` | Follows command-handler naming pattern | Pass |
| `resetAutoSegmentButton` | Concrete — resets one button | Pass |
| `_autoSegmentPending` | Boolean reads as assertion | Pass |
| `_extractPending` | Boolean reads as assertion | Pass |
| `simulate_auto_segment` | Example-only, clear simulation intent | Pass |
| `simulate_extract_features` | Example-only, clear simulation intent | Pass |
| `region-list`, `region-item` | CSS class names — concrete | Pass |
| `region-count-badge` | Concrete — describes what it shows | Pass |

**Banned words check:** No uses of `data`, `info`, `process`, `handle` (except
in established command-handler pattern), `check`, `manager`, `utils`, `helper`.

## Pass 3 — ARC expression (surface)

**Examined:** All new code in bridge.js, lib.rs, basic_viewer.rs.

- **Comments that restate code:** None found. All JSDoc comments describe
  purpose, not mechanics.
- **Decision comments:** Present where needed:
  - "Reset loading state when auto-segment results arrive" in `addOverlays`
  - "Auto-hide after 5 seconds" in `handleExtractionComplete`
  - "Brief highlight flash on the selected region" in `selectAndNavigateToOverlay`
- **Guard clauses:** Used throughout:
  - `if (!overlay || !overlay.geometry || overlay.geometry.type !== "Rect") return false;`
  - `if (!listEl) return;`
  - `let Some(mgr) = &self.manager else { return };`
- **Nesting depth:** Maximum 2 levels in any new function.
- **One function, one thing:** Every new function performs a single
  cohesive operation. `selectAndNavigateToOverlay` performs coordinated
  selection+navigation+highlight, which is one user-visible action.
- **Explaining variables:** `paddedRegion` in `selectAndNavigateToOverlay`
  makes the 20% padding calculation readable.
