#!/usr/bin/env python3
"""Update the app and Rust workspace versions together."""

import argparse
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def bump_version(root: Path, version: str, build: int) -> None:
    if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", version):
        raise ValueError("Version must be a stable major.minor.patch number")
    if build < 1:
        raise ValueError("Build number must be positive")

    pubspec = root / "pubspec.yaml"
    workspace = root / "rust" / "Cargo.toml"
    lock = root / "rust" / "Cargo.lock"
    originals = {path: path.read_bytes() for path in (pubspec, workspace, lock)}
    pub_text, pub_count = re.subn(
        r"(?m)^version: .+$", f"version: {version}+{build}", originals[pubspec].decode()
    )
    cargo_text, cargo_count = re.subn(
        r'(?m)^(\[workspace\.package\]\s*\nversion\s*=\s*)"[^"]+"',
        rf'\g<1>"{version}"',
        originals[workspace].decode(),
    )
    if pub_count != 1 or cargo_count != 1:
        raise ValueError("Could not identify the app and workspace versions")
    try:
        pubspec.write_text(pub_text)
        workspace.write_text(cargo_text)
        subprocess.run(
            ["cargo", "update", "--workspace", "--offline"],
            cwd=root / "rust",
            check=True,
        )
    except (OSError, subprocess.CalledProcessError):
        for path, contents in originals.items():
            path.write_bytes(contents)
        raise


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("build", type=int)
    args = parser.parse_args()
    try:
        bump_version(ROOT, args.version, args.build)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
