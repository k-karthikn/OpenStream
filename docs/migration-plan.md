# Migration plan: eiga-cli → OpenStream

## 0. Progress

Update this checklist after each coherent commit. `docs/feature-plan.md` has the detailed task
table (`RE-*`, `API-*`, `SB-*`, ...).

- [x] Phase 0 — repo scaffold and plan
- [x] Phase 1 — Rust core foundation
- [x] Phase 2 — Extensions workspace and port (v0.1 default recipes bundled; one source deferred)
- [x] Phase 3 — FRB bridge + Flutter app shell
- [x] Phase 4 — Platform hardening and packaging (Linux/Android local builds; Windows CI; iOS build config deferred)
- [x] Phase 5 — Release polish (v0.1.0 ready; CHANGELOG, README, boundary check, version script)

Phase 1 progress

- [x] Edition 2024 workspace, minimal core/bridge crates, fmt and Clippy configuration.
- [x] Initial API types, extension registry and traits, typed flow outcomes, recipe schema v1
  and serialization/contract tests.
- [x] Initial configuration, paths, concurrent search and handoff decisions with tests.
- [x] Compiled extension registration, selection and search integration tests.
- [x] Flutter shell, generated settings/search/resolve/choice bridge, responsive sidebar and
  Linux native packaging.
- [x] Offline recipe execution, fixture search/resolve integration, JSON cache, streaming
  download core and title matching parity gate.
- [x] Android native packaging and debug APK build. iOS build wiring is present and
  requires manual macOS verification (not in CI).
- [x] Recipe JSON schema decoding and schema/API/app version compatibility checks,
  with offline tests. The remaining RE-1 checks are still pending.
- [x] Initial aggregate search runtime resolves recipe dependencies, merges results
  and reports missing, disabled or failing dependencies. Offline tests cover nested
  aggregates and cycles. UI/bridge integration remains pending.
- [x] Flutter result filtering by source, year and title, with local sorting.
- [x] Direct media download bridge and Flutter download list, progress and cancellation
  for media without custom request headers. Device handoff still needs smoke testing.
- [x] Selected aggregates expand dependencies once, and search source status is
  visible in Flutter. Settings changes also update the running Rust configuration.
- [x] Platform build jobs and a manual verification checklist added. Linux release
  build verified locally. Other platform jobs require their respective runners.
- [x] Sidebar shows search selection and provides a visible enable/disable management
  action. Widget tests cover selection and state changes.
- [x] Core bundle registration accepts compiled extensions and embedded recipes,
  with offline registration tests. The companion bundle and app initialization
  integration remain pending.
- [x] Desktop release bundles can be archived for Linux and Windows in CI.
  Native installers and signing remain pending.
- [x] Search uses a responsive floating overlay with clear, cancel and keyboard
  submission. The idle hint opens search, active downloads have a shortcut, and
  search failures offer retry and source summaries.
- [x] Theme tests check text and accent-button contrast across both themes and
  all accent presets. Accent-button text color is selected by contrast.
- [x] Debian packaging and an Inno Setup installer definition are wired into
  desktop CI. The Debian package was inspected locally. Windows installer
  execution and signing remain to be verified.
- [x] RE-1: strict recipe manifest validator and limit constants (manifest size cap,
  schema/api/app version gates, id/updateUrl/host validation, regex/step/page/item caps).
- [x] RE-5: HTTP transport layer with HTTPS-only fetching and per-recipe host allowlist
  (including redirects), timeout/size caps, mock-transport tests.
- [x] RE-6: extension manager/store — add by URL, remove, enable/disable/select persistence,
  atomic writes, typed errors, unified registry (built-ins + installed + embedded).
- [x] RE-7: update check/apply with rollback.
- [x] RE-8: bundle contract and seeding embedded default recipes so the app does not start
  with an empty registry.
- [x] RE-4: aggregate/dependency recipes, including missing-requires state surfaced in the
  manager and bridge and enforced when selecting an extension for search.
- [x] Bridge + Flutter wiring for extension management, updates, and download UI: add-by-URL,
  enable/select, remove with confirmation, update check/apply, built-in protections, per-row
  busy/error state and missing-requires handling (`docs/feature-plan.md` API/SB/RS/RV tasks).

**Next task:** All v0.1 phases (0–5) are complete. Post-v0.1 follow-ups: run manual iOS macOS
builds and hardware smoke checks from `docs/manual-verification.md`, consider code
signing/store metadata, and revisit deferred external-sidecar sources only if a native
Rust/HTTP approach is viable.

Decisions recorded 2027-01-02
- `RE-8` complete: `openstream-bridge` pins `openstream-extensions-bundle` rev `47d3c66` and
  seeds all embedded default recipes on first run; verified by
  `fresh_install_seeds_bundle_defaults`.
