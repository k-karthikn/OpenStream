# OpenStream architecture (proposed)

Status: **proposal for review — not implemented**. Date: 2027-01-01.

## 1. Goals and fixed decisions

OpenStream replaces `eiga-cli` with a graphical, cross-platform app. Decisions already made:

- **Frontend:** Flutter. **Backend:** Rust, embedded in the app through `flutter_rust_bridge` (FRB 2.x).
- **Primary platforms:** Android, iOS, Windows, Linux. macOS, web, and TV come later; only the
  four primary platform folders are created in the first pass.
- **Extensions:** Rust crates in the separate `openstream-extensions` repository, compiled and
  linked into the app. No Python runtime, no runtime install/update of extensions.
- **Playback:** external players only. No bundled player, media engine, webview, or torrent
  engine. URLs/magnets are handed to the OS or installed apps; direct HTTP(S) downloads are
  handled by Rust.
- **Source-neutral core:** site names, selectors, domains, endpoints, and source logic live only
  in the extensions repository.
- **Repositories:** `k-karthikn/OpenStream` (this repo) and
  `HaimiyaKurotsuki/openstream-extensions`. Old `eiga-cli`, `eiga-extensions`, and `eiga-player`
  repositories stay untouched.

### Non-goals

- Re-implementing terminal prompts, a TUI, or the old `self update` / extension installer.
- In-app torrent streaming or media playback.
- Runtime extension marketplaces, scripting runtimes, or dynamic native libraries.
- macOS/web/TV support in the first release (the architecture must not block them later).

## 2. System overview

```text
┌────────────────────────────────────────────────────────────┐
│ Flutter app (Android / iOS / Windows / Linux)              │
│  presentation  ──  logic (state)  ──  data (repositories)  │
└───────────────────────────┬────────────────────────────────┘
                            │ generated FRB bindings (Futures / Streams)
┌───────────────────────────▼────────────────────────────────┐
│ openstream-bridge                                          │
│  FRB API surface, DTO mapping, event streams, cancellation │
├───────────────────────────┬────────────────────────────────┤
│ openstream-core           │ openstream-extensions-bundle   │
│  config, HTTP/scraper,    │  (external repo) registers     │
│  cache, matching, search  │  every compiled extension      │
│  fan-out, downloads,      └───────────────┬────────────────┘
│  handoff decisions        │               │
│           │               │    extension crates (site logic)
│           ▼               │               │
│ openstream-api ◄──────────┴───────────────┘
│  extension contract, shared types, context helpers            │
└────────────────────────────────────────────────────────────┘
```

Dependency direction is strict:

- `openstream-api` depends on no other OpenStream crate.
- `openstream-core` depends on `openstream-api`, never on concrete extensions.
- Extension crates depend only on `openstream-api`.
- Only `openstream-bridge` (the app composition root) depends on both `openstream-core` and
  the generic `openstream-extensions-bundle` crate from the extensions repository.

## 3. Repository layout

### 3.1 This repository (`OpenStream`)

Flutter uses the repository root as the app package; the Rust workspace lives in `rust/`.

```text
OpenStream/
├── pubspec.yaml                 # Flutter app package (Phase 3)
├── lib/                         # Flutter app
│   ├── app/                     # bootstrap, router, theme
│   ├── features/                # search, results, downloads, extensions, settings, about
│   ├── core/                    # shared widgets, tokens, formatting, errors
│   └── src/rust/                # FRB generated Dart bindings (do not edit)
├── test/                        # unit + widget tests
├── integration_test/
├── android/ ios/ linux/ windows/  # only the four primary platforms
├── flutter_rust_bridge.yaml
├── rust/
│   ├── Cargo.toml               # workspace
│   └── crates/
│       ├── openstream-api/
│       ├── openstream-core/
│       ├── openstream-bridge/   # crate-type cdylib/staticlib for FRB
│       └── openstream-dev-cli/  # optional developer harness (not shipped)
├── scripts/                     # boundary checks, codegen checks, release helpers
├── docs/
├── .agents/skills/              # project-local AI skills (see README there)
└── AGENTS.md
```

