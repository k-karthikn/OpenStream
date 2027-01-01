#!/usr/bin/env python3
"""Package an existing Flutter desktop release bundle for distribution."""

import argparse
from pathlib import Path
import re
import shutil

ROOT = Path(__file__).resolve().parents[1]


def app_version(root: Path) -> str:
    match = re.search(r"(?m)^version: (\d+\.\d+\.\d+)(?:\+\d+)?\s*$", (root / "pubspec.yaml").read_text())
    if not match:
        raise ValueError("Could not read the app version")
    return match.group(1)


def package(bundle: Path, output: Path, platform: str, version: str, arch: str = "x64") -> Path:
    if platform not in ("linux", "windows"):
        raise ValueError("Unsupported desktop platform")
    executable = "openstream.exe" if platform == "windows" else "openstream"
    if not (bundle / executable).is_file() or not (bundle / "data").is_dir():
        raise ValueError(f"Expected a complete {platform} Flutter bundle at {bundle}")
    if output.resolve().is_relative_to(bundle.resolve()):
        raise ValueError("Output must be outside the bundle")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a stable app version")
    if arch not in ("x64", "arm64"):
        raise ValueError("Unsupported architecture")
    output.mkdir(parents=True, exist_ok=True)
    name = output / f"openstream-{version}-{platform}-{arch}"
    archive = shutil.make_archive(str(name), "zip" if platform == "windows" else "gztar", root_dir=bundle)
    return Path(archive)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=("linux", "windows"))
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--arch", choices=("x64", "arm64"), default="x64")
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    try:
        print(package(args.bundle, args.output, args.platform, app_version(ROOT), args.arch))
    except (ValueError, OSError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
