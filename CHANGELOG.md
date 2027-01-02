# Changelog

All notable changes to OpenStream are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2027-01-02

### Added
- **Rust core (`openstream-api`, `openstream-core`):**
  - Source-neutral extension contract (`EXTENSION_API_VERSION = 1.0.0`), typed search/resolve
    flow outcomes, and recipe schema v1 with strict validation and safety limits.
  - Generic recipe engine (search/crawl/resolve/aggregate interpreters) including templated
    regex filter patterns and host-allowlist enforcement across redirects.
  - Extension manager/store with HTTPS-only add-by-URL, atomic install, enable/disable/select
    persistence, update checking/apply with rollback, built-in protections, and
    missing-dependency tracking.
  - Concurrent search fan-out with per-source coverage, deterministic merging/ranking/dedupe,
    and parity-tested smart title matching.
  - Streaming direct HTTP(S) download manager with progress events and cancellation, plus
    OS/external-app handoff decisions.
- **FRB bridge (`openstream-bridge`):**
  - Typed API for initialization (seeding embedded default recipes from
    `openstream-extensions-bundle`), extension management, search, resolve flows, downloads,
    app update checking, and settings persistence.
- **Flutter UI:**
  - Single main screen with responsive extension sidebar (persistent at >=720 dp, drawer below
    720 dp), add-by-URL input, tap select/deselect, long-press manage bar, pull-to-refresh and
    desktop refresh update checks, idle curly-arrow hint, blurred floating search overlay,
    client-side result filters/sorting, resolve bottom sheet, downloads sheet, and dark/light
    theme with accent presets.
- **Tooling & CI:**
  - Source-neutral boundary check script (`scripts/check-boundaries.py`), version bump script
    (`scripts/bump-version.py`), desktop archive/Debian packaging scripts, Windows Inno Setup
    installer definition, Android release build, and iOS build configuration (manual macOS
  verification; not in CI).

### Notes
- No bundled player, webview, or torrent engine; playback and magnets are handed off to the
  OS or external apps.
- `openstream-extensions` ships the v0.1 default recipe bundle; sources requiring external
  sidecar binaries are deferred from v0.1.
