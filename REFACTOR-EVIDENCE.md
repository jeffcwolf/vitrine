# REFACTOR-EVIDENCE.md — Session 21

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-server/src/lib.rs` (new `register_file`,
`serve_registered_file` handlers, `RegisterFileRequest`, `RegisterFileResponse`,
`file_registry` field on `AppState`), `crates/vitrine-server/src/iiif.rs`
(`compute_identifier` visibility change), `assets/bridge.js` (new
`isAbsolutePath`, `registerFileForServing`, updated `LocalDirect` case).

**Design Process Checklist (Part III):**

- **What complexity does each new function hide?**
  - `register_file`: path canonicalization, SHA-256 token computation,
    idempotent registry insertion, error mapping to HTTP status codes.
    Callers POST a path and get a token.
  - `serve_registered_file`: token lookup, async file read, MIME detection,
    error handling for missing files. Callers GET with a token.
  - `registerFileForServing` (JS): fetch POST, error handling, JSON
    parsing. Callers get a Promise<token>.
  - `isAbsolutePath` (JS): cross-platform (Unix/Windows) path detection.
    Callers get a boolean.

- **Can any module be deepened?** No. The file registry is a thin
  HashMap — appropriate for a lookup table. Adding more logic would
  be unjustified complexity.

- **Does any function do more than one thing?** No. Each handler
  follows the single-responsibility pattern established by `serve_raw_file`
  and `iiif_register`.

- **Red Flags checked:** RF1 (Shallow Module) — file_registry is a
  HashMap, not a module; no wrapper struct created. RF5 (Hard to Name) —
  all names describe single actions. RF7 (Hard to Describe) — no "and"
  in any function description. RF9 (Conjoined Methods) — no call sequences.
  RF13 (Overexposure) — `compute_identifier` promoted to `pub(crate)`,
  not `pub`; AppState remains private.

**Changes:** None needed. Code follows existing patterns.

## Pass 2 — ARC names (surface)

**Names reviewed:**
- `RegisterFileRequest` / `RegisterFileResponse`: parallel to existing
  `RegisterRequest` / `RegisterResponse` for IIIF. Clear, specific.
- `register_file`: verb + object, matches `iiif_register`.
- `serve_registered_file`: matches `serve_raw_file` pattern.
- `file_registry`: distinguishes from `tile_registry`. Clear ownership.
- `isAbsolutePath`: boolean function with `is` prefix. Unambiguous.
- `registerFileForServing`: distinguishes from `registerTileSource`.
  "ForServing" clarifies purpose.
- `token` (vs `identifier`): distinct from IIIF `identifier` to prevent
  confusion between the two registry systems.

**Misunderstanding test:** Could `token` be confused with an auth token?
In context (URL path `/file/{token}`), no — it's clearly a resource
locator. The doc comment and response field name reinforce this.

**Changes:** None needed.

## Pass 3 — ARC expression (surface)

**Comments reviewed:**
- `register_file` doc comment: explains security model, idempotency,
  and hashing strategy. Decision-level, not restating.
- `AppState::file_registry` doc comment: explains security rationale
  (localhost-only, session-scoped). Decision-level.
- `// SAFETY:` comments on lock expects: explain why panic is acceptable.
  Consistent with existing pattern.

**Guard clauses:** `register_file` uses early returns for empty path
and canonicalization errors. `serve_registered_file` uses early return
for unknown token. Happy path at lowest indentation.

**Changes:** None needed.
