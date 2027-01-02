# OpenStream UI and extension-engine feature plan

Status: **v0.1 implemented**. Date: 2027-01-02. This file breaks the agreed UX ideas and
the extension engine (manifest/recipe + compiled built-ins) into small implementable tasks
and maps them onto the migration phases. Design tokens are in
[design-system.md](design-system.md); layout/interaction details are in
[ux-spec.md](ux-spec.md); the backend/extension architecture is in
[architecture.md](architecture.md) and [migration-plan.md](migration-plan.md).

See [migration-plan.md](migration-plan.md) for the live phase checklist and
[manual-verification.md](manual-verification.md) for platform smoke checks. Core engine tasks
(`RE-1..10`), bridge/repository contracts (`API-1..9`), main shell/sidebar/search/results/resolve
flows (`SH-*`, `SB-*`, `MN-*`, `SO-*`, `RS-*`, `RV-*`, `UP-*`), contrast/responsive/widget
tests (`QA-1..2`, `QA-4..5`), and boundary CI (`QA-8`) are implemented. Golden screenshot
baselines (`QA-3`), profile-mode frame timing (`QA-6`), and physical-device smoke runs on
Android/iOS/Windows (`QA-7`) are deferred to post-v0.1 hardware/CI runs.

## 1. How to use this plan

- Work top to bottom within each group; respect `Depends on`.
- Mark a task done only when its "Done when" criteria and the repo verification commands pass.
- If a design decision changes, update `ux-spec.md` / `design-system.md` /
  `architecture.md` and this file in the same commit.
- IDs are stable (`RE-1`, `DS-1`, `SB-4`, ...) so commits and reviews can reference them.

## 2. Phase map

| Phase | What lands from this plan |
|---|---|
| Phase 1 — Rust core | Recipe schema/validator + search/resolve/aggregate interpreters (`RE-1..5`), extension manager/store with add/update/rollback/remove and host-allowlist enforcement (`RE-6..8`), core shapes for search coverage, resolve flows, downloads, app/extension update-check interfaces (`API-*` core parts). |
| Phase 2 — Extensions content | Recipe manifests + fixtures for catalogue sources (ported from Python with `rust-anything` parity), compiled built-in only for sources recipes cannot express; bundle embeds default recipes (`RE-9`, `RE-10` in the extensions repo). |
| Phase 3 — Flutter app | Full UI: design system (`DS-*`), app shell (`SH-*`), sidebar (`SB-*`), main screen (`MN-*`), search overlay (`SO-*`), results/filters (`RS-*`), resolve sheet (`RV-*`), shared updates/toasts (`UP-*`), bridge management contracts (`API-*`), tests (`QA-1..5`). Build with fake repositories first, then wire FRB. |
| Phase 4 — Platform hardening | Real update handoff, drawer/back/keyboard polish, blur performance, accessibility pass, smoke tests, boundary check (`QA-6..8`). |
| Phase 5 — Release polish | Copy review, store metadata, version bump script, changelog, recipe catalog/update URL publication. |

## 3. Task breakdown

