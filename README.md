# OpenStream

Cross-platform media discovery and resolution app. Flutter frontend, Rust backend embedded
via [`flutter_rust_bridge`](https://github.com/fzyzcjy/flutter_rust_bridge).

OpenStream is the successor to `eiga-cli`. The core stays source-neutral: site and catalogue
logic lives in compiled-in Rust extension crates in the separate
[`openstream-extensions`](https://github.com/HaimiyaKurotsuki/openstream-extensions)
repository.

- **Primary platforms:** Android, iOS, Windows, Linux (macOS/web/TV later)
- **Playback:** handed to the OS or external apps; no bundled player, webview, or torrent
  engine. Direct HTTP(S) downloads are handled by the Rust core.
- **Extensions:** Rust crates compiled into the app; no Python runtime and no runtime
  extension install/update.

## Status

Scaffold + architecture review. Implementation starts after the plan is approved.

## Docs

- [docs/architecture.md](docs/architecture.md) — proposed system design
- [docs/design-system.md](docs/design-system.md) — colour, type, spacing, motion, components
- [docs/ux-spec.md](docs/ux-spec.md) — single main screen + extension sidebar spec
- [docs/feature-plan.md](docs/feature-plan.md) — UI task breakdown mapped to phases
- [docs/migration-plan.md](docs/migration-plan.md) — phased migration from `eiga-cli`
- [AGENTS.md](AGENTS.md) — repository rules for contributors and coding agents
- [.agents/skills/README.md](.agents/skills/README.md) — project-local AI skills and provenance

## License

MIT — see [LICENSE](LICENSE).
