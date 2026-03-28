READ livery/CLAUDE-base.md
READ CLAUDE.md
READ ARCHITECTURE.md — §vitrine-server, ADR-003, ADR-004, ADR-007
READ SPEC.md — §Asset Bundling, §Workspace Structure
READ SESSIONS.md — Session 1 entry
READ crates/vitrine-server/src/lib.rs (current state)
READ crates/vitrine-server/Cargo.toml (current state)
READ assets/ directory listing
DECISION  Asset files: viewer.html loads OSD and bridge.js from /assets/ paths;
          bridge.js stubs handleCommand and sendEvent; viewer.css uses dark bg
          with 100vw x 100vh viewer div and corner status overlay
DECISION  ServerConfig holds image_directory (PathBuf) for raw image endpoint;
          ServerHandle holds port, shutdown sender, and JoinHandle;
          ServerError uses thiserror with Bind and Shutdown variants
DECISION  Use reqwest as test HTTP client (dev-dependency) for integration tests
          in #[cfg(test)] mod tests inside lib.rs
RED   start_returns_handle_with_nonzero_port
      — expected: compile error, missing types and start function
GREEN start_returns_handle_with_nonzero_port
RED   health_endpoint_returns_ok
      — expected: 404 or connection refused, no routes defined yet
GREEN health_endpoint_returns_ok
RED   raw_endpoint_serves_image_file_with_content_type
      — expected: 404, no /raw route exists
RED   raw_endpoint_returns_404_for_missing_file
      — expected: 404 (correct behavior, but route missing)
RED   raw_endpoint_rejects_path_traversal
      — expected: 400, no route to reject it
GREEN raw_endpoint_serves_image_file_with_content_type
GREEN raw_endpoint_returns_404_for_missing_file
GREEN raw_endpoint_rejects_path_traversal
GREEN raw_endpoint_serves_png_with_correct_content_type
GREEN raw_endpoint_rejects_path_traversal_with_slash
RED   assets_endpoint_serves_viewer_html
      — expected: 404, no /assets route exists
RED   assets_endpoint_serves_openseadragon_js
      — expected: 404, no /assets route exists
RED   assets_endpoint_serves_button_sprite_png
      — expected: 404, no /assets route exists
GREEN assets_endpoint_serves_viewer_html
GREEN assets_endpoint_serves_openseadragon_js
GREEN assets_endpoint_serves_button_sprite_png
GREEN assets_endpoint_returns_404_for_unknown_asset
RED   shutdown_stops_server_from_accepting_requests
      — expected: connection refused after shutdown
GREEN shutdown_stops_server_from_accepting_requests
REFACTOR Pass 1 — Ousterhout: checked all 13 Red Flags; no issues found;
         module is deep (3-function public interface hiding axum, routing,
         embedded assets, graceful shutdown)
REFACTOR Pass 2 — ARC names: all names pass misunderstanding test;
         has_traversal boolean reads as assertion; mime_for_extension
         descriptive; no banned words found
REFACTOR Pass 3 — ARC expression: removed unnecessary SocketAddr type
         annotation; all comments are decision comments not restating;
         guard clauses already used in serve_raw_file
GATE  cargo fmt --check — PASS
GATE  cargo clippy --workspace -- -D warnings — PASS
GATE  cargo test --workspace — PASS (57 tests: 45 vitrine-types, 12 vitrine-server)
GATE  RUSTDOCFLAGS="-D missing_docs" cargo doc --no-deps — PASS
GATE  livery/bin/lint-rules — PASS (0 violations)
GATE  livery/bin/prism check . --strict — PASS
GATE  livery/bin/refactor-check — PASS
GATE  livery/bin/tdd-audit — PASS (with warnings from prior session commits)
GATE  livery/bin/commit-check — FAIL (prior session commits lack format; this
      session's commits will follow format)
