# REFACTOR-EVIDENCE.md — Session 19

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (OverlayResized variant),
`assets/bridge.js` (resize handles, move interaction, cursor feedback,
interaction priority system).

**Design Process Checklist (Part III):**

- **What complexity does the resize/move system hide?** The entire drag
  interaction state machine (handle detection, resize geometry computation,
  move clamping, minimum size enforcement, cursor management) is hidden
  inside `bridge.js`. The host app receives a single `OverlayResized`
  event with the final normalized geometry — it never touches canvas
  pixel coordinates, handle positions, or drag state.
- **Is each module deeper after this change?** `bridge.js` gained
  substantial hidden complexity (8-handle hit testing, resize/move state
  machines, priority-based interaction dispatch, cursor feedback) behind
  the existing IPC event channel. The `vitrine-types` addition is a
  single vocabulary entry (new variant on existing deep enum) — shallow
  by design, justified by ADR-001.
- **Were alternatives considered?** Two approaches: (A) handles as
  separate DOM elements positioned with CSS transforms, (B) handles
  drawn on the overlay canvas and hit-tested in JavaScript. Chose (B)
  because it avoids DOM manipulation overhead, keeps all overlay
  rendering in one canvas pass, and handles zoom/pan coordinate
  conversion automatically through the existing pipeline.
- **Any Red Flags?** Checked all 13. No violations:
  - RF1 (Shallow Module): No new modules created. `findOverlayById` is a
    utility that saves repeated loop-and-match patterns across 6 call
    sites (resize, move, click, release handlers). Not shallow — it
    extracts a real pattern.
  - RF2 (Information Leakage): The resize handle geometry (8x8px squares,
    3px hit padding) is an internal detail of `bridge.js`. The Rust side
    never learns about handles — it only sees final geometry.
  - RF7 (Hard to Describe): Every new function does one thing:
    `applyResize` computes new geometry, `clampRegionToBounds` clamps,
    `minimumOverlaySize` converts pixel threshold, `hitTestResizeHandles`
    tests handle positions, `getResizeHandles` computes handle geometry,
    `cursorForPosition` determines cursor, `drawResizeHandles` draws,
    `drawSelectionBorder` draws non-Rect selection indicator.
  - RF9 (Temporal Decomposition): The press→move→release cycle is
    event-driven, not caller-sequenced. Each handler stands alone.
  - RF13 (Conjoined Methods): No functions require a specific call order.

**Changes made:** None. Structure is clean.

## Pass 2 — ARC names (surface)

**Examined:** All new names in Rust types and JavaScript functions/variables.

**Misunderstanding test results:**

| Name | Could someone misunderstand this? | Verdict |
|---|---|---|
| `OverlayResized` | Clear: overlay geometry changed by user interaction. Covers both resize and move per task spec. | Pass |
| `_isResizing` | Clear: boolean flag for active resize drag | Pass |
| `_resizeHandle` | Clear: which handle ("nw", "se", etc.) is being dragged | Pass |
| `_resizeOriginalRegion` | Clear: snapshot of geometry before resize started | Pass |
| `_isMoving` | Clear: boolean flag for active move drag | Pass |
| `_moveStartNorm` | Clear: normalized position where move drag began | Pass |
| `_moveOriginalRegion` | Clear: snapshot of geometry before move started | Pass |
| `HANDLE_SIZE` | Clear: size of resize handle squares in CSS pixels | Pass |
| `getResizeHandles` | Clear: returns the 8 handle rectangles for a region | Pass |
| `drawResizeHandles` | Clear: draws the 8 handles on canvas | Pass |
| `drawSelectionBorder` | Clear: draws dashed border for non-Rect selection | Pass |
| `hitTestResizeHandles` | Clear: tests mouse against handle positions | Pass |
| `findOverlayById` | Clear: lookup overlay by id in _overlays array | Pass |
| `minimumOverlaySize` | Clear: returns minimum dimensions in normalized coords | Pass |
| `clampRegionToBounds` | Clear: constrains region to 0.0-1.0 coordinate space | Pass |
| `applyResize` | Clear: computes new region from handle drag position | Pass |
| `sendOverlayResizedEvent` | Clear: sends the OverlayResized IPC event | Pass |
| `setViewerCursor` | Clear: sets CSS cursor on OSD container | Pass |
| `cursorForPosition` | Clear: determines cursor style for a canvas position | Pass |

**Banned words check:** No occurrences of data, info, manager, handler,
process, item, do, perform, or execute in new names.

**Scope-proportionality:** Short-lived locals (h, r, dx, dy, pos) are
appropriately brief. Module-level state vars are descriptively named.

## Pass 3 — ARC expression (surface)

**Examined:** All new code in `bridge.js` and `lib.rs`.

**Comments:**
- No comments restate code. Existing JSDoc describes contracts and
  parameters.
- Decision comments present: "Hit area padded by 3px for easier
  grabbing" rationale is implicit in the `padding = 3` value and
  JSDoc; no additional comment needed since the constant name and
  usage make the intent clear.
- The interaction priority order is documented in the `setupInteractionHandlers`
  JSDoc with the explicit priority list.

**Guard clauses:**
- `applyResize` uses a switch statement with direct returns — each case
  is independent and at the same indentation level.
- `pressHandler` uses early returns for each priority level, keeping the
  happy path at low indentation.
- `moveHandler` uses early returns for each active state.

**One function, one thing:**
- Each function does exactly one thing at one level of abstraction.
- `applyResize` only computes geometry — it does not draw or send events.
- `sendOverlayResizedEvent` only sends the event — it does not modify state.
- Handlers dispatch to functions rather than inlining logic.

**Changes made:** None. Expression is clean.
