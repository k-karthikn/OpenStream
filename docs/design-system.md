# OpenStream design system

Status: **proposal for review**. Date: 2027-01-01. Companion specs:
[ux-spec.md](ux-spec.md) (layout and interaction) and
[feature-plan.md](feature-plan.md) (ordered implementation tasks).

OpenStream is a calm, dark-first utility app. The interface should feel native on every
primary platform (Android, iOS, Windows, Linux), stay legible in bright and dark rooms, and let
media results and extension controls be the loudest things on screen. This document is the
single source of truth for visual tokens; implementation values live in one Dart theme layer
once Phase 3 starts.

## 1. Design principles

1. **One type scale, restrained weights.** Most text is regular 400; 600 marks titles and
   actions; 700 is reserved for a page title. Hierarchy comes from size and position, not from
   making everything bold.
2. **Neutral surface ramp.** Cards and bars are near-neutral greys a few steps apart. Colour is
   spent only on the chosen accent and on status (success, warning, danger).
3. **Hairlines, not boxes.** Dividers are half-pixel lines inset from the leading edge, so a
   list reads as one grouped object instead of a stack of outlined cards.
4. **Motion acknowledges, it does not perform.** Presses respond on pointer-down, sheets slide
   from the edge, dialogs settle in. Nothing bounces, loops, or decorates for its own sake.
5. **Dark is the default; light is a full peer.** Every token has a light value, and all text
   and control colours meet WCAG AA in both themes.
6. **Touch first, desktop ready.** Every actionable target has at least a 44 × 44 logical-pixel
   hit area, focus rings are visible for keyboard users, and hover states exist on pointer
   devices.
7. **Quiet chrome, blur where it explains depth.** Frosted bars and overlays are used for
   floating or sticky layers only, with opaque fallbacks when transparency is reduced.

## 2. Colour tokens

Token names are logical roles. Use these names in Flutter (for example an `OsColors`
`ThemeExtension`) instead of raw hex values in widgets.

### 2.1 Surfaces

| Token | Dark (default) | Light | Use |
|---|---|---|---|
| `bg` | `#000000` | `#F2F2F7` | Page ground |
| `bgEl` | `#0E0E10` | `#F7F7FA` | Sheets, bottom bars, elevated backdrop |
| `surface` | `#1C1C1E` | `#FFFFFF` | Cards, grouped-list fill, inputs |
| `surface2` | `#2C2C2E` | `#ECECEF` | Pressed rows, nested fill, search field |
| `surface3` | `#3A3A3C` | `#E3E3E8` | Segmented track, switch-off, stronger controls |
| `surfaceRaised` | `#2C2C2E` | `#FFFFFF` | Floating cards, dialogs, tooltips |
| `raisedLine` | `rgba(255,255,255,0.09)` | `rgba(60,60,67,0.10)` | Hairline edge on floating surfaces |

### 2.2 Text

| Token | Dark | Light | Use |
|---|---|---|---|
| `label` | `#FFFFFF` | `#000000` | Primary text |
| `label2` | `rgba(235,235,245,0.60)` | `rgba(60,60,67,0.75)` | Secondary text, subtitles, placeholders on grey |
| `label3` | `rgba(235,235,245,0.32)` | `rgba(60,60,67,0.30)` | Tertiary/placeholder text, disabled glyphs |
| `label4` | `rgba(235,235,245,0.18)` | `rgba(60,60,67,0.16)` | Faint fills, grab handles, non-text hints |
| `labelDim` | `rgba(235,235,245,0.55)` | `label2` | Quiet readable text (never below 4.5:1) |

Rules:
- `label2` and `labelDim` must reach at least 4.5:1 on both `bg` and `surface`.
- `label3` is for placeholders/disabled controls only, not for reading text. Placeholders inside
  search fields on `surface2` use `label2` (or a stronger overridden value in light).
- Never use bare accent colour as small text in light theme; use `accInk` (section 2.4).

### 2.3 Lines

| Token | Dark | Light | Use |
|---|---|---|---|
| `sep` | `rgba(84,84,88,0.60)` | `rgba(60,60,67,0.29)` | Grouped-row dividers |
| `sepOp` | `rgba(84,84,88,0.34)` | `rgba(60,60,67,0.20)` | Dividers over blur/translucency |
| `hairline` | `0.5 px` | `0.5 px` | Divider thickness |

Row dividers are inset past the leading icon/avatar column; they never sit above the first row.

### 2.4 System palette and accents

