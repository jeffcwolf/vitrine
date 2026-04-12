READ  livery/CLAUDE-base.md
READ  CLAUDE.md
READ  SPEC.md
READ  ARCHITECTURE.md
READ  SESSIONS.md (last 2 entries — Sessions 22, 23)
READ  crates/vitrine-types/src/lib.rs (ViewerCommand enum, SetTheme variant, TableConfig struct)
READ  assets/bridge.js (handleCommand switch, handleLoadTable)
READ  assets/viewer.css (AG Grid overrides, metadata panel, controls panel, status bar)
READ  crates/vitrine/examples/basic_viewer.rs (Message enum, view, update)
DECISION  SetTheme variant changes from {theme: String} to {tokens: HashMap<String, String>}.
          The existing {theme: String} is a placeholder with no JS handler. The task specifies
          the tokens-based API as the proper implementation. This is a breaking change to the
          existing variant but the variant was never functional (no bridge.js handler).
DECISION  theme_overrides on TableConfig does not exist in the codebase — step 5 (soft
          deprecation) is not applicable. Skip without action.
RED   command_set_theme_round_trip — expected: 3 token entries survive round-trip
RED   command_set_theme_has_type_tag — expected: JSON has "type": "SetTheme"
RED   command_set_theme_empty_tokens — expected: empty HashMap round-trips
GREEN command_set_theme_round_trip — 3 tokens survive serialization
GREEN command_set_theme_has_type_tag — JSON contains "type": "SetTheme"
GREEN command_set_theme_empty_tokens — empty HashMap round-trips as empty
GATE  cargo test -p vitrine-types — PASS (161 tests)
GREEN handleSetTheme in bridge.js — applies tokens to documentElement, sets body bg
GREEN AG Grid CSS in viewer.css — var(--pf-*, fallback) replaces hardcoded values
GREEN metadata panel CSS — themed with --pf-surface-secondary, --pf-text-*, --pf-border-*
GREEN controls panel CSS — themed with --pf-surface-secondary/tertiary, --pf-border-default
GREEN status bar CSS — themed with --pf-text-tertiary, --pf-surface-primary
GREEN basic_viewer.rs — ApplySepiaTheme message, handler with 11 tokens, "Sepia Theme" button
REFACTOR Pass 1 (Ousterhout) — checked all 6 Red Flags on changed code. No structural issues.
REFACTOR Pass 2 (ARC names) — misunderstanding test on tokens, handleSetTheme, ApplySepiaTheme. All pass.
REFACTOR Pass 3 (ARC expression) — reviewed all comments, guard clauses, nesting. No changes needed.
GATE  cargo fmt --check — PASS
GATE  cargo clippy -p vitrine-types -p vitrine-server -- -D warnings — PASS
GATE  cargo test -p vitrine-types — PASS (161 tests)
GATE  cargo test -p vitrine-server — PASS (76 tests)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps -p vitrine-types -p vitrine-server — PASS
READ  livery/skills/review-for-red-flags.md
READ  livery/skills/review-docs.md
READ  livery/skills/naming-review.md