### A. Design system foundation (`DS`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| DS-1 | Create the Dart token layer: semantic colors (surfaces, text, lines, system palette, accent roles) for dark and light themes, including `acc/acc2/onAcc/accSoft/accLine/accInk` and accent presets (brand default). | Shell created (SH-1) | Widgets never hardcode hex; token unit test enumerates every role in both themes and all presets. |
| DS-2 | Create the typography theme: system font per platform, all scale roles (caption2→large/display), weights, line heights, tracking, tabular numerals. | DS-1 | TextStyle factory covers every role in the table; text scales with OS text size; no screen uses ad-hoc sizes. |
| DS-3 | Add spacing, radii, icon stroke/size, elevation/shadow, blur sigma, and motion constants (fast 140 ms, med 220 ms, sheet 340 ms, dialog 280 ms, ease curve, press scales). | DS-1 | Constants exist in one file and are used by primitives; no inline magic durations/radii in features. |
| DS-4 | Theme controller: default dark, system option, light; accent preset selection; persistence in config/settings. | DS-1, API-2 | Changing theme/accent updates the whole app immediately and survives restart. |
| DS-5 | Primitive components: `AppCard`, `GroupedListRow` (inset hairline, press fill), `AppButton` (primary/secondary/tinted/danger/ghost/small), `AppIconButton` (36 circle, 44 hit area), `Chip`, `SegmentedControl`. | DS-1..3 | Each primitive has state tests (default/pressed/disabled/focus) in dark+light. |
| DS-6 | Input components: `AppTextField` (fill, radius 12, focus ring 2 px accent), `SearchField` (leading glyph, clear button, placeholder rules), compact `FilterField`. | DS-1..3 | Fields accept focus/keyboard, show clear button only when non-empty, and pass focus-ring tests. |
| DS-7 | Overlay primitives: `AppBottomSheet` (bgEl, top radius 22, grab handle, scrim blur 2 px, max-height/keyboard-aware, safe-area padding), `ConfirmDialog` (centered, raised surface, hairline+shadow, pop 280 ms), `ToastHost` (queue, optional action, auto-dismiss, 44 hit areas). | DS-1..3, DS-5 | Overlay demo screen shows all three; Back/Esc/scrim cancel; tests cover open/close animations and semantics. |
| DS-8 | Accessibility/motion helpers: reduced-motion (replace transforms with fades/instant), reduce-transparency (opaque fallbacks), high-contrast adjustments, focus-ring widget, minimum-hit-area wrapper. | DS-3 | Tests set MediaQuery flags and verify blur/transform fallbacks and hit areas ≥44. |
| DS-9 | Empty-state primitives: empty message + helper + optional action button; `CurlyArrow` painter (points toward FAB, responsive, optional one-time draw/fade, static under reduced motion); skeleton rows; linear progress bar. | DS-1..3, DS-8 | Visual/golden tests at phone + desktop sizes; arrow never overlaps FAB or clips. |
| DS-10 | Token/a11y test suite: contrast math for text roles + every accent preset in both themes; check secondary text ≥4.5:1 and control edges ≥3:1. | DS-1, DS-4 | `flutter test` fails on any contrast regression (mirror the math in a pure Dart test). |

### B. Extension engine: recipe + manager (`RE`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| RE-1 | Recipe schema v1 types + strict validator: header (`schemaVersion`, `apiVersion`, `minAppVersion`, `id`, `name`, semver `version`, description, icon/monogram, optional `updateUrl`, optional `requires`), `permissions.hosts`, settings schema/defaults, capabilities (`supports`, `year_mode`, `aggregate`), search/crawl/resolve step ops, and safety limit constants (manifest size, steps, pages, items, regex length). | Phase 1 crate scaffold | Validator rejects unknown/invalid fields and limit violations with typed errors; unit tests cover malformed, oversized, wrong-version and valid manifests. |
| RE-2 | Recipe search interpreter: URL template building (settings/query/year/first-letter), input validation rules, `fetch`, `crawl` spec (start URL, entry/pagination selectors, junk titles, smart matching, max pages/items), extraction ops (CSS text/attrs, regex capture, embedded JSON via regex-capture → parse, JSON path), transforms (filter/sort/group/dedupe/limit/label), `emit` search results; per-source timeout/error as coverage. | RE-1, Phase 1 HTTP/cache/matching/search core | Fixture recipes + mock HTTP run through the generic search provider contract; coverage error mapping and caps tested; no network. |
| RE-3 | Recipe resolve interpreter: fetch detail pages, extract candidate links/releases, build choice lists (labels, grouping, ordering) with flow tokens, generic detail link-chain ops, emit `MediaRequest` kinds (`media`/`stream`/`magnet`) with fallbacks, error/retry paths. | RE-1, Phase 1 flow protocol | Fixture recipes pass 0-choice, 1-choice, multi-choice, embedded-JSON, and fallback cases through the flow API. |
| RE-4 | Aggregate/dependency recipe support: `requires` resolution through the unified registry, combining search results from referenced extensions with per-source error tolerance and coverage merge; missing-requires state surfaced as a typed extension state. | RE-2, RE-6 | Fixture aggregate over two fixture recipes returns merged results; one failing dependency does not fail the other; missing dependency reported. |
| RE-5 | Host-allowlist + limit enforcement in the core HTTP/scraper layer for recipe execution: HTTPS only, allow only `permissions.hosts` including redirects, enforce timeout/crawl concurrency/size/step caps; compiled built-ins keep normal policy. | RE-1, core HTTP layer | Mock tests prove non-allowlisted hosts and redirects are refused; limits return typed recipe errors; built-in calls unaffected. |
| RE-6 | Extension manager/store: unified registry (compiled built-ins + seeded embedded defaults + installed recipes); `add_extension(url)` (HTTPS/size/time caps, schema validation, `apiVersion`/`minAppVersion` checks, id/semver/host rules, duplicate/conflict/requires checks, atomic install under app data); `remove_extension(id)` (manifest + cache + `extensions.<id>` settings; reject built-ins); enable/disable + selectedForSearch persistence; typed error codes. | RE-1, RE-5, API-2 | Mock-HTTP tests cover each add/remove/conflict/failure path; registry merges all kinds; restart keeps state; atomic write verified. |
| RE-7 | Extension update checker/applier: check recipe `updateUrl` (fallback source URL) for newer semver, skip built-ins; confirm path fetches, validates, atomically swaps manifest while keeping previous version for rollback; per-extension progress + typed failures; failed/cancelled update leaves installed version untouched. | RE-6, RE-2/RE-3 (validate new manifest) | Tests cover none/available/apply/validation-failure/network-failure/rollback; built-ins skipped. |
| RE-8 | Bundle contract: `openstream-extensions-bundle` supplies compiled built-in registrations + embedded default recipe manifests/catalog; core seeds embedded defaults on first run and resolves conflicts (built-in ids win; recipe ids cannot shadow). | RE-6 | Test bundle with one built-in + one embedded recipe seeds and lists both; user cannot remove built-in or add a recipe with the same id. |
| RE-9 | Extensions repo: convert catalogue sources to recipe manifests with offline fixtures + expected outputs; keep a compiled built-in crate only where the recipe schema cannot express the source; parity-gated port with `rust-anything`; schema validation in CI. | RE-1..4 (in extensions repo, Phase 2) | Every ported source has fixture tests passing through the recipe harness or built-in contract tests; manifests validate. |
| RE-10 | Recipe distribution: canonical `updateUrl` layout and `recipes/catalog.json` publication for `openstream-extensions`; document how a URL resolves to a manifest and how updates are fetched. | RE-6, RE-7, Phase 2 | Catalog file exists, every default recipe carries a resolvable updateUrl; docs updated; update check works against a static fixture mirror. |

