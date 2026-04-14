# CLAUDE.md — vitrine

## MANDATORY PRE-FLIGHT (do this before ANY other action)
1. Run `git submodule update --init --recursive` to ensure `livery/`
   is populated. If the directory is empty, do NOT proceed.
2. Run `bash livery/bin/setup-stubs` to ensure sibling dependency
   stubs are in place (no-op when real repos are present).
3. Read `livery/CLAUDE-base.md` in full. It is the base constitution.
4. Read `SPEC.md` for what this project does and does not do.
5. Read `ARCHITECTURE.md` for the crate structure and boundaries.
6. Read the last 2–3 entries of `SESSIONS.md` (if it exists).

> **Extends:** `livery/CLAUDE-base.md` — that file governs design
> philosophy, TDD workflow, quality gates, and coding standards. This
> file adds project-specific rules. Where the two conflict, this file
> wins.

---

## HARD RULES (these override all other instincts — violation = session invalid)

**1. TDD is literal, not conceptual.**
Write a failing test. Run it. Watch it fail. Confirm it fails for the
right reason (missing functionality, not a compile error). Only then
write the minimum implementation to pass. Run the test. Watch it pass.
Never write implementation before a failing test exists. Never.

**2. Three-pass refactor is mandatory after every green.**
After tests pass, complete all three passes before committing:
- *Pass 1 — Ousterhout:* Load `livery/standards/ousterhout.md`. Run the
  Design Process Checklist. Fix every Red Flag.
- *Pass 2 — ARC names:* Load `livery/standards/readable-code.md` Part I.
  Misunderstanding test on every new name. Replace every placeholder.
- *Pass 3 — ARC expression:* Load `livery/standards/readable-code.md`
  Parts II–IV. Strip restating comments. Add decision comments.
  Guard clauses. One function, one thing.
Write findings to `REFACTOR-EVIDENCE.md` (checked by `livery/bin/refactor-check`).

**3. No `.unwrap()` in library code without `// SAFETY:` comment.**
Use `.expect("reason")` or return `Result`. In tests, `.unwrap()` is fine.
Checked by `livery/bin/lint-rules`.

**4. No `assert!(result.is_ok())` or `assert!(result.is_err())`.**
Unwrap or pattern-match so failures are informative. Weak assertions hide
the actual error. Checked by `livery/bin/lint-rules`.

**5. No `#[allow(dead_code)]` in non-test code.**
Investigate the caller chain. If genuinely unused, remove the item.
If used, fix the visibility. Suppressing the warning masks wiring errors.
Checked by `livery/bin/lint-rules`.

**6. Every `pub` item has a doc comment. No exceptions.**
Checked by `RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps` in
`livery/bin/lint-rules`.

**7. Scope is frozen at session start.**
If it is not listed in the session scope, do not touch it. Adjacent
improvements are scope creep. Record them in SESSIONS.md for a future
session.

**8. Commit messages follow the structured format.**
Type prefix, SESSION, WHY, WHAT, TRAPS fields. Single-line messages
are not acceptable. Checked by `livery/bin/commit-check`.

**9. Session does not close until all gates pass.**
Run `scripts/validate.sh` and confirm exit 0. No "mostly passing."
No "I'll fix this next session." Green or not done.

---

### Commit Message Format

Every commit must use this format:

```
<type>: <what changed>

SESSION: <N>
WHY: <why this change was made — the motivation, not the mechanics>
WHAT:
- <specific change 1>
- <specific change 2>
TRAPS: <anything surprising, gotchas, or things that broke and were fixed>
DEPENDS: <what this change assumes or relies on>
```

Types: `feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `style:`, `chore:`

Rules:
- Commit after each discrete, compiling change.
- Never commit code that does not compile or has failing tests.
- Single-line commit messages like "implement feature X" are NOT acceptable.
- TRAPS is the most important field — if you hit a problem and solved it, say so.
- WHAT should name files changed and decisions made, 2–5 lines.
- Omit TRAPS or DEPENDS only if genuinely not applicable.
- PR descriptions use the same format.

---

## Reference Documents

| Document | Path |
|---|---|
| Base constitution | `livery/CLAUDE-base.md` |
| Design standards | `livery/standards/ousterhout.md` |
| Readability standards | `livery/standards/readable-code.md` |
| Rust standards | `livery/standards/rust-specifics.md` |
| Specification | `SPEC.md` |
| Architecture | `ARCHITECTURE.md` |
| Session log | `SESSIONS.md` |

---

## Crate Responsibilities

- `vitrine` — Facade API that coordinates viewer windows and the local server behind a single `ViewerManager` entry point for Iced applications
- `vitrine-types` — Shared vocabulary of commands, events, overlays, regions, and configuration types serialized across the IPC boundary
- `vitrine-window` — Wry webview lifecycle management, IPC bridge serialization, and embedded HTML/JS asset delivery
- `vitrine-server` — Local IIIF-compliant HTTP server handling tile generation, tile caching, PDF rasterization, and asset serving

---

## Project-Specific Constraints

- Must compile on stable Rust — no nightly-only features. Enforceable by CI building with `stable` toolchain
- Must not panic on malformed IPC messages — any malformed or unexpected JSON received by the Rust IPC handler or the JavaScript `handleCommand` function must result in an `Error` event, not a crash. Enforceable by sending garbage payloads in tests
- Must run the localhost server on `127.0.0.1` only — no binding to `0.0.0.0` or any externally reachable interface. The server serves local content to a local webview and must never be network-accessible. Enforceable by inspecting the bind address in server startup code
- Must not require the consuming Iced application to depend on wry, axum, or any JavaScript library directly — all integration goes through the `vitrine` facade crate. Enforceable by checking that `vitrine` is the only Vitrine-related entry in a consuming app's `Cargo.toml`
- Must work on macOS, Windows, and Linux — the viewer window must open and render content on all three platforms using their native web engines (WebKit, WebView2, WebKitGTK). Enforceable by running the test app on each platform
- Must vendor all JavaScript dependencies — OpenSeadragon, PDF.js, and any plugins are embedded in the binary at compile time. No CDN fetches, no network requests for assets. Enforceable by verifying that the viewer loads and renders with the network disabled
- Must use normalized coordinates (0.0–1.0) in the public Rust API — all overlay positions, region selections, and viewport bounds communicated between the Iced app and Vitrine use resolution-independent normalized coordinates. Pixel coordinates and OpenSeadragon viewport coordinates are internal implementation details. Enforceable by type signatures in `vitrine-types`

---

## Session Contract Commands

Every session ends by running these in order:

```bash
cargo test --workspace
cargo fmt --check
cargo clippy --workspace -- -D warnings
scripts/validate.sh
```

---

## Project-Specific Anti-Patterns

<!-- Add as they emerge during development -->

---

## Key Types

<!-- Add after Phase 3 sessions establish the core types -->
