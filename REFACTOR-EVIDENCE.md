# REFACTOR-EVIDENCE.md — Session 21

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (new `ColumnType`, `TableColumn`,
`TableRow`, `TableConfig` types; `LoadTable`, `UpdateTableData`, `SetTableSelection`
command variants; 7 new `ViewerEvent` variants), `crates/vitrine-server/src/lib.rs`
(`AG_GRID_JS` constant, `lookup_embedded_asset` match arm), `assets/bridge.js`
(new `switchToTableMode`, `handleLoadTable`, `handleUpdateTableData`,
`handleSetTableSelection`, `agGridFilterForColumnType` functions),
`assets/viewer.html` (table-container div, AG Grid script tag).

**Design Process Checklist (Part III):**

- **What complexity does each new module/function hide?**
  - `handleLoadTable` (JS): AG Grid `createGrid` API, column-def mapping from
    Vitrine types to AG Grid format, row-data transformation with `_rowId` prefix,
    event wiring (click, double-click, sort, filter), grid lifecycle management.
    Callers send a single `LoadTable` JSON command.
  - `handleUpdateTableData` (JS): row-data transformation and `setGridOption` call.
    Callers send a `UpdateTableData` JSON command.
  - `handleSetTableSelection` (JS): node iteration and selection state management.
    Callers send row IDs without knowing AG Grid's node model.
  - `switchToTableMode` (JS): container visibility toggling, PDF/OSD cleanup.
    Follows existing pattern — callers call one function.
  - `agGridFilterForColumnType` (JS): mapping from Vitrine ColumnType enum to
    AG Grid filter identifiers. Hides AG Grid filter naming convention.

- **Can any module be deepened?** No. The Rust types are vocabulary types in
  `vitrine-types` (shallow by design, ADR-001). The JS handlers each do one
  substantive thing.

- **Does any function do more than one thing?** No. `handleLoadTable` coordinates
  grid creation (mapping + creation + event wiring), but these are not separable
  — they share the `gridOptions` object and must execute atomically.

- **Any pass-through methods?** No.

- **Any temporal decomposition?** No.

**Red Flags checked (all 13):** No violations found.
- RF1 (Shallow Module): Vocabulary types are shallow by design (ADR-001).
  JS handlers hide genuine AG Grid complexity.
- RF2 (Information Leakage): AG Grid internals (`_rowId`, `agGrid.createGrid`,
  `getColumnState`) are contained in bridge.js only.
- RF7 (Special-General Mixture): `agGridFilterForColumnType` is a pure mapping
  function with no special-case logic.
- RF11 (Vague Name): No Manager/Handler/Processor names. `handleLoadTable`
  follows the existing codebase `handle*` convention for command dispatch.
- RF12 (Hard to Describe): Every function describable in one sentence without "and".

## Pass 2 — ARC names (surface)

**Names reviewed (19 new names):**

| Name | Misunderstanding test | Verdict |
|---|---|---|
| `ColumnType` | Could be confused with data type? No — `column_type` field on `TableColumn` anchors context | Pass |
| `TableColumn` | Unambiguous — a column definition for a table | Pass |
| `TableRow` | Unambiguous — a data row for a table | Pass |
| `TableConfig` | Unambiguous — configuration for table display | Pass |
| `LoadTable` | Could mean "load from table"? No — follows `LoadImage`/`LoadPdf` pattern (load content into viewer) | Pass |
| `UpdateTableData` | Clear — replaces row data | Pass |
| `SetTableSelection` | Clear — programmatically sets selection | Pass |
| `TableReady` | Follows `Ready` pattern — table is rendered | Pass |
| `TableRowClicked` | Clear event name | Pass |
| `TableRowDoubleClicked` | Clear event name | Pass |
| `TableCellEdited` | Clear event name | Pass |
| `TableSelectionChanged` | Clear event name | Pass |
| `TableSortChanged` | Clear event name | Pass |
| `TableFilterChanged` | Clear event name | Pass |
| `_gridApi` | Follows `_pdfDoc` convention for module-level state | Pass |
| `_tableConfig` | Follows `_pdfFilename` convention | Pass |
| `switchToTableMode` | Follows `switchToImageMode`/`switchToPdfMode` pattern | Pass |
| `handleLoadTable` | Follows `handleExtractionComplete` pattern | Pass |
| `agGridFilterForColumnType` | Describes the mapping precisely | Pass |

**Banned words check:** No occurrences of `get`, `process`, `handle` (except in
existing convention `handle*` for command dispatch), `check`, `data` (except in
`UpdateTableData` where it specifically means "replace the data"), `info`, `item`, `flag`.

**Scope-proportionality:** All wide-scope names are multi-word and precise.
Module-private `_gridApi` uses short name appropriate for file-level scope.

## Pass 3 — ARC expression (surface)

**Comments audited:**
- No comments that restate code in new JS functions.
- JSDoc comments on all new functions describe contract (what the function does),
  not implementation (how it does it).
- Inline comment in `handleLoadTable` for `_rowId` field prefix is a decision
  comment (why this convention exists) — retained.

**Guard clauses:**
- `handleUpdateTableData`: guard clause returns early if `!_gridApi`.
- `handleSetTableSelection`: guard clause returns early if `!_gridApi`.
- `handleLoadTable`: no guard needed — always creates new grid.

**One function, one thing:**
- `agGridFilterForColumnType`: pure mapping, one thing.
- `handleLoadTable`: grid creation (single cohesive operation).
- `handleUpdateTableData`: row data replacement.
- `handleSetTableSelection`: selection state update.

**Complex boolean conditions:** None in new code.

**No changes made during refactor.** Code as written passes all three passes.