### 3.2 Extensions repository (`openstream-extensions`)

```text
openstream-extensions/
├── Cargo.toml                   # workspace
├── crates/
│   ├── openstream-extensions-bundle/   # registers every extension
│   └── openstream-ext-<id>/            # one crate per source extension + tests
├── docs/
│   ├── migration-plan.md
│   └── notes/                   # source research notes kept if still relevant
└── .agents/skills/
```

### 3.3 Linking compiled-in extensions

- `openstream-bridge` depends on `openstream-extensions-bundle` via a **pinned git tag/rev**
  in `Cargo.toml`; `Cargo.lock` is committed for reproducible app builds.
- For local co-development of both repos, use a path override (documented command or an
  untracked `.cargo/config.toml`); CI and releases use the pinned git reference.
- No extension crate names or identifiers appear in `openstream-core`, `openstream-api`, or
  project docs; only the generic bundle crate is referenced.
- Consequence: shipping an extension update requires an app release. The Extensions screen is
  read-only (list installed compiled extensions + metadata).

## 4. Extension API (`openstream-api`)

The Rust replacement for `eiga_cli.api` (API 1.1). Source-neutral and semver-versioned with
`EXTENSION_API_VERSION = "1.0"` (or equivalent constant), independent of the app version.

Core types (serde-friendly where useful for bridge/API tests):

- `Link { title, url, referer }`
- `SearchResult { title, url, source, referer, year, kind, score }`
- `Page { url, body, media_type, disposition, is_media, is_hls }`
- `MediaRequest { url, title, referer, kind: MediaKind::{Media, Stream, Magnet}, fallbacks, headers, filename }`
- `RequestOptions` (convenience only)
- `SearchCapabilities { supports, year_mode, aggregate }`, `year_mode ∈ {none, text, catalogue, filter}`
- Error enum (`Scrape`, `NoResults`, `Extension`, `ApiMismatch`, `Cancelled`, `Http`, …)

Extension contract:

- An `Extension` manifest describes id, name, version, required API range, description, and
  default settings; ids match `[a-z0-9][a-z0-9_-]*`.
- Registration adds command handlers and/or search providers (separate namespaces; same id
  allowed in both, matching the old API).
- **Search providers** are non-interactive: `search(ctx, query, year) -> Result<Vec<SearchResult>, ExtError>`;
  optional `resolve(ctx, result) -> Result<Option<MediaRequest>, ExtError>`. A failed source
  is reported as coverage data, never blocks other sources.
- **Command handlers** replace terminal commands with typed, GUI-compatible outcomes. Instead
  of printing prompts, a handler returns a flow outcome such as
  `Ready(MediaRequest)` / `Choice(ChoicePrompt, options, continuation)` / `Cancelled`.
  Flutter renders choices; core resumes the flow with the selected option. Exact shape is an
  open review item for Phase 1, but the contract is: extensions never read stdin/stdout.
- **Context (`ctx`)** offers:
  - `http`: shared `reqwest` client (rustls), default headers/timeouts;
  - `scraper`: fetch/parse/select helpers, link/entry/latest helpers, crawl/catalogue helpers;
  - `cache`: namespaced TTL cache for catalogue and remote JSON;
  - `settings`: manifest defaults merged with user config `extensions.<id>`;
  - `data_dir` / `cache_dir`, logging, and `extensions.get(id)` for extension dependencies.
- Shared helpers ported from the old SDK: `match_score`/smart matching, `resolve_chain` /
  `resolve_all`, crawl helpers, and remote JSON fetching with validation.
- Rules: HTTPS URLs, no download/player calls from extensions, no source-specific settings
  in core config.

## 5. Core runtime (`openstream-core`)

Modules (split further once code exists):

- **Config & paths:** JSON config (`schema_version: 1`) with `download_path`, `headers`,
  `cache_ttl_seconds`, `search { per_source, max_results, matching, crawl_concurrency }`, and
  `extensions: { <id>: { ... } }`. Flutter supplies app support/cache/download directories
  (from `path_provider`); Rust owns reading/writing config atomically. Optional one-time
  importer for old `eiga-cli` config v2 maps neutral keys and `extensions.<id>` settings.
