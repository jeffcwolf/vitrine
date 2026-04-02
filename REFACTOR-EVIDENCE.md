# REFACTOR-EVIDENCE.md — Session 17

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (ViewerConfig struct, x/y
fields), `crates/vitrine-window/src/native_window.rs` (NativeWindow::new,
create_native_window, position logic), `crates/vitrine/src/lib.rs`
(ViewerManager::open call site).

**Design Process Checklist (Part III):**

- **What complexity does the position feature hide?** The Cocoa
  `setFrameOrigin_` vs `center()` dispatch is hidden inside
  `NativeWindow::new`. Callers pass `Option<i32>` values and do not
  interact with NSPoint or Cocoa APIs.
- **Is the module deeper after this change?** Yes — `NativeWindow::new`
  now handles an additional concern (positioning) without adding any new
  public types or functions.
- **Any Red Flags?** No. No temporal decomposition, no pass-through
  methods, no conjoined methods. The `match (x, y)` block is the natural
  dispatch pattern.

**Changes made:** None — no structural issues found.

## Pass 2 — ARC names (surface)

**Names reviewed:** `x`, `y` (ViewerConfig fields), `px`, `py` (local
variables in NativeWindow::new match arm), `origin` (NSPoint local).

- `x` / `y` — standard screen coordinate names used in every windowing
  API (Win32, Cocoa, X11, winit, tao). Pass misunderstanding test.
- `px` / `py` — short-lived locals inside a 3-line match arm. Scope is
  narrow. Clear from context (pixel coordinates extracted from Option).
- `origin` — maps directly to Cocoa's `setFrameOrigin_` method.

**Changes made:** None — all names pass.

## Pass 3 — ARC expression (surface)

**Examined:** All new/modified code in native_window.rs and lib.rs.

- Doc comments explain *why* `None` exists (OS default behavior) and
  the Cocoa coordinate convention (consumer responsibility).
- The `match (x, y)` is a guard pattern — explicit branches, no nesting.
- No comments restate code. The `// Position the window` comment explains
  intent, not mechanics.
- Every function still does one thing at one level of abstraction.

**Changes made:** None — no issues found.
