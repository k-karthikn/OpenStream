# Project-local AI skills

This directory holds the skills OpenStream developers and agents use in this repository.
They are committed to the repo so every checkout has the same workflow and stack guidance.
Nothing here is installed globally.

OpenCode discovers `.agents/skills/` automatically. The repository's `opencode.json` also lists
`.agents/skills` explicitly so these copies take precedence over same-named global skills
(especially the Rust, Flutter/Dart, design, and workflow skills). It also wires the
`rust-anything mcp` MCP server (requires the `rust-anything` CLI installed locally).

## Groups

- **Rust:** `rust-skills`, `rust-best-practices`, `rust-review`, `rust-port`, `rust-anything`

`rust-anything` is the parity-check harness for Python → Rust ports: record the original's
behavior, replay inputs against Rust, diff, and gate. Use it for behavior-parity units (matching,
parsing, extension logic) rather than treating it as a whole-app scaffolder — OpenStream's Flutter
UI and external-player handoff are new code, not a line-by-line port.
- **Flutter / Dart:** all official `flutter-*` and `dart-*` skills
- **Product UI:** `interface-design`, `ui-ux-pro-max`, `frontend-design`
- **Delivery workflow:** `systematic-debugging`, `test-driven-development`, `code-review`,
  `writing-plans`, `using-git-worktrees`, `finishing-a-development-branch`

See [PROVENANCE.md](PROVENANCE.md) for sources, pinned commits, and licenses.

## Adding a skill

- Prefer a skill with a known open-source license; copy its license into the skill directory.
- Update `PROVENANCE.md` in the same change.
- Keep skills specific to this project. Do not copy unrelated skills just to fill the directory.
- Never add project skills to `~/.agents/skills` or edit the global OpenCode config for repo work.
