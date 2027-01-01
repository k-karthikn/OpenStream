# OpenStream UX specification

Status: **proposal for review**. Date: 2027-01-01. Tokens referenced here are defined in
[design-system.md](design-system.md). Ordered tasks are in [feature-plan.md](feature-plan.md).

## 1. Shell overview

The app has **one main screen** and a **persistent extension sidebar** (a drawer on phones).
Everything secondary opens as an overlay, bottom sheet, dialog, or toast over that same screen.

```text
Desktop / tablet (>= 720 dp)                    Phone (< 720 dp)

┌──────────────┬───────────────────────────┐    ┌───────────────────────────┐
│ [Add URL… ]  │                    [⟳ app] │    │ [☰]              [⟳ app] │
│              │                           │    │                           │
│ ▢ Ext A   ✓  │      Tap here to search   │    │      Tap here to search   │
│ ▢ Ext B      │             ╲             │    │             ╲             │
│ ▢ Ext C   ✓  │               ╲           │    │               ╲           │
│              │                           │    │                           │
│              │                     (🔍)  │    │                     (🔍)  │
│ [update][x]  │                           │    │                           │
└──────────────┴───────────────────────────┘    └───────────────────────────┘
  sidebar 288–296 dp    main pane                   sidebar = slide-over drawer
```

- Sidebar width: 296 dp on desktop/tablet, separated from the main pane by a 0.5 px hairline;
  on phones it slides in from the leading edge (width `min(86vw, 320 dp)`) over a dimmed scrim.
- Main pane content is centered with a max width of ~1100 dp on large windows.
- All layout respects safe areas; sidebar and FAB clear the bottom inset.
- Single main screen always shows the same layers: top bar, idle/results body, floating search
  button, and optional overlays.

## 2. Sidebar

Three regions, top to bottom:

```text
┌─────────────────────────────┐
│  [+ Add extension URL…  →]  │  top: add-extension input
├─────────────────────────────┤
│  [A] Ext A          v1.2  ✓ │
│  [B] Ext B          v2.0    │  middle: extension list
│  [C] Ext C   disabled       │  (pull down to check for updates)
│                             │
├─────────────────────────────┤
│   [↻ Update] [⏻ Disable] [🗑]│  bottom: management icons, only
└─────────────────────────────┘  after long-press selects an extension
```

### 2.1 Top — add extension input

- A single-line field pinned at the top of the sidebar:
  - placeholder: **"Add extension by URL"**
  - leading link/plus glyph, trailing submit icon button (arrow/plus) that is enabled when the
    field is non-empty; pressing Enter/Return submits too.
- States: idle, focused (`acc` ring), pasting, validating (small inline spinner), error inline
  below the field, success (row appears in the list with an entrance fade and a toast
  **"Extension added"**).
- URL validation accepts `https://` URLs only; whitespace is trimmed.
- Submitting fetches the manifest (a declarative recipe extension), validates it in the core,
  installs it, and adds a row. Inline error messages distinguish: invalid URL (not HTTPS),
  unreachable/timeout, invalid manifest/schema, `apiVersion`/`minAppVersion` too new for this
  app, duplicate id (already added), and id conflicts with a built-in. Recipes are data only
  — installing never downloads executable code (see [architecture.md](architecture.md) §4.2
  and §5).

### 2.2 Middle — extension list

Each row:

- leading monogram/avatar 36 dp (letter on `surface2` or extension icon), title (`body` 400),
  secondary line (`footnote` `label2`) with version and state, plus a quiet kind label
  (**"Built-in"** or added/recipe) where useful; optional trailing badge for "Update available"
  (accent dot) or "Disabled" (`label2`).
- Built-in (compiled) extensions and recipe extensions look the same in normal use; only
  management differs: built-ins can be selected, enabled/disabled, and searched, but cannot
  be removed or updated individually (they update with app releases).
- A recipe whose required dependencies are missing (aggregate/dependent recipes) stays listed
  in an error state with an inline **"Requires <id>"** note and cannot be selected for search.
- **Tap = select / unselect for search.** A selected row shows a trailing check in `accInk`
  inside an `accSoft` circle (or `acc` fill with `onAcc` check); an unselected row shows a faint
  ring in `label3`. Disabled extensions cannot be selected; tapping one shows a toast
  **"Enable this extension to search it"**.
