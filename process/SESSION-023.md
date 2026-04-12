READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (last 2 entries — Sessions 21-22)
READ  crates/vitrine-window/src/native_window.rs
READ  crates/vitrine/src/lib.rs
READ  crates/vitrine/examples/basic_viewer.rs
DECISION  Rename _native_window to native_window in ViewerEntry — field is now
          accessed by set_window_position/set_window_size, so underscore prefix
          (unused convention) no longer applies. Field is private, not a public
          API change.
RED   set_window_position_unknown_viewer_returns_error
      — expected: compile error (method does not exist), then VitrineError::UnknownViewer
RED   set_window_size_unknown_viewer_returns_error
      — expected: compile error (method does not exist), then VitrineError::UnknownViewer
GREEN set_window_position_unknown_viewer_returns_error
GREEN set_window_size_unknown_viewer_returns_error
READ  livery/standards/ousterhout.md (Part III checklist)
READ  livery/standards/readable-code.md (Parts I-IV)
REFACTOR Pass 1 (Ousterhout): checked all 13 Red Flags — no violations.
         NativeWindow methods are thin but part of deeper module. ViewerManager
         methods add lookup + error handling, not pure pass-through.
REFACTOR Pass 2 (ARC names): 6 new names reviewed — all pass misunderstanding
         test. No banned words. Scope-proportionality OK.
REFACTOR Pass 3 (ARC expression): SAFETY comments explain why. Guard clauses
         via ? operator. No restating comments. One function, one thing.
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  cargo test -p vitrine-types — PASS (159 tests)
GATE  cargo test -p vitrine-server — PASS (76 tests)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server — PASS
READ  livery/skills/review-for-red-flags.md
READ  livery/skills/review-docs.md
READ  livery/skills/naming-review.md