### C. Data and bridge contracts (`API`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| API-1 | UI-facing extension metadata model: id, name, version, description, monogram/icon, `kind` (`builtin`/`recipe`), enabled, selectedForSearch, sourceUrl?, updateUrl?, missingRequires[], updateAvailable, status (idle/checking/updating/error). | RE-6 | Bridge returns this list; defaults defined (selected = true for enabled extensions). |
| API-2 | Config/settings fields: extension `enabled` + `selectedForSearch` map under extension settings, theme mode, accent preset; Rust owns write/read, atomic save. | API-1 | Round-trip test survives restart and malformed config falls back safely. |
| API-3 | Extension management bridge contract: `add_extension(url)`, `check_extension_updates()`, `update_extensions(ids)`, `remove_extension(id)`, `set_extension_enabled(id, enabled)`, `set_extension_selected(id, selected)` with typed error codes (invalid URL, unreachable, invalid manifest, incompatible version, duplicate, conflict, missing requires, built-in immutable). | RE-6, RE-7 | Bridge methods implemented over the core manager; integration test drives add/update/remove/enable/select with a fixture manifest over mock HTTP; built-in remove/update returns typed error. |
| API-4 | UI-facing search API: submit query with selected extension ids, cancel/retry, results rows (id, title, year, sourceId, kind/quality, url/referer), per-extension coverage status (ok/timeout/error), truncation info. | RE-2, Phase 1 search engine | Fake repo + integration test through bridge returns deterministic fixtures; cancellation stops work. |
| API-5 | Resolve flow API: start from result id, returns resolving/choices/ready(MediaRequest)/error; continue with choice id; cancel. | API-4, RE-3 | Fixture recipe/extension with 1 choice and 0 choices passes end-to-end. |
| API-6 | Download API: start(MediaRequest), cancel(id), progress stream (bytes/total/state), completed path; reject unsupported kinds with typed error. | Phase 1 downloads | Bridge stream updates UI in test; unsupported kind returns typed error. |
| API-7 | App update check/handoff contract: platform-neutral check → `upToDate` / `available(version, notes, url)` / error; platform layer decides store/updater. | Phase 1 | Check states mocked in tests; no in-app binary replacement on mobile. |
| API-8 | Extension update check/apply bridge contract: check returns available updates list (id, current/new version); apply reports per-extension progress via stream/events and typed per-id results; built-ins excluded. | API-3, RE-7 | Bridge integration test covers none/available/apply/partial failure/rollback-cancel; UI can show per-row busy states. |
| API-9 | Repository interfaces in Flutter Data layer (`ExtensionRepository` incl. add/remove/update/enable/select/check, `SearchRepository`, `ResolveRepository`, `DownloadRepository`, `UpdateRepository`, `SettingsRepository`) with fake implementations for tests. | API-1..8 (stubs ok) | All feature widgets depend on interfaces, never on generated FRB bindings directly. |

