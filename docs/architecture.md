# OpenStream architecture (proposed)

Status: **proposal for review — not implemented**. Date: 2027-01-01.

## 1. Goals and fixed decisions

OpenStream replaces `eiga-cli` with a graphical, cross-platform app. Decisions already made:

- **Frontend:** Flutter. **Backend:** Rust, embedded in the app through `flutter_rust_bridge` (FRB 2.x).
- **Primary platforms:** Android, iOS, Windows, Linux. macOS, web, and TV come later; only the
  four primary platform folders are created in the first pass.
- **Extensions — hybrid model:**
  - **Manifest/recipe extensions (primary runtime format):** versioned JSON manifests fetched
    by HTTPS URL. They declare metadata, settings defaults, permissions, and declarative
    search/crawl/resolve steps executed by a generic Rust recipe engine in the core. This is
    what powers add-by-URL, enable/disable, update, and remove in the sidebar. Recipes are
    data only — no downloadable executable code, no scripting runtime.
  - **Compiled-in Rust built-ins (escape hatch):** Rust crates linked into the app from the
    `openstream-extensions` repository for sources a declarative recipe cannot express (for
    example external-tool or complex playlist engines). Built-ins use the same registry and
    extension API, cannot be removed, and update with app releases.
  - `openstream-extensions` hosts the recipe manifests, their fixtures, and any compiled
    built-in crates. No Python runtime.
- **Playback:** external players only. No bundled player, media engine, webview, or torrent
  engine. URLs/magnets are handed to the OS or installed apps; direct HTTP(S) downloads are
  handled by Rust.
- **Source-neutral core:** site names, selectors, domains, endpoints, and source logic live
  only in recipe manifests or compiled extensions in `openstream-extensions` (or in a URL the
  user adds). Core code, tests, and docs in this repository never name a source.
- **Repositories:** `k-karthikn/OpenStream` (this repo) and
  `HaimiyaKurotsuki/openstream-extensions`. Old `eiga-cli`, `eiga-extensions`, and `eiga-player`
  repositories stay untouched.

### Non-goals

- Re-implementing terminal prompts or a TUI.
- In-app torrent streaming or media playback.
- Runtime loading of executable code (native libraries, WASM, or scripting runtimes) from
  URLs; signed extension marketplaces; arbitrary scripting in recipes.
- macOS/web/TV support in the first release (the architecture must not block them later).

## 2. System overview

```text
┌──────────────────────────────────────────────────────────────┐
│ Flutter app (Android / iOS / Windows / Linux)                │
│  presentation  ──  logic (state)  ──  data (repositories)    │
└───────────────────────────┬──────────────────────────────────┘
                            │ generated FRB bindings (Futures / Streams)
┌───────────────────────────▼──────────────────────────────────┐
│ openstream-bridge                                            │
│  FRB API surface, DTO mapping, event streams, cancellation   │
├───────────────────────────┬──────────────────────────────────┤
│ openstream-core           │ openstream-extensions-bundle     │
│  config, HTTP/scraper,    │  (external repo) registers       │
│  cache, matching, search  │  compiled built-ins and embeds   │
│  fan-out, recipe engine,  │  default recipe manifests        │
│  extension manager/store, └───────────────┬──────────────────┘
│  downloads, handoff       │               │
│           │               │   built-in crates (complex sources)
│           ▼               │   recipe manifests (JSON data)
│ openstream-api ◄──────────┴───────────────┘
│  extension contract, shared types, recipe schema types, helpers │
└──────────────────────────────────────────────────────────────┘
```

Dependency direction is strict:

- `openstream-api` depends on no other OpenStream crate.
- `openstream-core` depends on `openstream-api`, never on concrete extensions or recipes.
- Built-in extension crates depend only on `openstream-api`.
- Only `openstream-bridge` (the app composition root) depends on both `openstream-core` and
  the generic `openstream-extensions-bundle` crate from the extensions repository.
- Recipe manifests are loaded as data at runtime by the core extension manager; they are never
  compiled or linked.

## 3. Repository layout and extension distribution

### 3.1 This repository (`OpenStream`)

Flutter uses the repository root as the app package; the Rust workspace lives in `rust/`.

