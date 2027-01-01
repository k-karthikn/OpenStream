#!/usr/bin/env python3
"""Build a Debian package from a Linux Flutter release bundle."""

import argparse
import io
from pathlib import Path
import re
import tarfile


def tar_bytes(directory: Path) -> bytes:
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w:gz") as archive:
        archive.add(directory, arcname=".")
    return output.getvalue()


def ar_member(name: str, content: bytes) -> bytes:
    header = f"{name + '/':<16}{0:<12}{0:<6}{0:<6}{'100644':<8}{len(content):<10}`\n"
    return header.encode("ascii") + content + (b"\n" if len(content) % 2 else b"")


def package(bundle: Path, output: Path, version: str, arch: str) -> Path:
    import shutil
    import tempfile

    if not (bundle / "openstream").is_file() or not (bundle / "data").is_dir():
        raise ValueError("Expected a complete Linux Flutter bundle")
    if output.resolve().is_relative_to(bundle.resolve()):
        raise ValueError("Output must be outside the bundle")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a stable app version")
    architectures = {"x64": "amd64", "arm64": "arm64"}
    if arch not in architectures:
        raise ValueError("Unsupported architecture")
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary)
        data = root / "data"
        control = root / "control"
        control.mkdir()
        shutil.copytree(bundle, data / "opt/openstream", symlinks=True)
        bin_dir = data / "usr/bin"
        bin_dir.mkdir(parents=True)
        (bin_dir / "openstream").symlink_to("/opt/openstream/openstream")
        applications = data / "usr/share/applications"
        applications.mkdir(parents=True)
        (applications / "openstream.desktop").write_text(
            "[Desktop Entry]\nType=Application\nName=OpenStream\n"
            "Comment=Discover and resolve media\nExec=openstream\n"
            "Terminal=false\nCategories=AudioVideo;Video;\n"
        )
        (control / "control").write_text(
            f"Package: openstream\nVersion: {version}\n"
            f"Architecture: {architectures[arch]}\n"
            "Maintainer: OpenStream contributors\n"
            "Depends: libgtk-3-0, libstdc++6, liblzma5\n"
            "Description: Cross-platform media discovery and resolution\n"
        )
        members = [
            ar_member("debian-binary", b"2.0\n"),
            ar_member("control.tar.gz", tar_bytes(control)),
            ar_member("data.tar.gz", tar_bytes(data)),
        ]
        destination = output / f"openstream_{version}_{architectures[arch]}.deb"
        destination.write_bytes(b"!<arch>\n" + b"".join(members))
    return destination


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("version")
    parser.add_argument("--arch", choices=("x64", "arm64"), default="x64")
    parser.add_argument("--output", type=Path, default=Path("dist"))
    args = parser.parse_args()
    try:
        print(package(args.bundle, args.output, args.version, args.arch))
    except (ValueError, OSError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
