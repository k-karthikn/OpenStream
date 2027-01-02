#!/usr/bin/env python3
"""Verify OpenStream architectural and source-neutrality boundaries."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

SCAN_DIRS = ("rust/crates", "lib", "config", "tests", "scripts", "docs")
SKIP_DIRS = {"target", "__pycache__", ".dart_tool", "build"}
TEXT_SUFFIXES = {
    ".rs",
    ".toml",
    ".dart",
    ".py",
    ".json",
    ".md",
    ".yaml",
    ".yml",
    ".sh",
}

FORBIDDEN_UI_PATTERNS = (
    re.compile(r"frb_generated\.dart"),
    re.compile(r"\bRustLib\b"),
)

FORBIDDEN_RUNTIME_PATTERNS = (
    re.compile(r"Command::new\(\s*['\"](?:yt-dlp|ffmpeg)['\"]\s*\)"),
    re.compile(r"Process\.(?:run|start)\(\s*['\"](?:yt-dlp|ffmpeg)['\"]"),
)


def iter_files(base: Path) -> list[Path]:
    files: list[Path] = []
    if not base.exists():
        return files
    for path in sorted(base.rglob("*")):
        if not path.is_file():
            continue
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        if path.suffix in TEXT_SUFFIXES:
            files.append(path)
    return files


def load_terms_from_recipes(recipes_dir: Path) -> list[str]:
    terms: set[str] = set()
    if not recipes_dir.is_dir():
        return []
    for manifest_path in sorted(recipes_dir.glob("*/manifest.json")):
        try:
            data = json.loads(manifest_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            continue
        recipe_id = data.get("id")
        if isinstance(recipe_id, str) and len(recipe_id) >= 3:
            terms.add(recipe_id.lower())
        hosts = (data.get("permissions") or {}).get("hosts") or []
        for host in hosts:
            if isinstance(host, str):
                cleaned = host.removeprefix("*.").lower()
                if cleaned:
                    terms.add(cleaned)
    return sorted(terms)


def load_blocklist(path: Path) -> list[str]:
    terms: list[str] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        stripped = line.strip().lower()
        if stripped and not stripped.startswith("#"):
            terms.append(stripped)
    return sorted(set(terms))


def check_ui_boundary(root: Path) -> list[str]:
    errors: list[str] = []
    for subdir in ("lib/features", "lib/core"):
        for path in iter_files(root / subdir):
            if path.suffix != ".dart":
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for pattern in FORBIDDEN_UI_PATTERNS:
                if pattern.search(text):
                    rel = path.relative_to(root)
                    errors.append(f"{rel}: direct FRB import/reference ({pattern.pattern})")
    return errors


def check_workspace_unsafe_lint(root: Path) -> list[str]:
    cargo_toml = root / "rust" / "Cargo.toml"
    if not cargo_toml.is_file():
        return []
    text = cargo_toml.read_text(encoding="utf-8", errors="replace")
    if re.search(r'^\s*unsafe_code\s*=\s*"forbid"\s*$', text, re.MULTILINE):
        return []
    return ['rust/Cargo.toml: missing workspace unsafe_code = "forbid" lint']


def check_forbidden_sidecars(root: Path) -> list[str]:
    errors: list[str] = []
    for subdir in ("rust/crates", "lib"):
        for path in iter_files(root / subdir):
            if path.suffix not in {".rs", ".dart"}:
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for pattern in FORBIDDEN_RUNTIME_PATTERNS:
                if pattern.search(text):
                    rel = path.relative_to(root)
                    errors.append(f"{rel}: forbidden external media tool call ({pattern.pattern})")
    return errors


def check_source_neutrality(root: Path, terms: list[str]) -> list[str]:
    if not terms:
        return []
    patterns = [(term, re.compile(rf"\b{re.escape(term)}\b", re.IGNORECASE)) for term in terms]
    errors: list[str] = []
    for subdir in SCAN_DIRS:
        for path in iter_files(root / subdir):
            if path.name == "check-boundaries.py":
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for term, pattern in patterns:
                if pattern.search(text):
                    rel = path.relative_to(root)
                    errors.append(f"{rel}: leaked source term {term!r}")
    return errors


def check_repo(
    root: Path,
    *,
    recipes_dir: Path | None = None,
    blocklist_path: Path | None = None,
) -> list[str]:
    errors: list[str] = []
    errors.extend(check_ui_boundary(root))
    errors.extend(check_workspace_unsafe_lint(root))
    errors.extend(check_forbidden_sidecars(root))

    terms: list[str] = []
    if blocklist_path is not None:
        terms.extend(load_blocklist(blocklist_path))
    if recipes_dir is not None:
        terms.extend(load_terms_from_recipes(recipes_dir))
    errors.extend(check_source_neutrality(root, sorted(set(terms))))
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="Repository root to check.")
    parser.add_argument(
        "--recipes-dir",
        type=Path,
        default=None,
        help="Optional openstream-extensions recipes/ directory for dynamic leak detection.",
    )
    parser.add_argument(
        "--blocklist",
        type=Path,
        default=None,
        help="Optional newline-delimited list of forbidden source terms.",
    )
    args = parser.parse_args(argv)

    recipes_dir = args.recipes_dir
    if recipes_dir is None:
        sibling = args.root.parent / "openstream-extensions" / "recipes"
        if sibling.is_dir():
            recipes_dir = sibling

    errors = check_repo(
        args.root.resolve(),
        recipes_dir=recipes_dir,
        blocklist_path=args.blocklist,
    )
    if errors:
        for error in errors:
            print(f"boundary error: {error}", file=sys.stderr)
        return 1
    print("boundaries ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