- **Long press = management selection.** Enters manage mode for that row (light haptic):
  - the row gets a `surface2`/`accSoft` highlight and a subtle scale/underline cue;
  - the bottom action bar slides in;
  - tapping another row while in manage mode switches the managed row (does not toggle search
    selection); tapping outside the list / pressing Back/Esc / tapping the active row's close
    affordance exits manage mode.
- Pull-down at the top of the list triggers the extension update flow (section 5.2):
  pull indicator → check → confirmation dialog if updates exist, otherwise a toast.
  - Desktop equivalent (where pull is awkward with a mouse): a small refresh icon button in
    the list's header row and `Ctrl/Cmd+R`; both open the same flow.
- List states:
  - loading: 3–4 skeleton rows;
  - empty: centered small empty state **"No extensions yet"** + helper **"Add one with a URL
    above"**;
  - error loading: inline message + Retry;
  - disabled rows: dimmed to 0.45 opacity, still long-pressable so they can be enabled.

### 2.3 Bottom — management action bar

- Hidden unless manage mode is active. Slide-up/fade 220 ms; frosted `bgEl` bar with top
  hairline; bottom safe-area padding; three icon buttons (each 44 × 44 hit area with
  `caption` label underneath):
  1. **Update** — refresh/arrow icon; disabled (opacity 0.32) with caption **"Check"** /
     helper when no update is available; for built-ins the action is disabled with helper
     **"Updates with app"**. For recipes, tap opens a confirmation dialog **"Update <name>?"**
     (body: **"Version <x.y.z> will be installed from its update URL."**) → progress state on
     the row → toast on success/failure. A failed update keeps the installed version.
  2. **Disable / Enable** — power icon that flips based on current state. Applies immediately
     (no confirmation) with a toast **"<name> disabled"** / **"<name> enabled"**. Disabling
     deselects the extension from search if it was selected.
  3. **Remove** — trash icon in `red`, shown for recipe extensions only (hidden for built-ins).
     Destructive confirmation dialog **"Remove <name>?"** with body **"This removes the
     extension, its cache, and its saved settings from OpenStream."**, actions **Remove**
     (red) and **Cancel**. On confirm, row is removed with a fade and a toast (Undo restores
     the previous manifest if it is still available locally).
- The action bar disappears with the same animation when manage mode ends.

## 3. Main screen

### 3.1 Top bar

- Left: app wordmark/title on desktop; on phones a hamburger/menu icon button that opens the
  extension drawer.
- Right: **app update icon button** (circle 40 dp, `surface` fill, arrow/download glyph).
  - Show a small accent dot when an update is known to be available.
  - Tap → app update flow (section 5.1).
- The top bar is transparent over the page ground; no heavy app bar shadow.

### 3.2 Idle state — the first thing a user sees

- Centered in the main pane:
  - big line: **"Tap here to search"** (`title2` 600 or `large` scaled for width, `label`),
  - optional helper line below: **"Search across your selected extensions"** (`footnote`
    `label2`),
  - a hand-drawn **curly arrow** in `label3`/`accInk` that curves from the text toward the
    floating search button at the bottom-right. It must remain inside the pane on every
    aspect ratio (mirror/rotate for phone/desktop widths if needed) and never overlaps the FAB.
  - The arrow may animate a gentle one-time draw/fade when the idle state first appears; static
    under reduced motion.
- The idle hint disappears once results are on screen; it returns when the query/results are
  cleared.

### 3.3 Floating search button

- Circular FAB 56 dp at the bottom-right, 20 dp margin + safe area, `acc` fill, `onAcc` search
  glyph, soft accent-tinted shadow, pressed scale 0.93, tooltip/semantics **"Search"**.
- Always reachable on the main screen (including while results are shown).
- Tap opens the search overlay.

### 3.4 Floating search overlay