- `QA-8` complete: `scripts/check-boundaries.py` enforces UI/FRB layering, workspace
  `unsafe_code = "forbid"`, no sidecar invocations, and dynamic source-neutrality checks
  against `openstream-extensions/recipes/` (without embedding source names in this repo);
  wired into `.github/workflows/verify.yml`.
- Phase 4 platform evidence: Linux release build + desktop archive + `.deb` package and
  Android build verified locally; Android build and Windows bundle/archive/Inno Setup
  installer passed Verify CI (runs 53320909209 and 53322391348). iOS build config remains
  for manual macOS verification and is not in CI.
- Phase 5 release polish: added `CHANGELOG.md`, updated `README.md` status, confirmed
  `scripts/bump-version.py` and `docs/releases.md`. Tagging/publishing is a separate manual
  release action.

Decisions recorded 2027-01-01
- Defer the optional developer CLI until the runtime needs a harness.
- Use the platform system directories for app data, cache and downloads. The bridge opens the
  extension manager and seeds the embedded default recipes from `openstream-extensions-bundle`
  on first run; user-added recipes are stored under `<data>/extensions/<id>/`.
- Use separate search and command registry namespaces. Choice continuations carry
  handler-owned JSON data, with choice IDs supplied on resume.
- Keep recipe steps as a tagged, typed vocabulary with named inputs and outputs. The
  runtime will interpret and validate step behavior as it is implemented.