### D. App shell (`SH`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| SH-1 | Create the Flutter app package with platforms `android,ios,windows,linux` only (proposed app id `dev.karthikn.openstream`), wire theme, FRB init (seeds embedded default recipes), directory paths. | Phase 1 bridge skeleton, RE-8 | `flutter analyze`/`flutter test` pass; app launches on Linux desktop and Android; platform folders limited to the four. |
| SH-2 | Responsive shell: persistent sidebar ≥720 dp; slide-over drawer <720 dp; hairline divider; max-width main content; safe-area handling. | SH-1, DS-1..3 | Golden/widget tests at 390 dp, 820 dp, 1440 dp show correct shell. |
| SH-3 | Single main screen scaffold: top bar (mobile menu button, desktop wordmark, app update icon), body slot (idle/results), FAB slot, overlay host. | SH-1, SH-2 | All user surfaces live over this scaffold; no extra routes/screens. |
| SH-4 | Layer/back handling priority: dialog → sheet → search overlay → manage mode → drawer → exit; Esc and desktop shortcuts; keyboard focus order. | SH-3, SB-5, SO-1 | Widget tests verify Back/Esc order and focus restore after closing each layer. |

### E. Sidebar (`SB`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| SB-1 | Sidebar container: top add-input, middle scrollable list, bottom action-bar slot; 296 dp width; holds state in a controller. | SH-2, DS-5 | Layout golden matches wireframe; list scrolls independently of main. |
| SB-2 | Add-extension input UI: placeholder "Add extension by URL", leading link glyph, submit icon/Enter, trim + https validation, loading spinner, inline errors (not HTTPS, unreachable, invalid manifest, version too new, duplicate, built-in conflict), success toast; wired to API-3. | SB-1, DS-6, API-3 | Tests cover empty/disabled submit, each error code, and success adding a fixture recipe; installed row appears in list. |
| SB-3 | Extension row component: 36 dp monogram/icon, name, version/state subtitle, kind label ("Built-in"/added), selected indicator (accent check/ring), Disabled badge + dim, update dot, missing-requires error state, inline busy spinner/error. | SB-1, DS-5, API-1 | Row states rendered in isolation tests dark+light. |
| SB-4 | Tap row: toggle `selectedForSearch` (persist via API-2); disabled row shows toast "Enable this extension to search it"; row with missing requires cannot be selected (toast names missing id); no-selection state handled in search overlay. | SB-3, API-2 | Toggle persists across rebuild/restart; disabled cannot be selected. |
| SB-5 | Long-press row: enter manage mode (haptic, highlight), bottom bar appears; tapping another row moves target; tap active row/outside/Back/Esc exits; state in sidebar controller. | SB-3, SB-6 | Gesture tests cover enter/move/exit; normal tap still toggles selection. |
| SB-6 | Bottom management action bar UI: frosted bar with top hairline, 3 icon buttons (Update, Enable/Disable, Remove) with caption labels, 44 dp hit areas, safe-area padding, slide-in 220 ms, disabled Update when no update; built-in rows: Update disabled with helper "Updates with app", Remove hidden. | SB-5, DS-5 | Golden matches; semantics labels present; respects reduced motion; built-in vs recipe layouts tested. |
| SB-7 | Enable/disable action: immediate via API-3; disabling deselects and removes from search scope; toast "<name> disabled/enabled"; row style updates. | SB-6, API-3 | Tests assert deselection on disable and toast copy. |
| SB-8 | Remove action (recipes only): destructive `ConfirmDialog` ("Remove <name>?", body "This removes the extension, its cache, and its saved settings from OpenStream.", red Remove/Cancel) → API-3 remove → row fade + toast; exits manage mode; Undo restores previous manifest when available locally. | SB-6, API-3, DS-7 | Confirm/cancel paths tested; cancel changes nothing; built-in never shows Remove. |
| SB-9 | Single-extension update action: confirmation ("Update <name>?" with "Version <x.y.z> will be installed from its update URL.") → row busy → API-8 apply → success/failure toast + row update; disabled when no update or for built-ins; validation/network failure keeps installed version. | SB-6, API-8, DS-7 | Busy state visible, double-tap blocked, failure shown inline/toast, version unchanged on failure. |
| SB-10 | Pull-to-refresh extension update: pull indicator on list top → API-8 check (skips built-ins) → dialog when N>0 ("Update extensions?", names cap "+n more") with Cancel/Update → per-row progress/apply → completion/failure toast; none/error toasts. Desktop: refresh icon in list header + Ctrl/Cmd+R triggers same flow. | SB-1, SB-9, API-8, DS-7 | Widget tests with fake repo cover none/updates/error/cancel/confirm; gesture uses `RefreshIndicator` or custom matching tokens. |
| SB-11 | Sidebar list states: loading skeletons (3–4 rows), empty ("No extensions yet" + "Add one with a URL above"), error + Retry, offline state; update counts header if useful. | SB-1, DS-9 | State tests + goldens pass. |
| SB-12 | Mobile drawer: open from top-left menu button; leading slide-over width min(86vw, 320 dp); dim scrim; close on scrim/Back/swipe; manage mode survives inside drawer and exits cleanly on close. | SH-2, SB-1..10 | Tests on 390 dp width cover open/close and manage mode. |

