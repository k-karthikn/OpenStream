# Releases

OpenStream uses a shared app version in `pubspec.yaml` and the Rust workspace.
The extension API version is independent and changes only when its contract changes.

1. Finish the release checklist in `docs/migration-plan.md`.
2. Run `python3 scripts/bump-version.py 0.1.0 1` with the intended version and build number.
3. Update `CHANGELOG.md` and run the verification commands in `docs/building.md`.
4. Review the platform build artifacts and record manual checks from
   `docs/manual-verification.md`.
5. Commit the version and notes, then create the release tag from that commit.

The version script updates the Rust lockfile using locally available dependencies.
It restores the version files if the lockfile update fails. Publishing and signing
are separate release steps.
