# REFACTOR-EVIDENCE.md — Session 24

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-types/src/lib.rs` (changed `SetTheme` variant from
`{ theme: String }` to `{ tokens: HashMap<String, String> }`), `assets/bridge.js`
(new `handleSetTheme` function, new `SetTheme` case in `handleCommand` switch),
`assets/viewer.css` (AG Grid, metadata panel, controls panel, status bar CSS
updated with `var(--pf-*, fallback)` references),
`crates/vitrine/examples/basic_viewer.rs` (new `ApplySepiaTheme` message + button).

**Design Process Checklist (Part III):**

- **What complexity does each new function/change hide?**
  - `SetTheme { tokens }`: Hides CSS custom property application. The consuming app
    sends a HashMap of key-value pairs — it does not need to know about
    `document.documentElement.style.setProperty`, body background synchronization,
    or how AG Grid consumes CSS variables.
  - `handleSetTheme` in bridge.js: Hides the DOM API for setting CSS custom
    properties and the body background synchronization. Single entry point for
    theme application.
  - CSS `var(--pf-*, fallback)` pattern: Hides the theming mechanism from the
    layout/sizing CSS. Without `SetTheme`, fallback values produce the same dark
    theme as before — zero visual regression.

- **Does any public function leak internal types?** No. `SetTheme` uses
  `HashMap<String, String>` — no CSS-specific or DOM types leak into Rust.

- **Does every function do one thing?** Yes. `handleSetTheme` applies tokens to
  the document root. The body background sync is a natural secondary effect of
  the same responsibility (making the window background match the theme).

- **Red Flags checked:**
  - RF1 (Shallow Module): `handleSetTheme` is thin but appropriate — it is a leaf
    handler in the command dispatch, not a standalone module.
  - RF2 (Information Leakage): CSS property names (`--pf-*`) are chosen by the
    caller, not dictated by the library. The library's CSS uses `var()` references
    that consume whatever the caller sets.
  - RF5 (Pass-through Method): `handleSetTheme` is not a pass-through — it does
    real work (iterating tokens, calling setProperty, syncing body background).
  - RF6 (Repetition): The `var(--pf-token, fallback)` pattern appears many times
    in CSS. This is CSS's native theming mechanism, not code duplication.

**No structural changes needed.**

## Pass 2 — ARC names (surface)

**New names reviewed:**

| Name | Context | Misunderstanding test | Verdict |
|---|---|---|---|
| `tokens` | `SetTheme { tokens }` | Could be confused with auth tokens? No — doc comment says "CSS custom property key-value pairs." The CSS context makes "tokens" unambiguous (design tokens is industry terminology). | Pass |
| `handleSetTheme` | bridge.js function | Clear: handles the SetTheme command. | Pass |
| `ApplySepiaTheme` | Message enum in basic_viewer.rs | Could imply saving/persisting the theme? No — "Apply" is standard UI terminology for immediate effect. | Pass |

**Banned words check:** No `get`, `data`, `process`, `handle` (except `handleSetTheme`
which follows the existing `handleLoadTable`/`handleUpdateTableData` convention in
bridge.js — consistent, not a violation).

**Scope proportionality:** All names are appropriately sized for their scope. `tokens`
is a field name (narrow scope), short is fine. `handleSetTheme` matches the file's
naming convention.

**No renames needed.**

## Pass 3 — ARC expression (surface)

**Comments reviewed:**

- `handleSetTheme` JSDoc: Explains what it does and the body background sync.
  Not restating code. Kept.
- `SetTheme` doc comment: Explains when to send it, key format, and relationship
  to Playfair design system. Decision comment about generic mechanism. Kept.
- CSS comments (`/* AG Grid table — themed via Playfair tokens with dark fallbacks */`,
  `/* Metadata panel (right sidebar) — themed */`, etc.): Updated existing comments
  to note theming. Not restating code — these are section headers.
- Inline `// Match window/body background to the primary surface` in bridge.js:
  Explains the non-obvious decision to sync body background. Kept.

**Guard clauses:** `handleSetTheme` has early return for missing tokens. Good.

**Nesting:** No nesting beyond 2 levels in any changed code.

**No expression changes needed.**