### F. Main screen (`MN`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| MN-1 | Idle state: centered "Tap here to search" + helper "Search across your selected extensions" + curly arrow pointing at FAB; responsive placement; one-time entry animation; tapping the text opens the search overlay. | SH-3, DS-9 | Golden at phone/desktop; arrow stays inside pane, never overlaps FAB; reduced motion static. |
| MN-2 | Floating search button: 56 dp circle, accent fill/onAcc glyph, shadow, press scale 0.93, safe-area offset 20 dp, tooltip + semantics "Search"; stays visible over results. | SH-3, DS-5 | Presence/position tested; activates overlay. |
| MN-3 | Top-bar app update icon button: circle 40 dp, update glyph, optional accent dot when update available, spinner while checking, semantics "Update app". | SH-3, DS-5, API-7 | States tested; disabled while checking. |
| MN-4 | App update flow: tap → check (if needed) → up-to-date toast / error toast / confirmation dialog ("Update OpenStream?", version body, Not now/Update) → platform handoff (store/release page). | MN-3, API-7, DS-7 | Tests for all four outcomes; no self-replacement on mobile. |

### G. Search overlay (`SO`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| SO-1 | Full-window search overlay: fade-in 220 ms, dim scrim rgba(0,0,0,.35–.50) + blur 16–20 px, opaque fallback under reduce transparency/low-end mode; tap scrim cancels. | SH-3, DS-8 | Widget test checks scrim/blur toggles and cancel behavior. |
| SO-2 | Floating search bar: near-top, max-width 640 dp centered, raised frost surface radius 16, min-height 52, leading search glyph, clear ×, Cancel, autofocus, keyboard submit/search action; empty submit ignored. | SO-1, DS-6 | Typing/clear/cancel/submit tests pass; field focuses on open and after clear. |
| SO-3 | Overlay state plumbing: prefilled query from results "Edit"/query tap; open/close keeps previous results on cancel; keyboard insets handled on mobile; Esc/Back closes. | SO-1, SO-2, SH-4 | Tests cover cancel preserving results, prefill, and back priority. |
| SO-4 | No-selected-extensions guard: if no enabled+selected extension, submitting shows dialog/toast "Select at least one extension" and keeps the overlay open. | SO-2, SB-4 | Test with zero selected extensions. |