- On tap, a full-window overlay fades in (~220 ms):
  - background scrim: `rgba(0,0,0,0.35–0.50)` + `blur(16–20px)` over the whole app (sidebar and
    main), respecting reduce-transparency → opaque fallback;
  - a floating search bar near the top (16 dp margins, below safe area; max width 640 dp,
    centered): `surfaceRaised` (frosted) fill, radius 16, min-height 52, hairline `raisedLine`,
    soft shadow, leading search glyph, clear (×) button when non-empty, trailing **Cancel**
    text/icon.
  - the field autofocuses and the system keyboard opens on phones.
- Actions:
  - **Submit** (keyboard Search/Enter): close overlay, run search with the entered query.
  - **Clear** empties the field and keeps focus.
  - **Cancel / tap scrim / Back / Esc** closes the overlay without changing the current
    results (and restores the previous main state).
- Empty submit is ignored (field shake is too much; just keep focus or close gracefully).
- Optional later: recent queries chips under the bar; not required for v0.1.

### 3.5 Results state

When a search is submitted the main body switches to results:

```text
┌──────────────────────────────────────────────┐
│  [☰]                            [⟳ app]      │
│  Search: "<query>"                    Edit   │
│  [All] [Ext A] [Ext C]   [Year ▾] [Sort ▾]   │  filter chips (horizontally scrollable)
│  [⌕ Filter results…                        ] │  compact search filter input
│  12 results · 1 source timed out              │  footnote status (quiet)
│  ┌────────────────────────────────────────┐  │
│  │ [A] Movie title one                    │  │
│  │     2024 · Ext A · HD            ›     │  │
│  └────────────────────────────────────────┘  │
│  …                                            │
│                                         (🔍)  │  floating search button stays
└──────────────────────────────────────────────┘
```

- **Header line:** current query in `title3`/600 (truncated with ellipsis, tap "Edit" or the
  query to reopen the search overlay prefilled). On phones this can be a compact line.
- **Filters row:** horizontally scrollable chips, 32 dp tall with 44 dp hit areas:
  - Source: `All` + one chip per extension that participated in the search (with result
    counts). Selecting a source chip is exclusive (`All` or one source).
  - Year: dropdown/chip menu (`Any year` + years present in results).
  - Sort: `Relevance` (default) / `Year` / `Title`.
  - Selected filter chip uses `acc` fill + `onAcc`; unselected uses `surface` + `label`.
  - Filters operate on the current result set (client-side, immediate, no re-query) unless
    noted otherwise in the filter settings; changing filters must not refetch extensions by
    default.
- **Filter results input:** compact text field (`surface2`, radius 10, height ~44, leading
  search/filter glyph, clear ×) that narrows the visible list live by title/source text
  (debounced ~100 ms if large). It is independent of the primary query. Placeholder:
  **"Filter results"**.
- **Status line:** subtle coverage/truncation/error summary (`footnote` `label2`), e.g.
  **"12 results · 1 source timed out"**; tappable later to show per-source coverage details
  in a sheet. Errors never block successful results.
- **Result rows:** grouped-list/card rows with hairline separators:
  - leading 36–40 dp source monogram/thumbnail placeholder; title (`body` 400, wraps to 2
    lines max), meta line (`footnote` `label2`: year · source · kind/quality), trailing
    chevron;
  - pressed fill `surface2`; no scale;
  - tapping opens the resolve sheet (section 4.2).
- **States:**
  - **Loading:** header/filters stay visible; list shows 5–6 skeleton rows and the status line
    shows a small spinner + **"Searching N extensions…"**; per-source progress can update the
    status line as sources finish.
  - **No results:** centered empty state **"No results for \"<query>\""** + helper **"Try a
    different title or check the selected extensions"**; filters row still visible if results
    were filtered to empty (show **"No results match these filters"** + Clear filters button).
  - **All failed:** centered **"Couldn't reach the selected extensions"** + helper with the
    first error + **Retry** button.
  - **Filtered to empty:** distinct copy from remote no-results (see above).
- Editing the query: tap the query text or the FAB to reopen the overlay prefilled; submit
  replaces the result set (with the floating overlay again, background blurred).

## 4. Overlays that keep the single-screen model

### 4.1 Confirmation dialog

Used for app update, extension update, single-extension update, and remove. Shared component
from design-system section 7.6:
- title, short body (never scrollable for normal copy), two actions: Cancel (quiet) and the
  confirming action (`Update` accent, `Remove` red). Destructive actions never default-focused.
