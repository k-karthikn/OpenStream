# Migration plan: eiga-cli → OpenStream

Status: **proposal for review**. Date: 2027-01-01. Companion extension plan:
[`openstream-extensions/docs/migration-plan.md`](https://github.com/HaimiyaKurotsuki/openstream-extensions/blob/main/docs/migration-plan.md)
(not yet live until the extensions repo is pushed).

## 1. Scope and principles

- Old repositories (`eiga-cli`, `eiga-extensions`, `eiga-player`, `eiga-cli-rust`) stay untouched
  and become reference material. No in-place edits or force pushes.
- OpenStream is a fresh Flutter + Rust codebase; no Python runtime is embedded and no runtime
  extension installation/update is carried over.
- The core stays source-neutral; source extensions are ported to Rust crates in
  `openstream-extensions`, compiled into the app.
- External players only. `eiga-player` is **not** migrated: no bundled player, webview, or
  torrent engine; playback/magnets go to the OS/external apps, direct HTTP(S) downloads are
  handled in Rust.
- Keep useful engineering rules from the old repos: small modular files, source-neutral core,
  offline tests, docs/tests updated with behavior, commit immediately after each coherent
  change, no rewriting published tags, boundary verification.
- Behavior-parity units (smart matching/ranking and other pure helpers ported from Python) are
  verified with `rust-anything` (record original behavior → replay against Rust → diff → gate).
  Its skill is vendored in `.agents/skills/rust-anything/` and its MCP server is wired in
  `opencode.json`; the CLI is installed locally with `cargo install rust-anything`. It is not a
  whole-app scaffolder here: the Flutter UI, external-player handoff, and compiled extension
  architecture are new code.

## 2. Component mapping

| Old (`eiga-cli` / `eiga-extensions` / `eiga-player`) | OpenStream |
|---|---|
| Python CLI bootstrap, rich output, interactive prompts | Flutter app + FRB bridge; typed GUI flows, no terminal prompts |
| Config v2 (source-neutral keys + `extensions.<id>`) | Rust core config schema v1; same neutral keys + `extensions.<id>`; optional one-time importer |
| Extension manifests/loader/registry/installer | Compiled-in Rust crates + `openstream-api` registry; install/update/remove/verify removed (app updates ship extensions) |
| Python extension SDK (`eiga_cli.api`: types, scraper, crawl, resolve, matching, cache, remote, errors) | Rust `openstream-api` crate + core helpers (same capabilities, typed) |
| Global search fan-out/merge/coverage/dedupe/ranking/caps | Rust `openstream-core` search engine (parity tests) |
| Catalogue cache / remote JSON / retry / crawl concurrency | Rust core HTTP/cache layer |
| Smart title matching + native Rust spike | Rust matching module with golden-vector parity tests |
| Media handoff (player/yt-dlp/ffmpeg/browser/OS magnet) | Rust download manager (direct HTTP(S)) + Flutter OS/external-app handoff; no embedded player/torrent |
| `--print-url`, `explore`, extension commands/flags | FRB API operations + Flutter screens/flows (equivalent behavior where useful) |
| `self info/check-update/update/rollback/uninstall` | Removed; replaced by normal app/platform updates |
| Logging/console helpers | `tracing` logs + in-app diagnostics later |
| Boundary/verify scripts | Rust/clippy/fmt/test scripts + core neutrality check |
| `eiga-player` | Not migrated (external players only) |
| Python extensions in `eiga-extensions` | Rust extension crates in `openstream-extensions` (see its migration plan) |

## 3. Phased plan

### Phase 0 — Repo scaffold and plan (this change)

Deliverables:

- Both repositories initialized with README, `AGENTS.md`, MIT license, `.gitignore`,
  `opencode.json`, architecture/migration docs, and project-local `.agents/skills/` with
  provenance.
- GitHub remotes created under `k-karthikn/OpenStream` and
  `HaimiyaKurotsuki/openstream-extensions`; initial scaffold pushed.

Acceptance: docs reviewed and open questions below resolved/acknowledged before Phase 1.

### Phase 1 — Rust core foundation

Deliverables:

- Cargo workspace with `openstream-api`, `openstream-core`, `openstream-bridge` (minimal),
  optional `openstream-dev-cli`; edition 2024, CI-ready rustfmt/clippy config.
- `openstream-api`: types, manifest, extension trait, registry, context helpers, errors,
  API version; typed flow/choice outcome design.
- `openstream-core`: config + paths, HTTP client + scraper/crawl helpers, cache, matching
  (port + `rust-anything` record/diff/gate parity cases), search fan-out/merge/coverage,
  download manager core, handoff decisions, logging.
- Test fixture extension (source-neutral) + offline tests for search, resolve, cache,
  matching parity, downloads (mock transport), config.
- Boundary verification script and first GitHub Actions (fmt, clippy, test, doc).

Acceptance: `cargo test --workspace` green offline; clippy `-D warnings`; fixture extension
searches through fan-out and produces/consumes `MediaRequest`; no source names in repo.

### Phase 2 — Extensions workspace and port

Tracked in `openstream-extensions/docs/migration-plan.md`.

- Create workspace + `openstream-extensions-bundle`; pin `openstream-api`.
- Port extensions one at a time, tests/fixtures first (`rust-port`), starting with a single
  provider vertical slice, then the rest; keep ids, options, provider capabilities, and
  settings keys compatible.
- `dubbed`-style aggregate/dependent extension after its dependencies.
- Investigate/defer any extension that depends on an external `yt-dlp` binary; mobile cannot
  ship that sidecar, so either replace with native HTTP resolution or defer it from v0.1.

Acceptance: each ported extension passes offline parity tests and a shared contract test;
no prompts inside search; no core repo edits required for source logic.

### Phase 3 — FRB bridge + Flutter app shell

Deliverables:

- Flutter app created with platforms `android,ios,windows,linux` only (proposed app id
  `dev.karthikn.openstream`).
- `flutter_rust_bridge.yaml` + generated bindings committed; bridge API: init, search,
  flow/choices, downloads + progress stream, extensions list/info, settings.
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
ported extension: search → select → resolve → open externally / download on Linux desktop and
Android.

### Phase 4 — Platform hardening and packaging

Deliverables:

- Platform integration: path_provider dirs, permissions/storage (Android scoped storage, iOS
  sandbox), desktop window/file handling, URL/magnet intent handoff, error/empty/loading UX.
- Optional one-time config import from old eiga-cli v2 on desktop.
- CI: Linux/Windows jobs, Android build; iOS build job prepared for a macOS runner.
- Manual smoke checklist per platform (`docs/manual-verification.md` once written).

Acceptance: builds on all four primary platforms (iOS build verified on macOS hardware/CI);
smoke checklist passes; no regressions in core/ext tests.

### Phase 5 — Release polish

Deliverables: versioning script/tags, changelog/release notes, packaging/installers for
Windows/Linux, store-ready Android/iOS metadata later, docs refresh, optional archive of old
repos only if explicitly requested.

## 4. v0.1 definition of done

- Global search across all ported extensions with coverage statuses, dedupe, ranking, caps.
- Resolve + choose release/quality via GUI flow, then open externally or download direct media.
- Downloads with progress/cancel and safe paths; settings + read-only extension info.
- Works on Android, iOS, Windows, Linux (iOS build verified on macOS CI; manual smoke on
  available hardware).
- Core repo source-neutral; extensions live only in `openstream-extensions`.
- Offline tests green in both repos; CI running.

## 5. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| GUI flow API for old interactive commands is underspecified | Porting commands blocks Phase 2 | Design typed choice/continuation outcome in Phase 1 before porting commands; start with non-interactive search providers |
| Extensions needing `yt-dlp`/`ffmpeg` binaries (mobile cannot ship sidecars) | Some catalogues cannot work on mobile as-is | Prefer native Rust HTTP/parsing; otherwise mark desktop-only or defer from v0.1 (decide in Phase 2) |
| External players cannot forward Referer/Cookie headers | Some resolved URLs fail in OS players | Show clear limitation; prefer downloads where supported; optional future installed-player picker with header support |
| Site changes/domain rotation | Extensions break | Keep domains/endpoints in extension defaults/settings; keep lab probes optional/manual; app releases update extensions |
| Compiled-in extensions require app release | Slower extension fixes | Accept for v0.1; keep extension crate versions visible; revisit dynamic loading only if truly needed |
| Cross-repo Cargo pinning/local co-dev friction | Build breakage | Pin git tag/rev + commit Cargo.lock; document path override; CI verifies both repos together |
| iOS cannot be built on this Linux machine | Unverified iOS | Keep code platform-neutral; add macOS CI runner; smoke later on real hardware/macOS |
| Config/behavior drift from old CLI | User confusion | Optional importer for neutral config keys; docs mapping; parity fixtures for extension behavior |

## 6. Immediate next step after review

Phase 1: create the Rust workspace and `openstream-api` types/contract + fixture extension
tests. Do not start the Flutter app until the core contract and flow shape are approved.
