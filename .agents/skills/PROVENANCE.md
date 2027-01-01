# Skill provenance

All skills under `.agents/skills/` are project-local vendored copies of open-source Agent Skills.
The global `~/.agents/skills` directory is intentionally not modified. Licenses are kept inside
each copied skill directory.

Versions below were fetched on 2027-01-01.

| Skill(s) | Source | Commit | License | Notes |
|---|---|---|---|---|
| `rust-skills` | https://github.com/leonardomso/rust-skills | `0e94a9e517cb2539bfd30694f5d785f610c27374` | MIT | `SKILL.md`, `rules/`, `references/`, `LICENSE` |
| `rust-anything` | https://github.com/erkamyaman/rust-anything | `48ca811a623498d378918a48a6a7f8cfd66003b5` | MIT | v6.5.0; `skills/rust-anything` (`SKILL.md`, `whole-app.md`, `new-app.md`, `languages/`) with `LICENSE-MIT`; CLI + MCP server `rust-anything mcp` wired through project configs for OpenCode, Claude Code, Codex, Antigravity, Cursor, and Gemini CLI |
| `rust-best-practices`, `rust-review`, `rust-port` | https://github.com/morganlinton/BeautifulRust | `355776404b0a115df476401f86e3cbe2bc9cd15d` | MIT | Skill folders plus `references/` for best-practices; `LICENSE` added alongside |
| `flutter-*` (10 skills) | https://github.com/flutter/skills | `4525385100af3536abbe04230bcf2fea265ae56d` | BSD-3-Clause | Official Flutter team skills; `LICENSE` added alongside |
| `dart-*` (15 skills) | https://github.com/dart-lang/skills | `f8b0bb938461e87c0fd0bd440f9777b7febc6c76` | BSD-3-Clause | Official Dart team skills; `LICENSE` added alongside |
| `interface-design` | https://github.com/Dammyjay93/interface-design | `2f9be3206855bcb2d1d0af262c8bae25cba6658d` | MIT | `.claude/skills/interface-design`; `LICENSE` added alongside |
| `ui-ux-pro-max` | https://github.com/nextlevelbuilder/ui-ux-pro-max-skill | `662ee36deaf157f173ec1a0cd791f0540965ce0f` | MIT | `.claude/skills/ui-ux-pro-max`; includes searchable data/scripts; `LICENSE` added alongside |
| `frontend-design` | https://github.com/anthropics/skills | `719bc4d770751e89b8937629f83a2f87bcdef070` | Apache-2.0 | `skills/frontend-design` with `LICENSE.txt` |
| `systematic-debugging`, `test-driven-development`, `writing-plans`, `using-git-worktrees`, `finishing-a-development-branch` | https://github.com/obra/superpowers | `522986dabe61efd8bee711a6ffe30df679cf6195` | MIT | Vendored from the OpenCode-adapted local copies (tool names/paths adapted); upstream `LICENSE` included |
| `code-review` | https://github.com/mattpocock/skills | `558baad362af1352fb24c7998d758ba15ed8d581` | MIT | Vendored from the OpenCode-adapted local copy; upstream `LICENSE` included |

## Updating

1. Re-fetch the upstream repository at a pinned commit.
2. Replace only the changed skill directories and keep the upstream license next to the skill.
3. Update this table with the new commit SHA and date.
4. Re-run the skill frontmatter check before committing.

Third-party skills are reference material for agents. They do not define OpenStream product behavior;
`AGENTS.md` and the docs take precedence when rules differ.