- Back/Esc/tap scrim cancels.

### 4.2 Resolve / result sheet

- Tapping a result opens a bottom sheet (`bgEl`, grab handle, radius 22) with:
  - title + source + year;
  - resolving spinner while the extension resolves;
  - if choices are needed: list of release/quality options (grouped rows); selecting one
    resolves to a `MediaRequest`;
  - result actions: **Open externally** (primary) and **Download** (when direct media is
    supported); if only a magnet/stream exists, show the appropriate hand-off label;
  - errors shown inline with Retry; Cancel closes.
- This is the only path to playback/download actions; the main screen stays results-only.

### 4.3 Download feedback

- Starting a download closes the sheet and shows a bottom toast **"Download started"** with an
  **Undo/Cancel** action where possible; progress appears as a compact status pill above the
  bottom-right FAB or in the downloads sheet (opened from the toast/status pill).
- Download management UI details are specified in Phase 3 tasks; no new top-level screen is
  added.

## 5. Update flows

### 5.1 App update (top-right icon)

1. Tap app update icon.
2. If an update check is needed, run it:
   - checking: icon shows a brief inline spinner; prevent double taps.
   - no update: toast **"OpenStream is up to date"**.
   - error/offline: toast **"Couldn't check for updates"** (retry on next tap).
3. Update available → **confirmation dialog**:
   - title: **"Update OpenStream?"**
   - body: **"Version <x.y.z> is available. You'll leave the app to install it."**
   - actions: **Not now** (quiet) / **Update** (accent).
4. Confirm → hand off to the platform store/release page (Android/iOS store, Windows/Linux
   package or release page). The app never self-replaces binaries on mobile.

### 5.2 Extension update (pull-down on the sidebar list)

1. Pull down past threshold on the extension list → refresh indicator; spinner in the list.
2. Check for extension updates.
   - none: toast **"Extensions are up to date"**.
   - error/offline: toast **"Couldn't check for extension updates"** (list unchanged).
3. Updates available → **confirmation dialog**:
   - title: **"Update extensions?"**
   - body: **"<N> update(s) available: <names>"** (single line per name if >1; cap listing
     with "+n more").
   - actions: **Cancel** / **Update** (accent).
4. Confirm → apply updates with per-row progress/busy state; on completion toast
   **"<N> extension(s) updated"**; failures reported with the extension name and reason,
   successful rows updated.
5. Dismissing/cancelling leaves existing versions untouched.
6. Single-extension update from the bottom action bar uses the same confirmation/progress
   pattern with that extension's name.

**Backend behavior:** the core checks each recipe extension's `updateUrl` (falling back to
its original source URL) for a newer `version`. Compiled built-ins are skipped because they
update with app releases. Confirming fetches, validates, and atomically swaps each manifest
while keeping the previous copy for rollback; a failed validation or network update leaves
the installed version untouched and reports the reason. Removing an extension clears its
manifest, extension cache, and `extensions.<id>` settings.

## 6. Interaction and gesture summary

| Where | Gesture | Result |
|---|---|---|
| Sidebar row | Tap | Toggle selected for search (disabled rows: toast) |
| Sidebar row | Long press | Enter manage mode for that row; show bottom action bar |
| Sidebar row (manage mode) | Tap another row | Move management selection to it |
| Sidebar bottom bar | Tap Update / Enable-Disable / Remove | Confirm + run action |
| Sidebar list | Pull down | Check extension updates → confirmation |
| Sidebar list (desktop) | Refresh icon / Ctrl-Cmd+R | Same extension update flow |
| Main idle | Tap "Tap here to search" text | Opens search overlay (same as FAB) |
| Main | Tap FAB | Open blurred search overlay |
| Search overlay | Enter/Search | Submit query, close overlay, show results |
| Search overlay | Cancel / scrim / Back / Esc | Close without changing results |
| Results | Tap filter chips / filter input | Client-side filter of current results |
| Results | Tap query / Edit | Reopen search overlay prefilled |
| Result row | Tap | Open resolve sheet |
| Top-right app update | Tap | App update check → confirmation |
| Dialog / sheet / overlay | Back / Esc / scrim | Cancel/close top-most layer first |