```text
OpenStream/
├── pubspec.yaml                 # Flutter app package (Phase 3)
├── lib/                         # Flutter app
│   ├── app/                     # bootstrap, theme
│   ├── features/                # single main screen, sidebar, search, results, resolve, updates
│   ├── core/                    # shared widgets, tokens, formatting, errors
│   └── src/rust/                # FRB generated Dart bindings (do not edit)
├── test/                        # unit + widget tests
├── integration_test/
├── android/ ios/ linux/ windows/  # only the four primary platforms
├── flutter_rust_bridge.yaml
├── rust/
│   ├── Cargo.toml               # workspace
│   └── crates/
│       ├── openstream-api/      # extension contract, types, recipe schema types
│       ├── openstream-core/     # runtime incl. recipe engine + extension manager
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
├── Cargo.toml                   # workspace for compiled built-ins
├── recipes/
│   ├── catalog.json             # index of default recipes (id, version, manifest URL)
│   └── <id>/
│       ├── manifest.json        # declarative recipe (data only)
│       └── tests/               # fixture HTML/JSON + expected outputs
├── crates/
│   ├── openstream-extensions-bundle/   # embeds default recipes + registers built-ins
│   └── openstream-ext-<id>/            # compiled built-in crate only when needed + tests
├── docs/
│   ├── migration-plan.md
│   └── notes/                   # source research notes kept if still relevant
└── .agents/skills/
```

### 3.3 Extension packaging, distribution, and storage

**Recipe extensions:**

- Authored as JSON under `recipes/<id>/manifest.json` in `openstream-extensions`; each has a
  version and a canonical `updateUrl` (HTTPS) for future versions (raw file or tagged release
  asset). The repo also publishes `recipes/catalog.json` for discovery.
- The extensions bundle crate embeds the default recipe manifests (and catalog) at build time
  so a fresh install has the default sources available offline. Embedded defaults are seeded
  into the app's extension store on first run and then behave like any installed recipe (can
  be enabled, disabled, selected, updated, or removed).
- User-added recipes are installed under the app data directory, one directory per extension:
  `extensions/<id>/manifest.json` plus install metadata (source/update URL, installed time,
  content hash, previous version kept for rollback). Writes are atomic (temp + rename).
- Adding by URL fetches the manifest over HTTPS, validates it strictly, and installs it only
  if all checks pass (section 5, extension manager). Updating fetches the new version from
  `updateUrl` or the source URL, validates it, swaps atomically, and keeps the previous
  version until the new one is confirmed working (rollback on failure).
- Duplicate ids are rejected. An id that matches a compiled built-in is rejected (built-ins
  cannot be shadowed or replaced by URL).

**Compiled built-ins:**

- `openstream-bridge` depends on `openstream-extensions-bundle` via a **pinned git tag/rev**
  in `Cargo.toml`; `Cargo.lock` is committed for reproducible app builds.
- For local co-development of both repos, use a path override (documented command or an
  untracked `.cargo/config.toml`); CI and releases use the pinned git reference.
- No extension crate names or identifiers appear in `openstream-core`, `openstream-api`, or
  project docs; only the generic bundle crate is referenced.
- Built-ins update with app releases and cannot be removed by the user, only disabled.

**Registry view:** the core merges built-ins and installed recipes into one extension list for
the UI (`kind: builtin | recipe`, id, name, version, description, enabled, selectedForSearch,
installed/source URL, updateAvailable, status). Search fan-out and resolve dispatch look up
the same unified registry, so Flutter does not branch on extension kind beyond hiding Remove
for built-ins.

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
- Error enum (`Scrape`, `NoResults`, `Extension`, `ApiMismatch`, `Cancelled`, `Http`, `InvalidRecipe`, …)

### 4.1 Compiled extension contract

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

### 4.2 Recipe extension schema (v1)

A recipe is a JSON document executed by the generic recipe engine. It is **declarative data**:
no scripts, no expressions with side effects, no executable content. Exact field names are
finalized in Phase 1 against real fixtures, but the schema covers:

- **Header/lifecycle:** `schemaVersion: 1`, `apiVersion`, `minAppVersion`, `id`, `name`,
  `version` (semver), `description`, optional `icon`/monogram, optional `updateUrl`, optional
  `requires` (extension ids for aggregates/dependencies).
