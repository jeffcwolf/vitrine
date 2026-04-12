# REFACTOR-EVIDENCE.md — Session 25

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-window/src/native_window.rs` (new `EmbeddedView`
struct with macOS Cocoa implementation + non-macOS stub),
`crates/vitrine/src/lib.rs` (new `ViewerHost` enum, updated `ViewerEntry`,
new `open_embedded`/`set_embedded_frame`/`set_embedded_hidden` methods),
`crates/vitrine/examples/basic_viewer.rs` (new `OpenEmbedded` message + button).

**Design Process Checklist (Part III):**

- **What complexity does each new type/function hide?**
  - `EmbeddedView`: Hides NSView lifecycle management (alloc/initWithFrame/
    addSubview/removeFromSuperview), Cocoa coordinate system translation,
    raw-window-handle trait compliance, visibility toggling via setHidden:,
    and the fact that the parent content view reference must be retained.
  - `ViewerHost` enum: Hides the distinction between standalone windows and
    embedded views from the command/event routing logic. Callers use the
    same `ViewerId` for both — they never need to know how the webview is
    hosted.
  - `open_embedded`: Hides EmbeddedView creation, webview attachment to the
    child view, and ViewerEntry construction. Parallel structure to `open()`.
  - `set_embedded_frame`/`set_embedded_hidden`: Hide ViewerHost match dispatch.
    Callers pass a ViewerId; the method silently no-ops for standalone windows.

- **Have alternative interfaces been considered?**
  Combined `open()` with a mode parameter (standalone vs embedded) was
  considered and rejected — the parameter lists differ (standalone needs
  title; embedded needs parent handle). Two separate entry points is cleaner
  than a union of parameters.

- **Does any public function leak internal types?** No. `ViewerHost` is
  private. `EmbeddedView` is exported from vitrine-window but consumers
  interact through `ViewerManager` methods — they never construct or hold
  an `EmbeddedView` directly.

- **Does every function do one thing?** Yes. `EmbeddedView::new` creates a
  child view. `set_frame` repositions it. `set_hidden` toggles visibility.
  `open_embedded` creates an embedded viewer. No "and" needed.

- **Red Flags checked:**
  - RF1 (Shallow Module): `EmbeddedView` is part of the deeper
    `native_window` module (hides Cocoa lifecycle, raw-window-handle,
    memory management). Not shallow on its own.
  - RF4 (Overexposure): `ViewerHost` is private — not visible outside the
    vitrine crate. `ViewerEntry` is private. Correct visibility.
  - RF5 (Pass-Through): `set_embedded_frame` and `set_embedded_hidden` add
    viewer lookup + ViewerHost match dispatch. Not pure forwarding.
  - RF6 (Repetition): Viewer lookup pattern (`self.viewers.get(&id).ok_or(...)`)
    appears 6 times. Same finding as Session 23 — one-liner, extracting would
    be premature abstraction.
  - RF11 (Vague Name): No vague names. `EmbeddedView` and `ViewerHost` are
    specific and descriptive.
  - RF12 (Hard to Describe): All types/functions can be described in one
    sentence without "and".

**No structural changes needed.**

## Pass 2 — ARC names (surface)

**New names reviewed:**

| Name | Context | Misunderstanding test | Verdict |
|---|---|---|---|
| `EmbeddedView` | Struct in native_window.rs | Could be confused with a conceptual view? No — "embedded" qualifies it as a child view physically embedded in a parent window. Parallels `NativeWindow`. | Pass |
| `ViewerHost` | Private enum in lib.rs | Could be confused with a server host? No — the doc comment says "how the viewer's webview is hosted." Context of the viewer module makes it unambiguous. | Pass |
| `_host` | Field in ViewerEntry | Underscore prefix signals "exists for drop-order side effect." Consistent with prior `_native_window` pattern. | Pass |
| `open_embedded` | ViewerManager method | Clear: opens a viewer in embedded mode. Parallels `open()`. | Pass |
| `set_embedded_frame` | ViewerManager method | "frame" is standard Cocoa/platform terminology for position+size rectangle. | Pass |
| `set_embedded_hidden` | ViewerManager method | Mirrors NSView's `setHidden:`. Clear boolean operation. | Pass |
| `set_frame` | EmbeddedView method | Standard Cocoa term. | Pass |
| `set_hidden` | EmbeddedView method | Standard Cocoa term. `hidden` parameter reads as boolean assertion. | Pass |
| `_parent_view` | Field in EmbeddedView (macOS) | Underscore prefix signals "retained for lifetime, not directly accessed." | Pass |
| `OpenEmbedded` | Message variant in basic_viewer.rs | Clear: opens an embedded viewer. | Pass |

**Banned words check:** No `get`, `data`, `process`, `handle` used as names.
`parent_handle` parameter in `EmbeddedView::new()` — "handle" here refers to
a window handle (industry term), not a vague verb.

**Scope proportionality:** Local variables (`parent_window`, `content_view`,
`child_view`, `frame`) are appropriately short for their narrow scope.
Public API names (`open_embedded`, `set_embedded_frame`) are fully qualified.

**No renames needed.**

## Pass 3 — ARC expression (surface)

**Comments reviewed:**

- `// SAFETY:` blocks in `EmbeddedView::new()`, `set_frame`, `set_hidden`,
  `HasWindowHandle`, `Drop`: Each explains why the unsafe code is sound.
  Not restating code. Kept.
- `// EmbeddedView holds Objective-C object pointers — same threading constraints
  as NativeWindow.`: Explains why Send/Sync are not implemented. Decision
  comment. Kept.
- `// No-op: EmbeddedView cannot be constructed on this platform.` in non-macOS
  stubs: Explains why the method body is empty. Not restating. Kept.
- Section header comment in native_window.rs: Describes the EmbeddedView section.
  Organizational, not restating code.

**Guard clauses:**

- `EmbeddedView::new()`: Four early returns for error cases (non-AppKit handle,
  null parent window, null content view, null child view). Happy path at
  lowest indentation. Good.
- `open_embedded`: Uses `?` operator for early error return. Good.
- `set_embedded_frame`/`set_embedded_hidden`: Early return via `?` for unknown
  viewer. Good.

**Nesting:** No nesting beyond 2 levels in any new code.

**One function, one thing:** Every new function does exactly one thing at one
level of abstraction.

**No expression changes needed.**