Back-button priority on Android: close dialog → close sheet → close search overlay → exit
manage mode → close drawer → exit app.

Keyboard (desktop): `Ctrl/Cmd+F` or `/` focuses/opens search; `Esc` closes the top layer;
`Tab` follows visual order with visible focus rings; `Enter` activates rows/buttons.

## 7. State model needed by the UI

```text
AppState
  extensions: List<ExtensionRow>
    id, name, monogram/icon, version, description
    kind: builtin | recipe
    sourceUrl?, updateUrl?, missingRequires[]
    enabled, selectedForSearch, updateAvailable
    status: idle | checking | updating | error(message)
  extensionListState: loading | ready | empty | error
  addExtension: idle | submitting | error(code, message) | success(extensionId)
  manageMode: { activeExtensionId? }       // non-null = action bar visible
  extensionUpdates: idle | checking | available(list) | updating(progress) | error
  appUpdate: idle | checking | available(version) | error
  theme: mode(dark default | light | system), accentPreset(brand default)
  search:
    query, submittedQuery
    loading, coverage: per-extension status
    results: List<ResultRow>
    filters: source(all | id), year(any | yyyy), sort(relevance | year | title)
    localFilter: String
    error (all failed)
  overlay: none | searchBar
  resolveSheet: closed | resolving(resultId) | choices | ready(media) | error
  downloads: compact progress model (Phase 3)
  dialogs/toasts: single active dialog, toast queue
```

Rules:
- `selectedForSearch` persists across restarts; disabled extensions cannot be selected.
- Changing filters/localFilter is instant and never triggers network work.
- Search can only start when at least one extension is enabled + selected; if none, show a
  toast/dialog **"Select at least one extension"** and keep the overlay open.
- Manage mode ends when its row is removed/disabled? (Disable keeps manage mode; Remove exits.)

## 8. Responsive and platform notes

- **Android:** Material back handling; haptics on long-press; system share/intent chooser for
  external playback; downloads to scoped storage dir provided by core; keyboard pushes the
  search bar/viewport properly.
- **iOS:** sheet swipe-down to dismiss; safe-area insets for notch/home indicator; share sheet
  for external open; dynamic type up to 200%; no background execution assumption for downloads
  in v0.1.
- **Windows / Linux desktop:** pointer hover states (`surface2` tint on rows, tooltips on
  icon-only buttons), window min size proposal 640 × 480, keyboard shortcuts, scrollbars
  styled subtle; drawer becomes persistent sidebar at >= 720 dp width.
- **Tablet:** persistent sidebar when width allows; results column centered.
- Blur performance: the search overlay blur is static behind the bar (not animated with
  scrolling); on low-end Android or reduced transparency, use a dimmed opaque scrim.

## 9. Open questions for review

1. **Extension model — resolved:** hybrid manifest/recipe extensions (primary runtime format;
   add/update/remove/enable/disable by URL) plus compiled-in Rust built-ins (escape hatch;
   non-removable, update with app releases). See [architecture.md](architecture.md) §1, §4.2,
   and §5. All sidebar flows in this spec are active; nothing is feature-flagged.
2. **Mobile sidebar:** confirm slide-over drawer on phones vs. always-visible narrow rail.
   Proposed: drawer below 720 dp, persistent above.
3. **Result filters:** proposed set is Source / Year / Sort + text filter. Confirm whether
   additional filters (quality, language, size) should exist for v0.1.
4. **Selected-by-default:** should all enabled extensions start selected for search?
   Proposed: yes.
5. **Manage mode exit gesture:** proposed tap outside/Back/Esc/row tap; confirm whether
   multi-select management is needed (current spec is single active row).
6. **Settings / about / extensions info entry point:** not specified yet; proposed to keep a
   small menu behind the app title/wordmark or a settings icon in the sidebar footer,
   opening a sheet, so the single-main-screen rule holds. Confirm.
7. **Built-in management cues:** proposed to hide Remove for built-ins and disable Update with
   the helper "Updates with app". Confirm this vs. showing both disabled with reasons.
8. **Copy strings:** proposals above are drafts; confirm wording or localize later.