- **Permissions:** `permissions.hosts` — explicit list of hostnames the core HTTP client may
  contact while executing this recipe. Requests to any other host (including redirects) are
  refused by the core, not by recipe convention.
- **Settings/defaults:** typed settings schema (`domains`, `endpoints`, `mode` enums, numbers
  with min/max, booleans, strings, lists) with defaults and validation metadata; user values
  live in `extensions.<id>` config.
- **Search/crawl recipe:** ordered steps composed from a fixed op vocabulary:
  - URL template building from base domain/endpoints/settings plus query, year, and
    first-letter variables;
  - input validation rules (non-empty query, 4-digit year, alphabetic first letter, etc.)
    that surface as typed per-source errors;
  - `fetch` (GET HTML or JSON with referer/cache/timeout options);
  - `crawl` catalogue spec (start URL, entry selector, pagination selector, title/link
    extraction, junk-title list, max pages/items, core smart-matching filter);
  - extraction ops: CSS selector → text/attribute(s), regex capture, embedded JSON extraction
    from page text via regex capture → JSON parse, JSON path lookup;
  - transforms: filter predicates, sort, group, dedupe, limit, label formatting;
  - `emit` search results with source labels/capabilities.
- **Resolve recipe:** steps starting from a selected result: fetch detail/listing pages,
  extract candidate links/entries/releases, build choice lists (quality/release/episode with
  labels, grouping, ordering), and emit `MediaRequest` (`media`, `stream`, `magnet`) with
  referer/filename, optional fallback entries, and generic detail-page link-chain ops
  equivalent to the old `resolve_chain` selectors.
- **Aggregate/dependency recipe:** combine search results from referenced extension ids
  (`requires`), tolerating per-source failures and aggregating coverage.
- **Safety limits (enforced by core):** manifest size cap (e.g. 256 KiB), max steps, max
  pages per crawl, max items per source, max regex pattern length (Rust `regex` is linear-time
  and has no lookaround/backtracking), fetch timeout and crawl concurrency caps, HTTPS only,
  no non-allowlisted hosts, no filesystem writes from recipes.
- **Versioning:** recipes declare `apiVersion` and `minAppVersion`; the core rejects recipes
  requiring a newer schema/app and reports a typed error.

The recipe engine executes the same conceptual contract as compiled search providers:
`search(query, year) -> SearchResult[]` with coverage status and `resolve(result) -> flow`
(ready media / choices / error). A recipe that cannot express a source cleanly does not get
special core code — it becomes a compiled built-in instead.

## 5. Core runtime (`openstream-core`)

Modules (split further once code exists):

- **Config & paths:** JSON config (`schema_version: 1`) with `download_path`, `headers`,
  `cache_ttl_seconds`, `search { per_source, max_results, matching, crawl_concurrency }`, and
  `extensions: { <id>: { ... } }`. Extension state (`enabled`, `selectedForSearch`) and
  per-extension settings live here; installed manifests and metadata live under the app data
  `extensions/<id>/` directory. Flutter supplies app support/cache/download directories (from
  `path_provider`); Rust owns reading/writing config atomically. Optional one-time importer
  for old `eiga-cli` config v2 maps neutral keys and `extensions.<id>` settings.
- **Extension manager/store:**
  - unified registry of compiled built-ins (injected by the bundle crate) + installed recipe
    manifests (embedded defaults seeded on first run + user-added);
  - `add_extension(url)`: HTTPS-only URL check, fetch with size/time limits, strict schema
    parse/validation, `apiVersion`/`minAppVersion` compatibility, id/version/hostname rules,
    duplicate/conflict checks, optional dependency check, atomic install under app data, row
    returned with typed errors per failure case;
  - `check_updates()` / `update(ids)`: compare newer versions from `updateUrl`/source URL,
    fetch/validate/install atomically, keep previous manifest for rollback; per-extension
    progress and typed failure reporting; built-ins skipped;
  - `remove(id)`: delete manifest directory + extension cache + `extensions.<id>` settings
    (built-ins rejected as not removable);
  - enable/disable and selectedForSearch persistence; enabling/disabling never fetches code;
  - status/error state per extension for UI (`idle`, `checking`, `updating`, `error(code,msg)`).