| Role | Dark | Light |
|---|---|---|
| `blue` | `#0A84FF` | `#007AFF` |
| `green` | `#30D158` | `#34C759` |
| `red` | `#FF453A` | `#FF3B30` |
| `orange` | `#FF9F0A` | `#FF9500` |
| `yellow` | `#FFD60A` | `#FFCC00` |
| `teal` | `#40C8E0` | `#30B0C7` |
| `indigo` | `#5E5CE6` | `#5856D6` |
| `pink` | `#FF375F` | `#FF2D55` |
| `purple` | `#BF5AF2` | `#AF52DE` |
| `mint` | `#63E6E2` | `#00C7BE` |
| `brown` | `#AC8E68` | `#A2845E` |
| `grey` | `#8E8E93` | `#8E8E93` |

Accent tokens:

- `acc` — fill colour (buttons, selected chips, FAB, switches).
- `acc2` — pressed/darker fill.
- `onAcc` — text/icon colour placed on `acc` (near-black `#0C0E12` or white, chosen for contrast).
- `accSoft` — `acc` at 16% over the background (tinted buttons, badges).
- `accLine` — `acc` at 38% (selection highlight, focus tint, text selection).
- `accInk` — accent used as text/icon/focus ring. In dark it equals `acc`; in light it is a
  darker shade of the same hue that reaches 4.5:1 on both `bg` and `surface`.

Accent presets (user-selectable in settings, default **brand**):

| Preset | Dark fill | Light fill | Light `accInk` | On-accent (dark / light) |
|---|---|---|---|---|
| brand | `#A3E635` | `#84CC16` | `#4A7A0E` | `#0C0E12` / `#0C0E12` |
| lime | `#30D158` | `#34C759` | `#1A7F37` | `#000000` / `#000000` |
| sky | `#0A84FF` | `#007AFF` | `#0062CC` | `#FFFFFF` / `#FFFFFF` |
| orange | `#FF9F0A` | `#FF9500` | `#A85200` | `#000000` / `#0C0E12` |
| violet | `#BF5AF2` | `#AF52DE` | `#8944AB` | `#FFFFFF` / `#FFFFFF` |
| pink | `#FF375F` | `#FF2D55` | `#D70036` | `#FFFFFF` / `#FFFFFF` |
| red | `#FF453A` | `#FF3B30` | `#D70015` | `#FFFFFF` / `#FFFFFF` |
| teal | `#40C8E0` | `#30B0C7` | `#0071A4` | `#000000` / `#000000` |
| gold | `#FFD60A` | `#FFCC00` | `#8F5E00` | `#000000` / `#0C0E12` |

Status inks: `greenInk` / `orangeInk` / `goldInk` are light-theme darker variants for text
(keep ≥ 4.5:1); in dark theme they equal the system colour. Status fills always pair with the
matching on-colour (`#000` on bright green/yellow/orange/teal, white on red/blue).

## 3. Typography

System font stack (no bundled web font):
- iOS/macOS: SF Pro (system)
- Android: Roboto (system)
- Windows: Segoe UI (system)
- Linux: the platform UI sans (system); fall back to Inter if none is configured

Define one `TextTheme`; sizes are in logical pixels (sp) and scale with the OS text-size setting.
Line height and letter spacing move with size.

| Role | Size | Weight | Line height | Tracking | Use |
|---|---|---|---|---|---|
| `caption2` | 11 | 500 | 1.33 | +0.005em | Tab labels, badges, tiny meta |
| `caption` | 12 | 400–500 | 1.33 | 0 | Meta, helper text, axis labels |
| `footnote` | 13 | 400 | 1.38 | -0.004em | Subtitles, secondary lines |
| `subhead` | 15 | 400/600 | 1.33 | -0.01em | Values, dense list titles, buttons |
| `callout` | 16 | 400/600 | 1.4 | -0.01em | Dense list titles, inputs |
| `body` | 17 | 400 | 1.29 | -0.01em | Body and row titles |
| `title3` | 20 | 600 | 1.2 | -0.021em | Card/section titles, sheet headings |
| `title2` | 22 | 600 | 1.2 | -0.021em | Lead lines |
| `large` | 34 (30 on narrow phones) | 700 | 1.06 | -0.028em | Page title |
| `display` | 30 | 600 | 1.1 | -0.026em | Large inline figures only (fixed boxes) |

Semantic text roles:
- Row title: `body` 400; row subtitle: `footnote` `label2`.
- Card/section title: `body` 600.
- Button label: `body` 600 / `subhead` 600 (small).
- Section label: `footnote` `label2`, sentence case (never uppercase).
- Numbers, clocks, counters: `fontVariant: tabularFigures`.
- Long titles wrap with balanced wrapping; avoid mid-word breaks except on very narrow widths.

## 4. Spacing and layout

Base grid: 4 px. Practical scale:

