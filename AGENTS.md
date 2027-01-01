# AGENTS.md — OpenStream

Cross-platform media discovery and resolution app: Flutter frontend, Rust backend embedded
through `flutter_rust_bridge`. Primary targets are Android, iOS, Windows, and Linux
(macOS/web/TV are later). The app does not bundle a player, webview, or torrent engine:
playback and magnets are handed to the OS / external apps, while direct HTTP(S) downloads
are managed by the Rust core.

The core is source-neutral. Site/catalogue logic lives in declarative recipe manifests and
compiled built-in Rust crates in the separate `openstream-extensions` repository (or in a
recipe URL the user adds); this repository owns the public extension API, recipe schema and
engine, extension manager/store, core runtime, bridge, and Flutter UI.

## Status

Docs approved, implementation active. Phase 0 (scaffold + plans) is done; the plan is
`docs/migration-plan.md` and the progress checklist at its top says what is next. The Rust workspace and initial API contract are in place; keep docs/config changes committed
and update these rules as the layout lands.

## Starting work

- When the user says to start, continue, or follow the migration plan, don't ask which task
  to do. Read `docs/migration-plan.md`, take the first unchecked progress item (or its
  "Next task" line), and implement it.
- For non-blocking open questions, pick the proposed/default option, record the decision in
  the plan, and keep going. Stop only for a genuinely blocking choice (missing credentials,
  destructive action, or conflicting user instructions).
- Recipe manifest validation, HTTPS-only fetching, host allowlists, size/step limits, atomic
  install, and rollback are required defensive input handling. Implement them as normal
  engineering work with offline tests; do not defer them.

## Planned layout

- `rust/crates/openstream-api/` — public extension contract: types, manifest, extension
  trait, context helpers, errors, API version, recipe schema types.
- `rust/crates/openstream-core/` — config, HTTP/scraper/crawl helpers, cache, matching,
  search fan-out/merge, recipe engine (validation + interpreters + host-allowlist limits),
  extension manager/store (add-by-URL, update/rollback, remove, enable/disable, unified
  registry with embedded default recipes), download manager, media handoff decisions.
- `rust/crates/openstream-bridge/` — `flutter_rust_bridge` API surface and DTOs; links the
  generic `openstream-extensions-bundle` crate (built-ins + embedded default recipes). No
  site names.
- `rust/crates/openstream-dev-cli/` — optional developer harness (decide in Phase 1).
- `lib/` — Flutter app; `test/`, `integration_test/`.
- `android/`, `ios/`, `linux/`, `windows/` — Flutter platform projects (created in Phase 3).
- `scripts/` — boundary checks, codegen checks, release helpers.
- `.agents/skills/` — project-local vendored AI skills (see `.agents/skills/README.md`).

## Rules

### Boundaries

- **Core stays source-neutral:** no site names, selectors, domains, endpoints, or provider
  logic in `rust/`, `lib/`, `config/`, `tests/`, `scripts/`, or `docs/`. Vendored
  third-party skills under `.agents/skills/` are exempt. Source-specific code belongs in
  `openstream-extensions`.
- Extensions return typed results (`SearchResult`, `MediaRequest`, flow outcomes); core
  owns resolution, download, and OS handoff. Extensions never call download/player internals.
- The app has **no built-in player, webview, or torrent engine**. Playback/magnets are
  handed to external apps; `yt-dlp`/`ffmpeg` are never required on mobile. Direct HTTP(S)
  downloads belong to the Rust download manager.
- **Never execute downloaded code.** Recipe manifests from URLs are untrusted data: strict
  schema/size/step validation, HTTPS only, per-recipe host allowlist enforced in the core HTTP
  client (including redirects), no filesystem writes, version/app compatibility gates, and
  rollback on update. Compiled built-ins are the only code path, linked from the bundle crate.
- Never copy Python `eiga_cli` provider code into this repo. Port generic behavior and recipe
  ops into Rust with tests; `eiga-cli` and `eiga-player` are reference-only repositories.
- Keep config source-neutral: per-extension settings live under `extensions.<id>` or in the
  extension manifest/defaults.

### Rust

- Workspace, edition 2024. Keep files small and modular: split modules past roughly 300 lines
  or when they mix responsibilities.
- Run `cargo fmt`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo test --workspace`, and `cargo doc --no-deps` for library crates before claiming done.
- Prefer explicit error types (`thiserror`) at boundaries; no `unwrap`/`expect`/panics in
  production paths. Keep `#![forbid(unsafe_code)]` unless a documented FFI need requires an
  exception.
- HTTP uses `reqwest` + rustls (mobile-friendly), HTTPS only, bounded timeouts, retry on
  transient 429/5xx, conservative crawl concurrency.
- Tests stay offline: inject/mock HTTP and fixtures; never contact live sites in default tests.
- Do not add speculative abstractions or compatibility shims for Python internals.
- **Python → Rust parity units** (smart matching/ranking and any pure helpers ported from the
  old CLI) use the `rust-anything` workflow and MCP server: record the original's behavior on
  fixtures/cases, replay the same inputs against Rust, diff, and pass `gate` before calling the
  unit done. The CLI is a local prerequisite (`cargo install rust-anything`); the skill is
  vendored in `.agents/skills/rust-anything/` and the MCP server is wired for every agent (see
  `.agents/skills/README.md`). OpenStream's Flutter UI and external-player handoff are new
  behavior, not a line-by-line port — do not force them through `rust-anything whole-app`.

### Flutter / bridge

- Follow the layered UI / Logic / Data architecture from the Flutter skills. Widgets never
  call `flutter_rust_bridge` directly; features call repositories in their Data layer.
- Use the generated bindings under `lib/src/rust/`; never hand-edit generated files. Run
  `flutter_rust_bridge_codegen generate` after changing bridge APIs and commit the output.
- Keep mobile + desktop responsive (Android, iOS, Windows, Linux). Breakage on any primary
  platform is a blocker. Tests stay offline with fake repositories/bridge.
- Run `flutter analyze`, `dart format --output=none --set-exit-if-changed .`, and
  `flutter test` once the app exists.

### Workflow

- Update docs and tests whenever behavior changes. Update the architecture/migration plan
  when a design decision changes.
- Don't overwrite unrelated uncommitted files.
- Commit immediately after every coherent change with a short descriptive message
  (`feat(core): ...`, `fix(app): ...`). Don't rewrite published tags or force-push.
- Version bumps go through a script once added; keep `EXTENSION_API_VERSION` separate from
  the app version.
- `task-manager/` (when present) has its own `SKILL.md` workflow; touch it only when asked.
- AI workflow uses project-local skills only. Canonical instructions are in `AGENTS.md`
  (`CLAUDE.md` and `GEMINI.md` import it; `.github/copilot-instructions.md` points to it).
  Skills live in `.agents/skills/` (read by OpenCode, Codex, Antigravity, Cursor, Gemini CLI,
  and Copilot; `.claude/skills` and `.github/skills` symlink to it). Keep MCP server entries in
  `opencode.json`, `.mcp.json`, `.codex/config.toml`, `.agents/mcp_config.json`,
  `.cursor/mcp.json`, and `.gemini/settings.json` in sync. Update `PROVENANCE.md` when
  adding/replacing a skill and never edit global skill copies for this repo's work.

## Verify

Run Rust commands from `rust/`. Flutter commands apply once the app exists:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
flutter analyze
flutter test
```

Reference docs: `docs/architecture.md`, `docs/design-system.md`, `docs/ux-spec.md`,
`docs/feature-plan.md`, `docs/migration-plan.md`.