- **Recipe engine:** executes the declarative ops from section 4.2 for `search` and `resolve`
  through the shared `openstream-api` context helpers; enforces host allowlist per recipe in
  the HTTP layer; applies limits; maps failures to coverage/typed errors; caches catalogue
  fetches under a per-extension namespace. Extracted from the old generic `collect_catalogue`
  / `resolve_chain` behavior with parity fixtures.
- **HTTP/scraper layer:** `reqwest` + rustls client, conservative timeouts, HTTPS-only
  policy, retry on transient 429/5xx, crawl concurrency cap (default 4, max 16), per-extension
  host allowlist hooks. Scraper helpers via `scraper`/CSS selectors, shared with extensions
  and the recipe engine through `openstream-api`.
- **Matching:** Rust port of smart/strict title matching (`normalize_text`, `compact_text`,
  token/typo tolerance) with golden-vector parity tests generated from the old Python
  implementation. The old `eiga-cli-rust` spike is reference only; new code is clean.
- **Cache:** namespaced file-based JSON cache under the app cache dir, keyed by namespace+key
  with TTL. No database requirement for v0.1; revisit if querying needs grow.
- **Search fan-out/merge:** one concurrent task per non-aggregate provider (built-in or
  recipe), per-source timeout, coverage statuses (`ok`, `timeout`, `error`), flat
  `[source] title` results, dedupe by URL, deterministic ranking/score tiebreak, caps, and
  truncation stats.
- **Download manager:** direct HTTP(S) media downloads via `reqwest` streaming to the download
  directory, with progress events, cancellation, safe filenames, `.part` temp files, and
  atomic rename. No HLS muxing, torrent engine, DRM, or JS execution in-app; such requests are
  handed to external apps or reported as unsupported for download.
- **Handoff decisions:** `MediaRequest.kind` determines the action: direct media may be
  downloaded or handed off; streams/embed pages and magnets are handed off to the OS/browser/
  external app. Core returns a `HandoffTarget`; Flutter performs the platform launch.
- **App update check:** platform-neutral check → `upToDate` / `available(version, notes, url)`
  / error; the Flutter/platform layer decides the store or release page handoff. No self-
  replacement on mobile.
- **Logging/diagnostics:** `tracing` to stderr/file with sensitive header/cookie redaction;
  in-app log viewer later.
- **Boundary verification:** script plus review to keep concrete source names/domains/selectors
  out of this repository (vendored skills exempt).

## 6. Bridge (`openstream-bridge`) and Flutter app

### 6.1 FRB API surface

- Initialization: `init(paths: AppPaths, config_overrides?)` called once at app start (seeds
  embedded default recipes on first run).
- Queries: `search(query, year?) -> SearchResponse { results, coverage, truncated? }`,
  extension listing/info (unified built-ins + recipes with metadata/state), settings
  read/update, download list, app update check result.
- Extension management: `add_extension(url)`, `check_extension_updates()`,
  `update_extensions(ids)`, `remove_extension(id)`, `set_extension_enabled(id, enabled)`,
  `set_extension_selected(id, selected)`; progress/state updates through FRB streams or
  returned event lists; typed error codes for invalid URL/manifest/schema/api version/
  duplicate/conflict/not removable/network.
- Flows: start a search-resolve flow → returns resolved request or a choice prompt;
  `continue_flow(token, choice_id)`; `cancel_flow(token)`.
- Actions: `start_download(request_id/MediaRequest)`, `cancel_download(id)`; progress and
  completion delivered through FRB streams (`Stream<DownloadEvent>`), search progress optional.
- App update: `check_app_update()` + handoff target returned to Flutter.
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
  - Persistent extension sidebar (drawer on phones): top add-extension URL input (installs a
    recipe manifest), middle extension list (tap to select/unselect for search, long-press for
    management actions, pull-down to check extension updates), bottom action bar
    (update/enable-disable/remove) shown only in manage mode; Remove is hidden/disabled for
    compiled built-ins.
  - Single main screen: centered "Tap here to search" hint with a curly arrow to the
    bottom-right floating search button; tapping opens a blurred floating search bar;
    results show a filter chip row + filter-results field + title list; tapping a result
    opens a resolve bottom sheet with release/quality choices and Open externally / Download.
  - Top-right app update icon opens a check/confirmation flow; downloads and settings are
    sheets/dialogs over the single screen; no extra top-level screens.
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