Status: active implementation plan (docs approved 2027-01-01). Companion extension plan:
[`openstream-extensions/docs/migration-plan.md`](https://github.com/HaimiyaKurotsuki/openstream-extensions/blob/main/docs/migration-plan.md).

## 1. Scope and principles

- Old repositories (`eiga-cli`, `eiga-extensions`, `eiga-player`, `eiga-cli-rust`) stay untouched
  and become reference material. No in-place edits or force pushes.
- OpenStream is a fresh Flutter + Rust codebase; no Python runtime is embedded. Extensions
  use a hybrid model: **manifest/recipe extensions** (declarative JSON fetched by HTTPS URL
  and executed by a generic Rust recipe engine) are the primary runtime format and power
  add/update/remove/enable/disable in the sidebar; **compiled-in Rust built-ins** from
  `openstream-extensions` are the escape hatch for sources a recipe cannot express. No
  downloaded executable code or scripting runtime.
- The core stays source-neutral; source logic lives only in recipe manifests or compiled
  built-in crates in `openstream-extensions` (or in a URL the user adds). The core owns only
  generic schema/interpretation/management code.
- External players only. `eiga-player` is **not** migrated: no bundled player, webview, or
  torrent engine; playback/magnets go to the OS/external apps, direct HTTP(S) downloads are
  handled in Rust.
- Keep useful engineering rules from the old repos: small modular files, source-neutral core,
  offline tests, docs/tests updated with behavior, commit immediately after each coherent
  change, no rewriting published tags, boundary verification.
- Behavior-parity units (smart matching/ranking and other pure helpers ported from Python) are
  verified with `rust-anything` (record original behavior → replay against Rust → diff → gate).
  Its skill is vendored in `.agents/skills/rust-anything/` and its MCP server is wired for each
  agent (see `.agents/skills/README.md`); the CLI is installed locally with
  `cargo install rust-anything`. It is not a
  whole-app scaffolder here: the Flutter UI, external-player handoff, recipe engine, and
  extension manager are new code.

## 2. Component mapping

| Old (`eiga-cli` / `eiga-extensions` / `eiga-player`) | OpenStream |
|---|---|
| Python CLI bootstrap, rich output, interactive prompts | Flutter app + FRB bridge; typed GUI flows, no terminal prompts |
| Config v2 (source-neutral keys + `extensions.<id>`) | Rust core config schema v1; same neutral keys + `extensions.<id>`; optional one-time importer |
| Extension manifests/loader/registry/installer | Recipe manifest schema/validator + core recipe engine + extension manager/store (add by URL, update with rollback, remove, enable/disable, unified registry with compiled built-ins) |
| Python extension SDK (`eiga_cli.api`: types, scraper, crawl, resolve, matching, cache, remote, errors) | Rust `openstream-api` crate + core helpers (same capabilities, typed); recipe ops expose the same scrape/crawl/resolve/match capabilities declaratively |
| Global search fan-out/merge/coverage/dedupe/ranking/caps | Rust `openstream-core` search engine (parity tests) |
| Catalogue cache / remote JSON / retry / crawl concurrency | Rust core HTTP/cache layer |
| Smart title matching + native Rust spike | Rust matching module with golden-vector parity tests |
| Media handoff (player/yt-dlp/ffmpeg/browser/OS magnet) | Rust download manager (direct HTTP(S)) + Flutter OS/external-app handoff; no embedded player/torrent |
| `--print-url`, `explore`, extension commands/flags | FRB API operations + Flutter screens/flows (equivalent behavior where useful) |
| `self info/check-update/update/rollback/uninstall` | Removed; replaced by normal app/platform updates |
| Logging/console helpers | `tracing` logs + in-app diagnostics later |
| Boundary/verify scripts | Rust/clippy/fmt/test scripts + core neutrality check |
| `eiga-player` | Not migrated (external players only) |
| Python extensions in `eiga-extensions` | Mostly JSON recipe manifests (+ fixtures) in `openstream-extensions/recipes/`; compiled-in Rust built-in crates only where recipes cannot express the source (see its migration plan) |

## 3. Phased plan

### Phase 0 — Repo scaffold and plan (this change)

Deliverables:

- Both repositories initialized with README, `AGENTS.md`, MIT license, `.gitignore`,
  multi-agent project configs (skills + `rust-anything` MCP), architecture/migration docs, and
  project-local `.agents/skills/` with provenance.
- GitHub remotes created under `k-karthikn/OpenStream` and
  `HaimiyaKurotsuki/openstream-extensions`; initial scaffold pushed.

Acceptance: docs reviewed. Non-blocking open questions use the proposed/default option and are
recorded as decisions while implementing.

### Phase 1 — Rust core foundation

Deliverables:

- Cargo workspace with `openstream-api`, `openstream-core`, `openstream-bridge` (minimal),
  optional `openstream-dev-cli`; edition 2024, CI-ready rustfmt/clippy config.
- `openstream-api`: types, manifest, extension trait, registry, context helpers, errors,
  API version; typed flow/choice outcome design; recipe schema types.
- `openstream-core`: config + paths, HTTP client + scraper/crawl helpers, cache, matching
  (port + `rust-anything` record/diff/gate parity cases), search fan-out/merge/coverage,
  download manager core, handoff decisions, logging, **recipe engine** (schema validation,
  search/resolve/aggregate interpreters, host-allowlist + limit enforcement) and **extension
  manager/store** (add-by-URL, update with rollback, remove, enable/disable, unified registry
  with embedded default recipes + compiled built-ins).
- Test fixture extension (source-neutral), fixture recipe manifests, and fixture bundle +
  offline tests for recipe search/resolve/aggregate, manager add/update/rollback/remove
  (mock HTTP), cache, matching parity, downloads (mock transport), config.
- Boundary verification script and first GitHub Actions (fmt, clippy, test, doc).

Acceptance: `cargo test --workspace` green offline; clippy `-D warnings`; a fixture compiled
extension and a fixture recipe both search through fan-out and produce/consume `MediaRequest`;
a fixture recipe can be added by URL, updated (with rollback), disabled, and removed against a
mock HTTP transport; no source names in repo.

### Phase 2 — Extensions workspace and port

Tracked in `openstream-extensions/docs/migration-plan.md`.

- Create recipe workspace layout (`recipes/<id>/manifest.json` + fixtures + `catalog.json`)
  and the `openstream-extensions-bundle` crate (embeds default recipes + registers compiled
  built-ins); pin `openstream-api` for built-ins.
- Port extensions one at a time, fixtures/tests first (`rust-port` + `rust-anything` parity),
  starting with a vertical slice that exercises the recipe vocabulary (selectors, embedded
  JSON extraction, choices/grouping, fallbacks), then the remaining catalogue crawlers;
  aggregate/dependent sources after their dependencies; keep ids, options, capabilities, and
  settings keys compatible.
- Anything a recipe cannot express cleanly (for example sources needing an external
  `yt-dlp`-style engine, which mobile cannot ship) stays a compiled built-in crate or is
  deferred from v0.1 after investigating native HTTP alternatives; the recipe engine must not
  grow source-specific special cases.
- Publish canonical `updateUrl` per default manifest and `recipes/catalog.json` (Phase 2/5).

Acceptance: each ported source has offline fixture tests passing through the recipe harness
(or built-in contract tests), manifests validate against the schema, no prompts inside
search, and no core repo edits are required for source logic.

### Phase 3 — FRB bridge + Flutter app shell

Deliverables:

- Flutter app created with platforms `android,ios,windows,linux` only (proposed app id
  `dev.karthikn.openstream`).
- `flutter_rust_bridge.yaml` + generated bindings committed; bridge API: init (seeds
  embedded default recipes), search, flow/choices, downloads + progress stream, extension
  listing/info + add-by-URL/update/remove/enable/select/check-updates, app update check,
  settings.
- Flutter layers per architecture; single main screen + extension sidebar per
  [ux-spec.md](ux-spec.md), visual system per [design-system.md](design-system.md), tasks per
  [feature-plan.md](feature-plan.md): sidebar add-URL input, extension list select/unselect,
  long-press management action bar, pull-down update confirmation, idle "Tap here to search"
  hint with curly arrow, blurred floating search bar, results filters + filter input, resolve
  sheet, top-right app update confirmation.
- External handoff via OS (`url_launcher`/intents); no player dependency.
- Unit/widget/golden tests with fake repositories; local run on Linux desktop + Android
  emulator/device as available.

Acceptance: `flutter analyze` clean, `flutter test` green; end-to-end flow with fixture or
ported recipe extension on Linux desktop and Android: add extension by URL → select →
search → resolve → open externally / download, plus extension update confirmation and app
update confirmation.

### Phase 4 — Platform hardening and packaging

Deliverables:

- Platform integration: path_provider dirs, permissions/storage (Android scoped storage, iOS
  sandbox), desktop window/file handling, URL/magnet intent handoff, error/empty/loading UX.
- Optional one-time config import from old eiga-cli v2 on desktop.
- CI: Linux/Windows jobs, Android build; iOS build configuration kept for manual macOS runs.
- Manual smoke checklist per platform (`docs/manual-verification.md` once written).

Acceptance: builds on Linux/Windows/Android verified (iOS build configuration pending manual
macOS verification); smoke checklist passes; no regressions in core/ext tests.

### Phase 5 — Release polish

Deliverables: versioning script/tags, changelog/release notes, packaging/installers for
Windows/Linux, store-ready Android/iOS metadata later, docs refresh, optional archive of old
repos only if explicitly requested.

## 4. v0.1 definition of done

- Global search across all enabled/selected extensions (recipes + built-ins) with coverage
  statuses, dedupe, ranking, caps.
- Extension sidebar: add recipe by URL, select/unselect, long-press manage actions
  (update/enable-disable/remove; built-ins non-removable), pull-down update check with
  confirmation, rollback on failed update.
- Resolve + choose release/quality via GUI flow, then open externally or download direct media.
- Downloads with progress/cancel and safe paths; theme/accent/settings sheets.
- Works on Android, iOS, Windows, Linux (Android/Windows CI builds passed; iOS build config
  pending manual macOS verification; manual smoke on available hardware).
- Core repo source-neutral; recipes and built-ins live only in `openstream-extensions`.
- Offline tests green in both repos; CI running.

## 5. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| GUI flow API for old interactive commands is underspecified | Porting commands blocks Phase 2 | Design typed choice/continuation outcome in Phase 1 before porting commands; start with non-interactive search providers |
| Extensions needing `yt-dlp`/`ffmpeg` binaries (mobile cannot ship sidecars) | Some catalogues cannot work on mobile as-is | Prefer native Rust HTTP/parsing; otherwise mark desktop-only or defer from v0.1 (decide in Phase 2) |
| External players cannot forward Referer/Cookie headers | Some resolved URLs fail in OS players | Show clear limitation; prefer downloads where supported; optional future installed-player picker with header support |
| Site changes/domain rotation | Extensions break | Keep domains/endpoints in recipe defaults/settings; recipes update from `updateUrl` without an app release; keep lab probes optional/manual; built-ins update via app releases |
| Recipe schema ceiling (sources needing complex logic) | Some sources cannot be recipes | Keep op vocabulary tight; use compiled built-ins as the escape hatch; no source-specific core code |
| Untrusted recipe manifests from URLs | Security/privacy risk | Strict schema/size/step limits, HTTPS only, host allowlist enforced in core HTTP (incl. redirects), no executable content, version/app compatibility gates, rollback, optional hash/signature pinning later |
| Recipe update URLs drift/break | Updates fail or stall | Prefer canonical tagged manifests in `openstream-extensions`; failed update keeps installed version and reports typed error; app releases can refresh embedded default recipes |
| Built-ins/cross-repo pinning friction | Build breakage | Pin git tag/rev + commit Cargo.lock; document path override; CI verifies both repos together |
| iOS cannot be built on this Linux machine | Unverified iOS | Keep code platform-neutral; build config ready for manual macOS verification; smoke later on real hardware/macOS |
| Config/behavior drift from old CLI | User confusion | Optional importer for neutral config keys; docs mapping; parity fixtures for extension behavior |

## 6. Immediate next step after review

Phase 1: create the Rust workspace and `openstream-api` types/contract, recipe schema v1 +
fixture recipe + extension manager/store tests, and fixture compiled-extension tests. Do not
start the Flutter app until the core contract, recipe schema, and flow shape are approved.
