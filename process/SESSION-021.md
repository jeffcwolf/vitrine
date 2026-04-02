READ livery/CLAUDE-base.md
READ SPEC.md
READ ARCHITECTURE.md
READ SESSIONS.md (last 2 entries)
READ crates/vitrine-server/src/lib.rs (full file)
READ crates/vitrine-server/src/iiif.rs (compute_identifier, register_image)
READ assets/bridge.js (LocalDirect handler, registerTileSource)
DECISION FileRegistry: HashMap<String, PathBuf> behind Arc<Mutex<...>> in AppState,
         key = 16-char hex SHA-256 of canonical path (reuse iiif::compute_identifier),
         value = canonicalized PathBuf
DECISION Make iiif::compute_identifier pub(crate) to reuse in file registry
DECISION New endpoints: POST /files/register, GET /file/{token}
DECISION bridge.js: isAbsolutePath helper, registerFileForServing helper,
         LocalDirect fallback for relative paths
RED register_file_returns_token — expected: 200 + 16-char hex token
RED register_same_file_returns_same_token — expected: idempotent registration
RED register_missing_file_returns_404 — expected: 404 for nonexistent path
RED register_empty_path_returns_400 — expected: 400 for empty path
RED serve_registered_file_returns_content — expected: 200 + correct bytes
RED serve_registered_file_correct_mime — expected: image/png content type
RED serve_unknown_token_returns_404 — expected: 404 for unknown token
GREEN register_file_returns_token
GREEN register_same_file_returns_same_token
GREEN register_missing_file_returns_404
GREEN register_empty_path_returns_400
GREEN serve_registered_file_returns_content
GREEN serve_registered_file_correct_mime
GREEN serve_unknown_token_returns_404
REFACTOR Pass 1 — Ousterhout: no Red Flags, code follows existing patterns
REFACTOR Pass 2 — ARC names: all names pass misunderstanding test
REFACTOR Pass 3 — ARC expression: guard clauses in place, no restating comments