- **Recipe extensions are untrusted data.** Validate strict schema, size, step/page/item
  limits, API/app version compatibility, and id/version rules before installing. Enforce
  HTTPS only and the recipe's host allowlist in the core HTTP client (including redirects).
  Recipes cannot execute code, touch the filesystem, or read app secrets. Treat all upstream
  HTML/JSON as untrusted; validate URL shape and media kind. Keep the previous manifest for
  rollback. Optional signature/hash pinning can be layered on later for curated catalogs.
- **Compiled built-ins are trusted code** shipped in the app binary; no dynamic native
  library, WASM, or script loading from URLs.
- Do not log secrets/cookies/tokens; redact sensitive headers.
- Sanitize filenames and confine downloads to the configured download directory.
- No telemetry by default; logs are local.
- Android: no cleartext traffic; iOS: ATS-compliant; both respect platform storage sandboxes.
- Update checks contact user-configured/`updateUrl` hosts only; results are validated before
  applying; failed/cancelled updates leave existing versions untouched.

## 8. Testing and CI

- **Rust:** unit tests per crate; injectable HTTP transport with fixtures; fixture extension
  crate and fixture recipe manifests inside core tests proving API/search/download/handoff and
  recipe engine behavior end-to-end; extension manager tests with mock HTTP for
  add/update/rollback/remove/validation failures; no live network in default tests.
  `cargo fmt --check`, `clippy -D warnings`, `test --workspace`, `doc --no-deps`.
- **Extensions repo:** recipe fixtures + expected outputs verified through the recipe test
  harness; parity tests/fixtures ported from the old Python test suite for ported units
  (offline only); compiled built-ins use shared contract tests against `openstream-api`;
  schema validation for every manifest.
- **Flutter:** unit tests for logic/repositories, widget tests for the single main screen and
  sidebar with fake repositories; golden tests dark + light; integration tests for key flows
  on a device/desktop.
- **CI (GitHub Actions):** Linux job for Rust fmt/clippy/test + `flutter analyze`/`flutter test`
  + boundary script; Windows job for Rust/Flutter desktop; Android build job; iOS build job
  requires a macOS runner (add when available—this Linux workstation cannot build iOS).
- **Manual verification:** smoke checklist per platform for add extension by URL, select,
  search → choose → resolve → open externally / download, extension update confirmation, app
  update confirmation.

## 9. Open review items (proposed defaults)

1. **Flutter state management:** Riverpod (proposed). Routing is minimal because the app is a
   single main screen with overlays; `go_router` only if deep links/share intents are added.
   Approve or pick Bloc/other.
2. **GUI flow protocol:** typed `Choice`/continuation outcome shape in `openstream-api`
   (proposed above). Needs detailed design before porting command flows. Recipes express
   choices declaratively; built-ins use the same typed outcome.
3. **Recipe schema v1 details:** final field names and op vocabulary, finalized in Phase 1
   against ported fixtures (especially embedded-JSON extraction, release grouping/sorting,
   and fallback steps). Approve the op set in section 4.2 as the baseline.
4. **Download scope for v0.1:** direct HTTP(S) streaming only; HLS/transcode/yt-dlp-style
   downloads are external-tool/desktop-only adapters later, not required on mobile.
5. **Extension wiring/distribution:** pinned git tag for `openstream-extensions-bundle`
   (built-ins + embedded default recipes) + committed `Cargo.lock`; canonical `updateUrl`
   layout (raw manifest per id at a pinned branch/tag vs. release assets); confirm tag cadence.
6. **App identifiers:** placeholder `dev.karthikn.openstream` for Android application ID /
   iOS bundle ID, display name "OpenStream". Confirm before Phase 3.
7. **Optional dev CLI:** include a small `openstream-dev-cli` crate for testing recipes and
   debugging extensions without Flutter? Low cost; propose yes unless you want Flutter-only.
8. **Old config import:** optional one-time importer for `eiga-cli` config v2 on desktop
   (neutral keys + `extensions.<id>`); mobile starts fresh. Proposed yes in Phase 3/5.
9. **UI decisions:** mobile sidebar behavior, result filter set, and other UX open items are
   listed in [ux-spec.md](ux-spec.md) §9 and [feature-plan.md](feature-plan.md) §6. Extension
   model decision is resolved: recipe extensions (primary) + compiled built-ins (escape
   hatch).
