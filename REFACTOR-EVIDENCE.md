# REFACTOR-EVIDENCE.md — Session 1

## Pass 1 — Ousterhout (structure)

**Examined:** All 11 types in `crates/vitrine-types/src/lib.rs`.

**Findings:**
- `vitrine-types` is a vocabulary crate — shallow by design, justified by the
  dependency graph (ARCHITECTURE.md ADR-001). No deeper module structure needed.
- No functions exist beyond `Default for ViewerConfig`, which is infallible and
  does one thing (provides sensible defaults). No split needed.
- No pass-through methods, no temporal decomposition, no information leakage.
- `ViewerId` newtype is justified: `Copy + Eq + Hash` derives enable use as
  HashMap key, and the newtype prevents confusion with raw `u64` at call sites.
- Checked Part III Design Process Checklist: all items pass. Every pub item has
  at least two future callers (`vitrine-window` and `vitrine-server`).

**Changes:** None required.

## Pass 2 — ARC names (surface)

**Examined:** Every public name introduced in this session.

**Misunderstanding test results:**
- `ViewerId` — could this mean "viewer identity" (auth)? No, in context of
  window routing it is unambiguous. Matches ARCHITECTURE.md.
- `Region` — could mean geographic region. With `x/y/w/h: f64` fields and the
  doc comment specifying "normalized coordinates (0.0–1.0)", no misreading is
  plausible within this crate.
- `OverlayGeometry` — "geometry" is precise: shape + position. Not vague.
- `interactive` (bool on Overlay) — reads as "is this overlay interactive?"
  Clear true/false assertion.
- `dev_tools` (bool on ViewerConfig) — reads as "are dev tools enabled?"
  Clear true/false assertion.
- `stroke_color`, `fill_color`, `stroke_width` — concrete, specific names
  matching CSS property semantics.

**Banned-words check:** No use of `get`, `process`, `handle`, `data` (as type
name), `info` (as type name), `item`, `flag`, `check`, `manager`, `helper`,
`utils`. The `data` field on `Overlay` is an arbitrary JSON payload field name,
not a type name — acceptable.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Examined:** All doc comments, inline comments, and control flow.

**Findings:**
- No inline comments restate code (there is almost no logic code).
- All doc comments describe contracts: what a type represents, what coordinate
  system it uses, what values are valid — not how serialization works internally.
- The proptest comment about JSON float idempotence explains a non-obvious
  decision (why we test second-trip stability instead of first-trip equality).
- No control flow to simplify (no functions with logic beyond Default impl).
- No nested conditions. No guard clauses needed.

**Changes:** None required.