### H. Results and filters (`RS`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| RS-1 | Results state model + pure derivation: given results + filters (source, year, sort) + localFilter, produce visible rows and count; unit-testable without widgets. | API-4 | Unit tests cover combinations, empty results, stable ordering, filter reset. |
| RS-2 | Results layout: query header (title3, truncation, Edit action → prefilled overlay), filter row, filter input, quiet status line, list area. | SH-3, RS-1, DS-5/6 | Golden matches ux-spec wireframe at phone/desktop. |
| RS-3 | Filter chips row: Source (`All` + one per participating extension with count), Year (Any year + years in results), Sort (Relevance default/Year/Title); horizontal scroll with no vertical trapping; selected `acc` fill; Clear filters when any active. | RS-2 | Widget tests for each filter and clearing; chips 32 dp tall with 44 dp hit areas. |
| RS-4 | Filter-results input: compact search field, live client-side filtering (debounced ~100 ms), clear ×, never triggers network; differentiated placeholder "Filter results". | RS-2, RS-1 | Typing narrows list without repo calls; clear restores list. |
| RS-5 | Result row component: leading monogram/thumbnail, title (2-line wrap), meta line (year · source · kind/quality), trailing chevron, press fill, optional source badge. | RS-2, DS-5 | Row states tested; long titles wrap/truncate per spec. |
| RS-6 | Loading state: header/filters stay, 5–6 skeleton rows, status line spinner + "Searching N extensions…", updates as coverage arrives; cancel in-flight search when a new query is submitted. | RS-2, API-4, DS-9 | Fake repo with delayed responses shows skeleton → partial → done; stale responses ignored. |
| RS-7 | Empty and error states: remote no-results copy, filtered-empty copy + Clear filters, all-failed copy + Retry, per-source error summary in status line; optional coverage details sheet on tapping status. | RS-2, API-4, DS-9 | Tests for each state and Retry path. |
| RS-8 | Coverage/status line formatter: "N results · 1 source timed out" style summary; never blocks results. | RS-7 | Formatter unit tests cover ok/timeout/error/truncated combinations. |

### I. Resolve sheet and downloads (`RV`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| RV-1 | Resolve bottom sheet UI: opens on result tap, shows title/source/year, states resolving (spinner), choices (grouped list rows), ready (media details + actions), error (inline + Retry), Cancel. | DS-7, API-5 | Widget tests drive fake resolve repo through resolving → choice → ready and error/retry. |
| RV-2 | Choice handling: tap choice → continue flow token → ready; back closes sheet; double-tap guarded. | RV-1, API-5 | Test with 1 choice and 0-choice auto-resolve; flow token used once. |
| RV-3 | Media actions: "Open externally" (primary; OS handoff via url_launcher/intents depending on kind), "Download" only for direct HTTP(S) media; magnet/stream labels appropriate; header limitation notice when request needs custom headers. | RV-1, API-5/6 | Handoff service is injectable and tested; UI never claims headers were forwarded. |
| RV-4 | Download feedback: start download → close sheet → toast "Download started" with Cancel; compact progress pill above FAB; minimal downloads sheet (progress/cancel/open folder) reachable from pill/toast. | RV-3, API-6, DS-7 | Fake download stream updates progress/cancel/completion states; UI tests pass. |

### J. Shared feedback and updates (`UP`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| UP-1 | Toast host integration with app-wide controller: message queue, 4 s default (longer with action), action button accent ink, bottom offset clears FAB/sidebar action bar; semantics live region. | DS-7, SH-3 | Tests for queueing, action, auto-dismiss, and screen-reader announcement. |
| UP-2 | Dialog host integration: single active dialog, confirm/cancel callbacks, destructive styling, focus trap/restore, dismiss via scrim/Back/Esc. | DS-7, SH-4 | Tests for confirm, cancel, focus restore, back priority. |
| UP-3 | Update state wiring: app update check state machine + extension update state machine shared by sidebar and top bar; guard concurrent checks. | API-7/8, SB-10, MN-4 | Tests cover double-tap guard, in-flight state, completion. |

### K. Accessibility, platform and QA (`QA`)