| Token | Value | Use |
|---|---|---|
| `space1` | 4 | Icon/text micro gap |
| `space2` | 8 | Tight pairs, chip gaps |
| `space3` | 10 | Control rows, compact stacks |
| `space4` | 12 | Card gap, inline control gap |
| `space5` | 14 | List row horizontal rhythm |
| `space6` | 16 | Page padding, card padding |
| `space7` | 18 | Sheet padding |
| `space8` | 20 | Dialog padding, floating margins |
| `space9` | 24 | Section separation |
| `space10` | 32 | Large empty-state separation |

- Page horizontal padding: 16 (sidebar 16; main content 16 with max width for large desktops).
- Card padding: 16; card radius 14; cards separated by 12.
- Desktop content column max width ~1100 logical px for result lists; center it in the main pane.
- Touch target minimum 44 × 44 logical px (extend invisible hit areas, don't necessarily grow
  painted boxes).
- Safe areas: respect status bar/notch and bottom navigation/gesture insets. Sidebar action bar
  and FAB sit above the bottom inset.

## 5. Radii, borders, elevation

| Token | Value | Use |
|---|---|---|
| `rXs` | 7 | Tiny pills |
| `rSm` | 8 | Small buttons, icon squares |
| `rMd` | 10 | Search fields |
| `rBase` | 12 | Buttons, inputs |
| `rCard` | 14 | Cards, list groups |
| `rLg` | 16 | Dialogs, preview tiles |
| `rXl` | 22 | Bottom sheets top corners, toasts |
| `rFull` | 999 | Chips, circular icon buttons, switches, FAB |

- Prefer fills and hairlines over drop shadows. Floating layers use a 0.5 px light hairline plus
  a soft shadow (`0 20px 60px -12px rgba(0,0,0,0.5)` for dialogs; `0 10px 30px -6px
  rgba(0,0,0,0.5)` for toasts).
- Focus ring: 2 px `acc` outline, 2 px offset (or inset ring on fields).
- Frosted surfaces:
  - Bars/sticky headers: `saturate(180%) blur(10px)` at ~94% opacity of `bgEl`.
  - Toasts: `saturate(180%) blur(20px)` at ~88% of `surface2`.
  - Modal scrim: `rgba(0,0,0,0.40)` + `blur(2px)`.
  - Search overlay scrim: `rgba(0,0,0,0.35–0.50)` + `blur(12–20px)` (see UX spec).
  - Opaque fallback when blur is unsupported or Reduce Transparency is enabled.
- Icons: single outline icon set, 1.7 px stroke at 24 px, 2.0–2.4 when active or in tiny
  controls; filled variants only for selected states.

## 6. Motion

| Token | Value | Use |
|---|---|---|
| `ease` | `cubic-bezier(0.32, 0.72, 0, 1)` | Default enter/exit |
| `fast` | 140 ms | Press feedback, hover, chip selection |
| `med` | 220 ms | Fade/scale, toast, color changes |
| `sheet` | 340 ms `ease` | Bottom sheet slide-up |
| `dialog` | 280 ms `ease` | Dialog pop-in |
| `pressScale` | 0.97 | Controls/buttons |
| `pressScaleSm` | 0.92 | Small round icon buttons, chips |
| `pressScaleCard` | 0.985 | Large tappable cards |

Rules:
- Press feedback happens on pointer-down, not release.
- Rows highlight with `surface2` / `pressFill` instead of scaling.
- No decorative bounce, shimmer loops (loading skeletons may pulse slowly and stop under
  reduced motion), or endless animations.
- Respect `prefers-reduced-motion` / platform "remove animations": replace transforms with
  opacity changes or instant state.
- Respect reduce-transparency: replace blur with opaque surfaces.

## 7. Core components

### 7.1 Buttons
- Primary: `acc` fill, `onAcc` label, radius 12, padding 14 × 18, body 17/600; pressed `acc2`
  and scale 0.97.
- Secondary: `surface2` fill, `label` text.
- Tinted: `accSoft` fill, `accInk` text.
- Danger: `red` at 15% fill, `red` text.
- Ghost/quiet: no fill, `accInk` text; quiet secondary uses `label2`.
- Small: padding 8 × 14, `subhead`/600, radius 8, hit area extended to 44 px.
- Disabled: opacity 0.32, no pointer events.

### 7.2 Icon button
- 36 × 36 circle (or 32–40 for specific contexts), `surface` fill, `label` icon; pressed scale
  0.92; hit area extended to 44 px; active/tinted state `accSoft` + `accInk`.

