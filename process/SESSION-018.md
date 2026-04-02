READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 16–17)
READ  assets/viewer.html
READ  assets/viewer.css
READ  assets/bridge.js (full)
READ  crates/vitrine-types/src/lib.rs (full — types, commands, events, tests)
READ  crates/vitrine/examples/basic_viewer.rs
DECISION  New ViewerEvent variants: PreprocessingApplied, PreprocessingReset,
          CropRequested, RevertRequested, DisplayModeChanged, ControlsPanelToggled
DECISION  New ViewerCommand variants: SetControlsVisible, SetPreprocessingValues
DECISION  DisplayModeChanged.mode as String (not enum) — JS sends arbitrary string,
          matching the pattern used in the session spec
RED   event_preprocessing_applied_round_trip — expected: compile error (variant missing)
RED   event_preprocessing_reset_round_trip — expected: compile error (variant missing)
RED   event_crop_requested_round_trip — expected: compile error (variant missing)
RED   event_revert_requested_round_trip — expected: compile error (variant missing)
RED   event_display_mode_changed_round_trip — expected: compile error (variant missing)
RED   event_controls_panel_toggled_round_trip — expected: compile error (variant missing)
RED   command_set_controls_visible_round_trip — expected: compile error (variant missing)
RED   command_set_preprocessing_values_round_trip — expected: compile error (variant missing)
GREEN all 8 new type tests — adding variants to ViewerEvent and ViewerCommand
