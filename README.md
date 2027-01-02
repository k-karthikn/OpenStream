# OpenStream

Cross-platform media discovery and resolution app. Flutter frontend, Rust backend embedded
via [`flutter_rust_bridge`](https://github.com/fzyzcjy/flutter_rust_bridge).

OpenStream is the successor to `eiga-cli`. The core stays source-neutral: site and catalogue
logic lives in declarative recipe manifests and compiled built-in crates in the separate
[`openstream-extensions`](https://github.com/HaimiyaKurotsuki/openstream-extensions)
repository (or in a recipe URL the user adds).

- **Primary platforms:** Android, iOS, Windows, Linux (macOS/web/TV later)
- **Playback:** handed to the OS or external apps; no bundled player, webview, or torrent
  engine. Direct HTTP(S) downloads are handled by the Rust core.
- **Extensions:** manifest/recipe extensions fetched by HTTPS URL and run by a generic Rust
  recipe engine (add, update, remove, enable/disable from the sidebar) plus compiled-in Rust
  built-ins for sources a recipe cannot express. No Python runtime and no downloaded
  executable code.

## Status

OpenStream `0.1.0` core, bridge, Flutter UI, and embedded default recipe bundle are
implemented and verified offline. Fresh installs seed the default recipes from
`openstream-extensions-bundle` (`RE-8`). See the progress checklist in
[docs/migration-plan.md](docs/migration-plan.md), [docs/releases.md](docs/releases.md), and
[docs/building.md](docs/building.md) for build and verification instructions.

## Docs

- [docs/architecture.md](docs/architecture.md) — proposed system design
- [docs/design-system.md](docs/design-system.md) — colour, type, spacing, motion, components
- [docs/ux-spec.md](docs/ux-spec.md) — single main screen + extension sidebar spec
- [docs/feature-plan.md](docs/feature-plan.md) — UI task breakdown mapped to phases
- [docs/migration-plan.md](docs/migration-plan.md) — phased migration from `eiga-cli`
- [AGENTS.md](AGENTS.md) — repository rules for contributors and coding agents
- [.agents/skills/README.md](.agents/skills/README.md) — project-local AI skills, multi-agent setup, and provenance

## AI agents

Canonical instructions live in [AGENTS.md](AGENTS.md) (`CLAUDE.md` and `GEMINI.md` import it).
Project-local skills live in `.agents/skills/` (symlinked for Claude Code and Copilot), and the
`rust-anything` MCP server is pre-wired for OpenCode, Claude Code, Codex, Antigravity, Cursor,
and Gemini CLI. See [.agents/skills/README.md](.agents/skills/README.md) for the config map.

## License

MIT — see [LICENSE](LICENSE).