- **HTTP/scraper layer:** `reqwest` + rustls client, conservative timeouts, HTTPS-only
  policy, retry on transient 429/5xx, crawl concurrency cap (default 4, max 16). Scraper
  helpers via `scraper`/CSS selectors, shared with extensions through `openstream-api`.
- **Matching:** Rust port of smart/strict title matching (`normalize_text`, `compact_text`,
  token/typo tolerance) with golden-vector parity tests generated from the old Python
  implementation. The old `eiga-cli-rust` spike is reference only; new code is clean.
- **Cache:** namespaced file-based JSON cache under the app cache dir, keyed by namespace+key
  with TTL. No database requirement for v0.1; revisit if querying needs grow.
- **Search fan-out/merge:** port of the old explore engine: one concurrent task per
  non-aggregate provider, per-source timeout, coverage statuses (`ok`, `timeout`, `error`),
  flat `[source] title` results, dedupe by URL, deterministic ranking/score tiebreak, caps,
  and truncation stats.
- **Download manager:** direct HTTP(S) media downloads via `reqwest` streaming to the download
  directory, with progress events, cancellation, safe filenames, `.part` temp files, and
  atomic rename. No HLS muxing, torrent engine, DRM, or JS execution in-app; such requests are
  handed to external apps or reported as unsupported for download.
- **Handoff decisions:** `MediaRequest.kind` determines the action: direct media may be
  downloaded or handed off; streams/embed pages and magnets are handed off to the OS/browser/
  external app. Core returns a `HandoffTarget`; Flutter performs the platform launch.
- **Logging/diagnostics:** `tracing` to stderr/file with sensitive header/cookie redaction;
  in-app log viewer later.
- **Boundary verification:** script (port of the old neutrality check idea) plus review to keep
  concrete source names/domains out of this repository.

## 6. Bridge (`openstream-bridge`) and Flutter app

### 6.1 FRB API surface

- Initialization: `init(paths: AppPaths, config_overrides?)` called once at app start.
- Queries: `search(query, year?) -> SearchResponse { results, coverage, truncated? }`,
  extension listing/info, settings read/update, download list.
- Flows: start a command/search-resolve flow → returns either a resolved request or a choice
  prompt; `continue_flow(token, choice_id)`; `cancel_flow(token)`.
- Actions: `start_download(request_id/MediaRequest)`, `cancel_download(id)`; progress and
  completion delivered through FRB streams (`Stream<DownloadEvent>`), search progress optional.
- Pure Rust DTOs in the bridge crate (kept separate from `openstream-api` types for versioning
  and FRB ergonomics); errors mapped to typed user-facing error codes + message.
- Generated Rust/Dart bindings are committed and never hand-edited; regenerate with
  `flutter_rust_bridge_codegen generate` after API changes.

### 6.2 Flutter app structure

- **Layered architecture** (official Flutter skill): Presentation (widgets/controllers) →
  Logic (state/notifiers/use-cases) → Data (repositories wrapping the FRB client). Widgets
  never call generated bindings directly.
- **State management:** Riverpod (proposed default) with manual providers. The UI is one main
  screen with overlay sheets/dialogs, so deep-link routing is minimal (a router is optional
  unless share-intent/deep-link support is added later). Confirm before Phase 3.
- **Visual system:** tokens, typography, motion, blur, components and accessibility rules are
  defined in [design-system.md](design-system.md); layout and interaction details are in
  [ux-spec.md](ux-spec.md); ordered implementation tasks are in
  [feature-plan.md](feature-plan.md).
- **UI layout for v0.1:**
  - Persistent extension sidebar (drawer on phones): top add-extension input, middle
    extension list (tap to select/unselect for search, long-press for management actions),
    bottom action bar (update/enable-disable/remove) shown only in manage mode; pull-down
    triggers extension update check with confirmation.
  - Single main screen: centered "Tap here to search" hint with a curly arrow to the
    bottom-right floating search button; tapping opens a blurred floating search bar;
    results show a filter chip row + filter-results field + title list; tapping a result
    opens a resolve bottom sheet with release/quality choices and Open externally / Download.
  - Top-right app update icon opens a check/confirmation flow; downloads and settings are
    sheets/dialogs over the single screen; no extra top-level screens.
  - Extension add-by-URL/update/remove semantics depend on the compiled-in extension model
    decision recorded in `ux-spec.md` §9 and `feature-plan.md` §6.
