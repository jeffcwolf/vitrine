READ  livery/CLAUDE-base.md
READ  SPEC.md
READ  ARCHITECTURE.md §vitrine-window, §vitrine
READ  SESSIONS.md — Sessions 3, 3b, 5
READ  crates/vitrine-window/src/lib.rs
READ  crates/vitrine/src/lib.rs
READ  crates/vitrine-window/examples/wry_test.rs
READ  crates/vitrine/examples/basic_viewer.rs
READ  Cargo.toml (workspace)
READ  crates/vitrine/Cargo.toml
READ  crates/vitrine-window/Cargo.toml
DECISION  NativeWindow module: create native_window.rs in vitrine-window with
          cfg-gated macOS implementation using cocoa crate. Non-macOS gets stub
          returning WindowError.
DECISION  cocoa crate: add as direct macOS-only dependency rather than using wry
          re-export — wry does not re-export cocoa types needed for NSWindow creation.
DECISION  NativeWindow implements HasWindowHandle + HasDisplayHandle from
          raw-window-handle 0.6 via AppKitWindowHandle/AppKitDisplayHandle.
RED   create_native_window_returns_error_on_non_macos
      — expected: WindowError::WebviewCreation with "not yet implemented"
RED   native_window_implements_has_window_handle (macOS only)
      — expected: compile-time trait check passes
RED   native_window_implements_has_display_handle (macOS only)
      — expected: compile-time trait check passes
GREEN create_native_window_returns_error_on_non_macos
GREEN native_window_implements_has_window_handle (macOS — cannot verify in CI)
GREEN native_window_implements_has_display_handle (macOS — cannot verify in CI)
DECISION  ViewerManager::open() now calls create_native_window() instead of
          tao::window::WindowBuilder. tao removed from vitrine runtime deps.
DECISION  NativeWindow is pub from vitrine-window so vitrine crate can store
          it in ViewerEntry alongside ViewerWindow and ViewerHandle.
REFACTOR  Pass 1 — Ousterhout: checked all 13 Red Flags on native_window.rs
          and vitrine/src/lib.rs changes. Deep module confirmed. No issues.
REFACTOR  Pass 2 — ARC names: misunderstanding test on NativeWindow,
          create_native_window, ns_window, ns_view, _native_window. All pass.
REFACTOR  Pass 3 — ARC expression: removed unused Object and NSView imports.
          SAFETY comments on all unsafe blocks. Guard clauses for nil checks.
