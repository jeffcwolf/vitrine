# REFACTOR-EVIDENCE.md — Session 9

## Pass 1 — Ousterhout (structure)

**Examined:** `crates/vitrine-server/src/iiif.rs` (new module),
`crates/vitrine-server/src/lib.rs` (new IIIF handlers, AppState, registration),
`assets/bridge.js` (registerTileSource, LocalTiled, loadRasterizedPage updates).

**Design Process Checklist (Part III):**

- **What complexity does `iiif.rs` hide?** Identifier hashing (SHA-256),
  IIIF Image API 3.0 info.json generation, tile pyramid scale factor
  computation, image crop/resize/JPEG encoding, disk cache layout, and
  in-memory decoded source cache with LRU eviction. Callers (HTTP handlers)
  only see `register_image()`, `get_source()`, `get_or_decode_source()`,
  `generate_tile()`, and cache path helpers. This is a deep module.

- **Does any public function leak internal types?** No. All types are
  `pub(crate)`. `TileSource`, `TileRegistry`, `IiifRegion`, `IiifSize`
  do not appear in the public API of `vitrine-server`. External callers
  interact only through HTTP endpoints.

- **Does every function do one thing?** Yes. `compute_identifier` hashes,
  `compute_scale_factors` computes pyramid levels, `generate_tile`
  crops+resizes+encodes, `parse_region` parses a string, etc. No function
  requires "and" to describe.

- **Is there repeated logic?** The disk cache read pattern appears in both
  `serve_iiif_info` and `serve_iiif_tile`, but with different content types
  (application/ld+json vs image/jpeg) and different regeneration logic.
  Extracting would require a generic closure parameter that adds complexity
  without reducing code. Not a Red Flag 6 violation — the shared pattern
  is "check cache → serve or regenerate" which is a natural handler pattern.

- **No pass-through methods.** `TileRegistry` methods add identifier
  computation, cache lookup, and source decoding — not simple forwarding.

- **No temporal decomposition.** Registration and tile serving are
  independent HTTP handlers. No required call ordering beyond "register
  before requesting tiles" which is enforced by the client (bridge.js).

- **No conjoined methods.** Each handler is self-contained.

**Red Flags checked:** All 13. No violations found.

**Changes:** None required.

## Pass 2 — ARC names (surface)

**Examined:** Every new name introduced in Session 9.

**Misunderstanding test:**

- `TileSource` — could mean "where tiles come from" (correct) or "a tile
  itself" (wrong). The enum variants `Image` and `PdfPage` disambiguate.
  Acceptable.
- `TileRegistry` — "Registry" is a domain pattern name (map of identifiers
  to sources with registration API). Not vague like "Manager" — it
  specifically registers and looks up.
- `compute_identifier` — "compute" is more precise than "get" (it performs
  hashing). The function is pure and deterministic.
- `compute_scale_factors` — clear: input is dimensions, output is scale
  factors. The formula is documented in the doc comment.
- `generate_info_json` — "generate" is correct (it constructs JSON from
  parameters, not fetching or loading).
- `generate_tile` — "generate" is correct (crop+resize+encode).
- `parse_region`, `parse_size` — standard parse pattern. Input string,
  output structured type.
- `get_or_decode_source` — "get_or" pattern clearly indicates cache check
  then fallback to decode.
- `decode_source` — "decode" is precise for image decoding.
- `get_source_dimensions` — could be confused with "get the source" then
  "get dimensions." But it reads naturally as "get the dimensions of the
  source." Acceptable.
- `RegisterRequest`, `RegisterResponse` — standard REST naming.
- `AppState` — "App" scope is clear since it's the axum shared state.
- `_serverPort` (JS) — underscore prefix follows the existing JS naming
  convention in bridge.js for module-level state.
- `registerTileSource` (JS) — matches the Rust registration pattern.
  Clear action + noun.

**Banned words check:** No use of "data", "info", "item", "thing",
"process", "handle" as standalone names. `info_json` is acceptable
because "info.json" is the IIIF specification's canonical name.

**Changes:** None required.

## Pass 3 — ARC expression (surface)

**Examined:** All new code in iiif.rs, lib.rs handlers, bridge.js additions.

**Guard clauses:** All handlers use early returns for error cases:
- `iiif_register`: path traversal → 404, unknown source_type → 400
- `serve_iiif_info`: cache hit → return, unknown id → 404, decode error → 500
- `serve_iiif_tile`: rotation → 400, quality → 400, unknown id → 404,
  cache hit → return, parse errors → 400

**Comments audit:**
- Removed: no comments restating code found.
- Decision comments present: "SAFETY:" on lock expects, cache eviction
  strategy, why `spawn_blocking` is used for CPU-bound work.
- No "what" comments — all explain "why" or are section separators.

**Nesting:** Maximum nesting depth is 2 levels (match arms inside handlers).
No deeply nested code.

**One function, one thing:** Verified. The longest handler (`serve_iiif_tile`)
has clear phases: validate → cache check → parse → generate → cache write →
respond. Each phase is 2-5 lines. The blocking work is isolated in a
`spawn_blocking` closure.

**Changes:** None required.