### 7.3 Chips and segmented controls
- Filter chips: pill, `surface` fill, `label` text, padding 6 × 13, 14/400; selected = `acc`
  fill + `onAcc` (or neutral `surface3` when used as multi-filter chrome); height 32 with hit
  area 44. Horizontal strips scroll sideways and never trap vertical scroll.
- Segmented: `surface3` track, radius ~9, selected segment raised (`#636366` dark / white
  light); used for two-to-four exclusive options.

### 7.4 Text fields and search
- Field: `surface` or `surface2` fill, radius 10–12, padding 13 × 15, body 17, no border;
  focus ring 2 px inset `acc`; placeholder `label3` (or `label2` on grey search fills).
- Search field: leading search glyph, clear button when non-empty, optional trailing count.
- Results filter field: compact variant of search field, same tokens.

### 7.5 Cards and grouped lists
- Card: `surface`, radius 14, padding 16, no border.
- Grouped list: rows separated by inset hairlines; row title/body + subtitle/footnote; leading
  icon or avatar 30–40; trailing value/chevron/control.
- Tappable rows: pressed fill `surface2`, no scale.

### 7.6 Sheets, dialogs, toasts
- **Bottom sheet:** `bgEl` (light: `bg`), top radius 22, grab handle 36 × 5 in `label4`,
  padding 8/18/20 + bottom safe area, max-height 90% (or visual viewport above keyboard),
  slides up; scrim dims and blurs 2 px. Use for resolve choices, downloads, settings groups.
- **Confirmation dialog:** centered, `surfaceRaised`, radius 16, padding 20, width
  min(84vw, 300px) (wide: min(94vw, 440px)); hairline edge + soft shadow; pop-in 280 ms. Title
  `title3`/600, message `subhead` `label2`, actions stacked or in one row per platform; primary
  action accent, destructive action red.
- **Toast:** bottom-centered above navigation/FAB, `surface2` at 88% + blur 20, radius 22,
  padding 11 × 20, `subhead`/500, max-width 88vw; optional action in `accInk`; auto-dismiss
  ~4 s (longer with action), tap target 36+ with 44 hit area.

### 7.7 Empty states and hints
- Centered, quiet: one short line in `label`/`title3` and one helper line in `label2`/`footnote`.
- Hand-drawn curved arrow in `label3` or `accInk` at reduced opacity; optional slow fade/float
  once on first appearance, disabled under reduced motion.
- No illustrations that compete with the main action.

### 7.8 Skeletons and progress
- Skeleton rows: `surface2` rounded bars on `surface`, subtle pulse (1.2–1.6 s), static under
  reduced motion.
- Linear progress: 4 px track `surface2`, fill `acc`, radius full.
- Indeterminate spinners: 18–24 px, `acc`; no spinners inside every row (use one header/banner
  or inline small spinner only while that row is busy).

## 8. Accessibility

- Contrast: body/secondary text ≥ 4.5:1; large text and icons ≥ 3:1; control boundaries
  (switches, checkboxes) ≥ 3:1. Test accent presets in both themes.
- Increased contrast: strengthen secondary labels, separators, and status colours (mobile OS
  high-contrast setting); float surfaces can fall back to opaque.
- Dynamic type / text scaling: layout must survive 200% text without clipping key actions;
  icon+label rows wrap rather than truncate critical labels.
- Focus order follows visual order; focus rings always visible for keyboard/remote navigation.
- Screen-reader labels for icon-only buttons (e.g. "Update app", "Search", "Remove
  extension"), state announcements for selection/enable/update changes, and live regions for
  toast/status messages.
- Hit targets never smaller than 44 × 44 (invisible padding allowed).
- Colour is never the only signal: selected rows carry a checkmark/tint, disabled rows carry
  a "Disabled" label or dimming, errors include text + icon.

## 9. Flutter mapping (Phase 3)

- One `ThemeData` pair (dark default, light) built from a single `ThemeExtension` exposing the
  tokens above; no hardcoded colors in widgets.
- `TextTheme` maps the roles; use `MediaQuery.textScalerOf(context)` for OS scaling.
- Use Material 3 primitives where they fit (ripple disabled/replaced with custom press states)
  and custom widgets for window chrome/blur (`BackdropFilter`, `ImageFilter.blur`).
- Persist user choice: theme mode (system/dark/light), accent preset; default dark + brand.
- Test token contrast in unit tests and golden tests for both themes.
- Respect platform settings: reduce motion (`MediaQuery.disableAnimations`), high contrast
  (`MediaQuery.highContrast`), bold text.
- Blur performance: avoid full-screen live blur on low-end Android; cap blur sigma and skip
  animated blur behind scrolling lists; use opaque fallback when `disableAnimations` or a
  performance mode is on.
