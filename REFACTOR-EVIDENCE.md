# REFACTOR-EVIDENCE.md — Session 22

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (new `TableColumnState` struct,
`SetColumnVisibility` command variant, `TableColumnsChanged` event variant),
`assets/bridge.js` (new `emitTableColumnsChanged` function, `onCellValueChanged`,
`onSelectionChanged`, `onColumnVisible`, `onColumnResized` callbacks,
`SetColumnVisibility` command handler), `assets/viewer.css` (AG Grid theme
overrides), `crates/vitrine/examples/basic_viewer.rs` (editable column,
multi-select, toggle column button, event logging).

**Design Process Checklist (Part III):**

- **What complexity does each new function hide?**
  - `emitTableColumnsChanged` (JS): Reads AG Grid's `getColumnState()` internal
    format (array of column state objects with colId, hide, width, sort, etc.),
    maps it to Vitrine's `TableColumnState` (column_id, visible, width), and
    sends a `TableColumnsChanged` event. Callers (onColumnVisible, onColumnResized)
    call one function without knowing AG Grid's state format.
  - `SetColumnVisibility` handler: 3-line handler delegates to
    `_gridApi.setColumnsVisible()`. AG Grid's `onColumnVisible` callback fires
    automatically, which calls `emitTableColumnsChanged` — no conjoined-method
    anti-pattern.
  - `onCellValueChanged` callback: Compares old/new values, extracts `_rowId`
    and field name from AG Grid's event object, sends `TableCellEdited`.
  - `onSelectionChanged` callback: Reads selected rows via `getSelectedRows()`,
    extracts `_rowId` from each, sends `TableSelectionChanged`.
  - `onColumnResized` callback: Filters on `event.finished` to avoid emitting
    during drag. Only sends one event per resize operation.

- **Can any module be deepened?** No. The new Rust types are vocabulary types
  in `vitrine-types` (shallow by design, ADR-001). The JS handlers each do one
  thing and hide AG Grid internals behind Vitrine's event format.

- **Red Flags checked:**
  - RF1 (Shallow Module): All new code adds genuine behavior — not shallow wrappers.
  - RF2 (Information Leakage): AG Grid internals (`getColumnState`, `setColumnsVisible`,
    `getSelectedRows`) contained in bridge.js only. Rust types use Vitrine's own
    vocabulary (`column_id`, not `colId`; `visible`, not `!hide`).
  - RF5 (Pass-Through Method): No pass-through methods. `emitTableColumnsChanged`
    transforms data before sending.
  - RF6 (Repetition): `emitTableColumnsChanged` is called from two places
    (onColumnVisible, onColumnResized) — eliminates what would otherwise be
    duplicated column-state-reading logic.
  - RF11 (Vague Name): No vague names. All names specific.
  - RF12 (Hard to Describe): All functions describable without "and".

**Finding:** No Red Flags. No structural changes needed.

## Pass 2 — ARC names (surface)

**Names reviewed:** TableColumnState, column_id, visible, width,
SetColumnVisibility, TableColumnsChanged, emitTableColumnsChanged,
onCellValueChanged, onSelectionChanged, onColumnVisible, onColumnResized,
language_column_visible, ToggleLanguageColumn.

**Misunderstanding test:**
- `TableColumnState` — could "state" be confused with "stateful component"? No,
  in context of `TableColumnsChanged { columns: Vec<TableColumnState> }` it is
  clearly a snapshot of column properties. Matches Vitrine pattern (data struct
  inside an event).
- `emitTableColumnsChanged` — "emit" + event name. Could be confused with
  defining the event? No, "emit" consistently means "send" in this codebase
  (sendEvent is the underlying call). Follows JS event-emitter convention.
- `language_column_visible` — boolean, affirmative name. Clear in context of
  the example app's toggle button.

**Banned words check:** No banned words found. "handle" appears in existing
function names (handleLoadTable convention) but not in new code.

**Scope-proportionality:** Field names (column_id, visible, width) are short,
appropriate for struct scope. Function names (emitTableColumnsChanged) are
descriptive, appropriate for module scope.

**Finding:** No naming changes needed. All names pass misunderstanding test.

## Pass 3 — ARC expression (surface)

**Comments audited:**
- No comments in new code restate what the code does.
- Doc comments on `TableColumnState`, `SetColumnVisibility`, `TableColumnsChanged`
  describe contracts (what the type represents, when the event is emitted) not
  implementation details.
- JSDoc on `emitTableColumnsChanged` describes what it does and when it's called.

**Guard clauses:**
- `emitTableColumnsChanged`: `if (!_gridApi) return;` — early return at top, correct.
- `onColumnResized`: `if (event.finished)` — guard ensures only final resize
  emits an event. AG Grid fires many events during column drag.
- `onCellValueChanged`: `if (event.oldValue !== event.newValue)` — guard avoids
  spurious events when a cell edit is committed without changes.

**Control flow:**
- No nested conditions that could be flattened.
- No complex boolean expressions requiring named explaining variables.
- Each callback function does one thing at one level of abstraction.

**Finding:** No expression changes needed.