- **Responsive:** `LayoutBuilder` + adaptive shell (persistent sidebar >= 720 dp, drawer below);
  Material 3 primitives with custom tokens; minimum 44×44 touch targets, contrast,
  keyboard/focus support on desktop.
- **Platform glue (Flutter side):** `path_provider` for app dirs, `url_launcher` / intents
  for external playback handoff, file pickers on desktop, Android scoped-storage-friendly
  downloads dir, iOS sandbox paths, window sizing on desktop.
- **External handoff limitation:** OS handlers generally cannot forward custom Referer/
  Cookie headers. When a request needs headers, show the constraint and still hand off or
  offer download if supported; never pretend headers were sent.

## 7. Security and privacy

- Extensions are trusted, compiled-in code; there is no dynamic code loading or scripting.
- Enforce HTTPS; do not log secrets/cookies/tokens; redact sensitive headers.
- Sanitize filenames and confine downloads to the configured download directory.
- No telemetry by default; logs are local.
- Android: no cleartext traffic; iOS: ATS-compliant; both respect platform storage sandboxes.
- Untrusted upstream content is validated inside extensions (URL shape, media kind).

## 8. Testing and CI

- **Rust:** unit tests per crate; injectable HTTP transport with fixtures; fixture extension
  crate inside core tests proving API/search/download/handoff behavior end-to-end; no live
  network in default tests. `cargo fmt --check`, `clippy -D warnings`, `test --workspace`,
  `doc --no-deps`.
- **Extensions repo:** parity tests/fixtures ported from the old Python test suite, offline
  only; shared contract tests against `openstream-api`.
- **Flutter:** unit tests for logic/repositories, widget tests for screens with fake
  repositories; golden tests optional; integration tests for key flows on a device/desktop.
- **CI (GitHub Actions):** Linux job for Rust fmt/clippy/test + `flutter analyze`/`flutter test`
  + boundary script; Windows job for Rust/Flutter desktop; Android build job; iOS build job
  requires a macOS runner (add when available—this Linux workstation cannot build iOS).
- **Manual verification:** smoke checklist per platform for search → choose → resolve →
  open externally / download.

## 9. Open review items (proposed defaults)

1. **Flutter state management:** Riverpod (proposed). Routing is minimal because the app is a
   single main screen with overlays; `go_router` only if deep links/share intents are added.
   Approve or pick Bloc/other.
2. **GUI flow protocol:** typed `Choice`/continuation outcome shape in `openstream-api`
   (proposed above). Needs detailed design before porting command flows.
3. **Download scope for v0.1:** direct HTTP(S) streaming only; HLS/transcode/yt-dlp-style
   downloads are external-tool/desktop-only adapters later, not required on mobile.
4. **Extension wiring:** pinned git tag for `openstream-extensions-bundle` + committed
   `Cargo.lock`; local dev path-override documented. Confirm repository tag cadence.
5. **App identifiers:** placeholder `dev.karthikn.openstream` for Android application ID /
   iOS bundle ID, display name "OpenStream". Confirm before Phase 3.
6. **Optional dev CLI:** include a small `openstream-dev-cli` crate for debugging extensions
   without Flutter? Low cost; propose yes unless you want Flutter-only.
7. **Old config import:** optional one-time importer for `eiga-cli` config v2 on desktop
   (neutral keys + `extensions.<id>`); mobile starts fresh. Proposed yes in Phase 3/5.
8. **UI decisions:** extension management actions vs. compiled-in extension model, mobile
   sidebar behavior, result filter set, and other UX open items are listed in
   [ux-spec.md](ux-spec.md) §9 and [feature-plan.md](feature-plan.md) §6.