| ID | Task | Depends on | Done when |
|---|---|---|---|
| QA-1 | Token contrast tests for every text role and accent preset both themes (>=4.5:1 text, >=3:1 controls); light-theme accent ink checks. | DS-1, DS-10 | Pure Dart test green; failing values break CI. |
| QA-2 | Widget tests for core flows: sidebar select toggle, long-press manage mode, action bar actions + confirmations (including built-in restrictions), pull-to-refresh update confirm, search overlay open/cancel/submit, filters, resolve sheet, app update dialog. | SB/MN/SO/RS/RV tasks | All major branches covered with fake repos; no network. |
| QA-3 | Golden tests dark + light: idle screen (desktop+phone), sidebar normal/manage mode (recipe + built-in), results with filters, search overlay, confirm dialog, resolve sheet, toast. | All UI components | Goldens committed and stable in CI. |
| QA-4 | Accessibility pass: semantics labels for icon-only buttons, selected/disabled/expanded states, text scale 200% checks, focus traversal order, reduce motion/transparency, hit target audit (≥44 dp). | All UI | Widget/audit tests pass; manual screen-reader smoke noted in PR. |
| QA-5 | Responsive tests: breakpoint 720 dp sidebar/drawer switch, phone 360/390, tablet 820, desktop 1280/1440; result list max-width; safe-area simulation. | SH-2, SB-12, MN-1 | Widget/golden tests at each width pass without overflow. |
| QA-6 | Performance: ensure search overlay blur is static (not scrolling content), cap blur sigma, use opaque scrim in low-end/reduced-transparency mode, virtualize long result lists, stop skeletons under reduced motion. | SO-1, RS-6 | Flutter profile build shows no jank in list scroll; performance checklist documented. |
| QA-7 | Manual smoke checklist per platform (Android, iOS, Windows, Linux) added to `docs/manual-verification.md`: add extension by URL, idle hint/FAB, search, filters, sidebar select/long-press actions, update confirmations, external open/download. | Phase 3/4 builds | Checklist exists and has been run on available hardware (iOS pending macOS). |
| QA-8 | CI checks: `flutter analyze`, `dart format --set-exit-if-changed`, `flutter test`; core boundary script verifying no site names/domains in OpenStream. | SH-1, scripts | CI green on PRs; boundary script fails on leaked source names. |

## 4. Definition of done — UI and extension-engine scope

- Sidebar: add-extension-by-URL input installs validated recipes with typed inline errors;
  extension list with tap select/unselect; long-press manage mode with bottom action bar
  (Update, Enable/Disable, Remove) where recipes update/remove via `updateUrl` with rollback
  and built-ins can only be enabled/disabled; pull-down extension update with confirmation.
- Main screen: centered "Tap here to search" + curly arrow to the floating search button;
  blurred floating search bar; results list with filter chips + filter-results input; top-right
  app update icon with confirmation dialog; resolve sheet and download feedback.
- Design system tokens/components applied everywhere; dark default + light; accent presets;
  blur/motion/accessibility rules respected.
- Extension engine: recipe schema validator + interpreters (search/resolve/aggregate),
  host-allowlist enforcement, extension manager (add/update/rollback/remove/seed) and unified
  registry with compiled built-ins; default recipes embedded and seeded.
- All flows covered by unit/widget/golden tests with fake repositories; offline `flutter test`,
  `flutter analyze`, `cargo test --workspace` clean; smoke-tested on Linux desktop and Android
  (Windows/iOS where available).
- No source names in the core repo; docs updated with any decided change.

## 5. Verification commands (once app exists)

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
flutter analyze
dart format --output=none --set-exit-if-changed .
flutter test
```

## 6. Open decisions

All defaults below are accepted; implement them unless the user says otherwise and record any
change in [migration-plan.md](migration-plan.md).

| # | Decision | Blocks | Status / default |
|---|---|---|---|
| 1 | Extension model for add/update/remove sidebar actions. | SB-2, SB-8/9/10, API-3, API-8 | **Resolved:** manifest/recipe extensions (primary, added/updated/removed by URL) + compiled-in Rust built-ins (non-removable escape hatch). See [architecture.md](architecture.md) §1/§4.2/§5 and [ux-spec.md](ux-spec.md) §9.1. |
| 2 | Mobile sidebar as drawer vs. always-visible rail. | SB-12, SH-2 | Accepted default: drawer below 720 dp. |
| 3 | Filter set for v0.1 (Source/Year/Sort + text filter). | RS-3 | Proposed as listed; add quality/language later. |
| 4 | Extensions selected for search by default. | API-1/SB-4 | Accepted default: all enabled extensions selected. |
| 5 | Manage mode single vs. multi-select. | SB-5 | Accepted default: single active row. |
| 6 | Settings/About entry point (single-main-screen rule). | SH-3 | Accepted default: small menu behind wordmark or sidebar footer → sheet. |
| 7 | App update source on desktop (package vs release page). | MN-4, API-7 | Accepted default: open release/store page; platform updater later. |
| 8 | Built-in management cues (Remove hidden, Update disabled with helper vs. both shown disabled). | SB-6 | Proposed as in ux-spec §9.7. |
| 9 | Recipe `updateUrl` layout and catalog publication (raw manifest per id on pinned branch/tag vs. release assets). | RE-10 | Accepted default: tagged raw manifest URL per id + `catalog.json`; finalize in Phase 2. |
