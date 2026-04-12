READ livery/CLAUDE-base.md
READ CLAUDE.md
READ SPEC.md
READ ARCHITECTURE.md
READ SESSIONS.md (last 2 entries — Sessions 19, 20)
READ crates/vitrine-types/src/lib.rs (ViewerCommand, ViewerEvent enums, test patterns)
READ crates/vitrine-server/src/lib.rs (lookup_embedded_asset, embedded assets, test patterns)
READ assets/viewer.html (full — container structure, script tags)
READ assets/bridge.js (state vars, handleCommand switch, switchToImageMode, switchToPdfMode, sendEvent)
READ crates/vitrine/examples/basic_viewer.rs (Message enum, update, view, helper methods)
DECISION Session 21 — table rendering mode via AG Grid Community v35.2.1
DECISION New types: ColumnType (enum), TableColumn (struct), TableRow (struct), TableConfig (struct)
DECISION New commands: LoadTable, UpdateTableData, SetTableSelection
DECISION New events: TableReady, TableRowClicked, TableRowDoubleClicked, TableCellEdited, TableSelectionChanged, TableSortChanged, TableFilterChanged
DECISION AG Grid embedded as include_str! in vitrine-server, served at ag-grid/ag-grid-community.min.js
DECISION bridge.js: _gridApi, _tableConfig state vars, switchToTableMode(), three command handlers
RED column_type_round_trip — expected: ColumnType::Number survives JSON round-trip
RED column_type_all_variants_have_distinct_serialization — expected: 5 distinct strings
RED table_column_round_trip — expected: TableColumn with all fields survives round-trip
RED table_column_default_has_sensible_values — expected: Text type, sortable, filterable, visible
RED table_row_round_trip — expected: TableRow with cells survives round-trip
RED table_config_round_trip — expected: TableConfig with all fields survives round-trip
RED table_config_default_has_sensible_values — expected: no row numbers, no multi-select, no edit
RED command_load_table_round_trip — expected: LoadTable survives round-trip
RED command_load_table_has_type_tag — expected: type field is "LoadTable"
RED command_update_table_data_round_trip — expected: UpdateTableData survives round-trip
RED command_update_table_data_has_type_tag — expected: type field is "UpdateTableData"
RED command_set_table_selection_round_trip — expected: SetTableSelection survives round-trip
RED command_set_table_selection_has_type_tag — expected: type field is "SetTableSelection"
RED event_table_ready_round_trip — expected: TableReady survives round-trip
RED event_table_ready_has_type_tag — expected: type field is "TableReady"
RED event_table_row_clicked_round_trip — expected: TableRowClicked survives round-trip
RED event_table_row_clicked_has_type_tag — expected: type field is "TableRowClicked"
RED event_table_row_double_clicked_round_trip — expected: TableRowDoubleClicked survives round-trip
RED event_table_row_double_clicked_has_type_tag — expected: type field is "TableRowDoubleClicked"
RED event_table_cell_edited_round_trip — expected: TableCellEdited survives round-trip
RED event_table_cell_edited_has_type_tag — expected: type field is "TableCellEdited"
RED event_table_selection_changed_round_trip — expected: TableSelectionChanged survives round-trip
RED event_table_selection_changed_has_type_tag — expected: type field is "TableSelectionChanged"
RED event_table_sort_changed_round_trip — expected: TableSortChanged survives round-trip
RED event_table_sort_changed_has_type_tag — expected: type field is "TableSortChanged"
RED event_table_filter_changed_round_trip — expected: TableFilterChanged survives round-trip
RED event_table_filter_changed_has_type_tag — expected: type field is "TableFilterChanged"
GREEN column_type_round_trip
GREEN column_type_all_variants_have_distinct_serialization
GREEN table_column_round_trip
GREEN table_column_default_has_sensible_values
GREEN table_row_round_trip
GREEN table_config_round_trip
GREEN table_config_default_has_sensible_values
GREEN command_load_table_round_trip
GREEN command_load_table_has_type_tag
GREEN command_update_table_data_round_trip
GREEN command_update_table_data_has_type_tag
GREEN command_set_table_selection_round_trip
GREEN command_set_table_selection_has_type_tag
GREEN event_table_ready_round_trip
GREEN event_table_ready_has_type_tag
GREEN event_table_row_clicked_round_trip
GREEN event_table_row_clicked_has_type_tag
GREEN event_table_row_double_clicked_round_trip
GREEN event_table_row_double_clicked_has_type_tag
GREEN event_table_cell_edited_round_trip
GREEN event_table_cell_edited_has_type_tag
GREEN event_table_selection_changed_round_trip
GREEN event_table_selection_changed_has_type_tag
GREEN event_table_sort_changed_round_trip
GREEN event_table_sort_changed_has_type_tag
GREEN event_table_filter_changed_round_trip
GREEN event_table_filter_changed_has_type_tag
RED ag_grid_asset_is_served — expected: lookup returns JS MIME type and non-empty bytes
GREEN ag_grid_asset_is_served
REFACTOR Pass 1 — Ousterhout: all 13 Red Flags checked, no violations. Vocabulary types shallow by design (ADR-001). JS handlers hide AG Grid complexity.
REFACTOR Pass 2 — ARC names: 19 new names reviewed, all pass misunderstanding test. No banned words.
REFACTOR Pass 3 — ARC expression: guard clauses in place, no restating comments, each function one thing. No changes needed.
GATE cargo fmt --check — PASS
GATE cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS (after fixing derivable_impls on TableConfig)
GATE cargo test -p vitrine-types — PASS (152 tests)
GATE cargo test -p vitrine-server — PASS (76 tests)
GATE RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server — PASS
