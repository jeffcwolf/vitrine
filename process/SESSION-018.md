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
REFACTOR  Pass 1 — new types are vocabulary additions to existing deep enums,
          no structural changes needed
REFACTOR  Pass 2 — names: contrast/brightness/rotation match the CSS filter
          property names exactly; mode is a String matching JS conventions
REFACTOR  Pass 3 — doc comments explain host-app contract, no restating code
DECISION  Controls panel HTML/CSS/JS: mirror metadata panel pattern (right sidebar)
          but on the left side. 260px width. Hidden by default.
DECISION  CSS rotation preview: apply to osd-container via CSS transform. If it
          breaks overlay positioning, defer rotation preview (document decision).
DECISION  Crop flow: reuse existing RegionSelected event from Shift+drag, add
          listener in controls panel JS to catch it and show confirm/cancel.
GREEN controls panel HTML structure — viewer.html updated with panel div
GREEN controls panel CSS — viewer.css updated with 260px left sidebar styles
GREEN controls panel JS — bridge.js: display mode toggle, slider preview,
      apply/reset, crop flow, revert, command wiring for SetControlsVisible
      and SetPreprocessingValues
GREEN basic_viewer.rs — ToggleControls message, Controls button
REFACTOR  Pass 1 (Ousterhout) — checked all 13 Red Flags on new code, no violations.
          Controls panel hides CSS filter state machine behind IPC boundary.
REFACTOR  Pass 2 (ARC names) — misunderstanding test on 18 new names, all pass.
          Naming consistent with existing patterns (MetadataPanelToggled → ControlsPanelToggled).
REFACTOR  Pass 3 (ARC expression) — no restating comments, guard clauses present,
          each function does one thing. Brightness mapping documented as decision comment.
GATE  cargo test -p vitrine-types -p vitrine-server — PASS (114 types + 0 server)
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc -p vitrine-types -p vitrine-server — PASS
GATE  livery/bin/lint-rules — FAIL (Check 4 only, known: cargo doc --no-deps
      tries full workspace, fails without webkit2gtk. Same as Sessions 16–17.)
GATE  livery/bin/refactor-check — PASS
GATE  scripts/validate.sh — FAIL (known: cannot compile vitrine-window/vitrine
      without webkit2gtk in CI. Same as Sessions 16–17.)
DEFER  Full validate.sh run — requires webkit2gtk (user runs on macOS)
