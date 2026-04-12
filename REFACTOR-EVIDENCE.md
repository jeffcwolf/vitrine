# REFACTOR-EVIDENCE.md — Session 23

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-window/src/native_window.rs` (new `set_position`
and `set_size` methods on macOS `NativeWindow` impl, plus non-macOS stubs),
`crates/vitrine/src/lib.rs` (new `set_window_position` and `set_window_size`
methods on `ViewerManager`, renamed `_native_window` to `native_window` in
`ViewerEntry`), `crates/vitrine/examples/basic_viewer.rs` (new `MoveWindow`
message and button).

**Design Process Checklist (Part III):**

- **What complexity does each new function hide?**
  - `NativeWindow::set_position` (macOS): Hides Cocoa FFI — `NSPoint` construction,
    `setFrameOrigin_` call, unsafe block. Caller passes i32 coordinates.
  - `NativeWindow::set_size` (macOS): Hides Cocoa FFI — `NSSize` construction,
    `setContentSize_` call, unsafe block. Caller passes u32 dimensions.
  - `ViewerManager::set_window_position`: Hides viewer lookup by ID, error
    conversion, and delegation to `NativeWindow`. Follows same pattern as
    existing `send()` and `close()`.
  - `ViewerManager::set_window_size`: Same pattern as `set_window_position`.

- **Can any module be deepened?** No. The new methods are thin wrappers over
  Cocoa FFI, which is appropriate — the depth lives in `NativeWindow` as a whole
  (hiding NSWindow lifecycle, raw-window-handle trait implementations, Cocoa memory
  management, and now repositioning/resizing). Individual methods are intentionally
  minimal; aggregating them into NativeWindow is what provides depth.

- **Can any abstraction be removed?** No. Each method corresponds to a single
  platform operation. No unnecessary abstractions were introduced.

- **Does any function do more than one thing?** No. Each method does exactly one
  thing: reposition or resize.

- **Red Flags checked:**
  - RF1 (Shallow Module): Methods are individually thin but part of the deeper
    NativeWindow module. Acceptable — same pattern as existing `new()`.
  - RF2 (Information Leakage): No internal types leak. Cocoa types (`NSPoint`,
    `NSSize`, `id`) stay inside the unsafe blocks.
  - RF3 (Temporal Decomposition): No sequence dependency between set_position
    and set_size. Either can be called independently.
  - RF4 (Overexposure): No new public fields. Methods accept primitives.
  - RF5 (Pass-Through Methods): ViewerManager methods add viewer ID lookup and
    error handling — not pure pass-through.
  - RF6 (Repetition): set_position and set_size share the lookup pattern with
    send() and close(). The lookup is one line and extracting it would be
    over-abstracting (premature generic).
  - RF7 (Special-General Mixture): N/A — no mixing.
  - RF8 (Conjoined Methods): set_position and set_size are independent.
  - RF9 (Comment Repeats Code): SAFETY comments explain why, not what.
  - RF10 (Impl Docs Contaminates Interface): Doc comments describe contracts.
  - RF11 (Vague Name): set_position, set_size are standard and unambiguous.
  - RF12 (Hard to Describe): Each method is trivially describable.
  - RF13 (Nonobvious Code): Unsafe blocks are justified with SAFETY comments.

**No Red Flags found.**

## Pass 2 — ARC names (surface)

**New names reviewed:**

| Name | Misunderstanding test | Verdict |
|---|---|---|
| `set_position` | Could mean "set cursor position"? No — it's on NativeWindow, clearly window position. | Pass |
| `set_size` | Could mean "set file size"? No — on NativeWindow, clearly window size. | Pass |
| `set_window_position` | "set_window" + "position" — unambiguous. The "window" prefix distinguishes from viewport position. | Pass |
| `set_window_size` | Same pattern. Unambiguous. | Pass |
| `MoveWindow` | Iced message variant. "Move" could imply animation but the handler calls `set_window_position` which is instant. Acceptable for example code. | Pass |
| `native_window` (field rename from `_native_window`) | Removing underscore prefix because field is now accessed. Standard Rust convention. | Pass |

- No banned words (get, process, handle, check, data, info, item, flag).
- Scope-proportionality: method names are proportional — short names for
  short-scoped operations on a well-typed receiver.
- Boolean naming: N/A — no new booleans.

**No naming issues found.**

## Pass 3 — ARC expression (surface)

- **Comments that restate code:** None found. SAFETY comments explain why the
  unsafe call is valid, not what it does.
- **Decision comments:** The coordinate system convention (macOS bottom-left
  origin) is documented in the doc comment. The "no-op on unsupported platforms"
  behavior is documented.
- **Guard clauses:** Both ViewerManager methods use early-return with `?` for
  the unknown-viewer case — happy path at lowest indentation.
- **One function, one thing:** Each method does exactly one thing.
- **Complex boolean conditions:** None.

**No expression issues found.**
