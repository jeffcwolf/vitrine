READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (Sessions 6–8, last available entries)
READ  crates/vitrine-types/src/lib.rs — ViewerConfig struct and Default impl
READ  crates/vitrine-window/src/native_window.rs — macOS NativeWindow::new()
READ  crates/vitrine/src/lib.rs — ViewerManager::open() calls create_native_window
READ  crates/vitrine/examples/basic_viewer.rs — example usage of ViewerConfig
DECISION  x/y fields are Option<i32> — None preserves OS default, Some positions window. i32 allows negative coordinates (multi-monitor setups). macOS uses bottom-left origin (Cocoa convention); documented in doc comments.
RED   config_default_has_no_position — expected: x and y are None in Default
RED   config_with_position_serializes_correctly — expected: round-trip with Some(100), Some(200)
RED   config_without_position_serializes_correctly — expected: round-trip with None, None
GREEN config_default_has_no_position
GREEN config_with_position_serializes_correctly
GREEN config_without_position_serializes_correctly
DECISION  Pass x/y as Option<i32> parameters to create_native_window and NativeWindow::new rather than passing full ViewerConfig — keeps the function signature explicit and avoids coupling native_window.rs to ViewerConfig fields it doesn't use
GREEN all 3 new tests pass, 166 total (98 types + 68 server)
REFACTOR  Pass 1 — Ousterhout: no Red Flags found, match (x, y) is natural dispatch
REFACTOR  Pass 2 — ARC names: x, y, px, py, origin all pass misunderstanding test
REFACTOR  Pass 3 — ARC expression: doc comments explain why, guard pattern used, no restating comments
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  cargo test -p vitrine-types -p vitrine-server — PASS (166 tests)
GATE  livery/bin/lint-rules — check 4 (missing docs) fails on vitrine-window/vitrine (cannot compile without webkit2gtk, pre-existing)
DEFER  scripts/validate.sh — requires webkit2gtk (user runs on macOS)
