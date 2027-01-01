import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    "package_linux_deb", Path(__file__).with_name("package-linux-deb.py")
)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class DebianPackageTests(unittest.TestCase):
    def test_package_contains_application_and_metadata(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            bundle = root / "bundle"
            (bundle / "data").mkdir(parents=True)
            (bundle / "openstream").write_text("application")
            (bundle / "openstream").chmod(0o755)
            package = module.package(bundle, root / "dist", "1.2.3", "x64")
            content = package.read_bytes()
            self.assertTrue(content.startswith(b"!<arch>\n"))
            members = {}
            offset = 8
            while offset < len(content):
                header = content[offset:offset + 60]
                name = header[:16].decode().strip().rstrip("/")
                size = int(header[48:58])
                members[name] = content[offset + 60:offset + 60 + size]
                offset += 60 + size + size % 2
            self.assertEqual(members["debian-binary"], b"2.0\n")
            with tarfile.open(fileobj=io.BytesIO(members["control.tar.gz"])) as archive:
                control = archive.extractfile("./control").read().decode()
                self.assertIn("Architecture: amd64", control)
                self.assertIn("Version: 1.2.3", control)
            with tarfile.open(fileobj=io.BytesIO(members["data.tar.gz"])) as archive:
                self.assertEqual(archive.getmember("./opt/openstream/openstream").mode, 0o755)
                self.assertEqual(archive.getmember("./usr/bin/openstream").linkname, "/opt/openstream/openstream")
                self.assertIn("./usr/share/applications/openstream.desktop", archive.getnames())

    def test_rejects_incomplete_bundle(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            with self.assertRaises(ValueError):
                module.package(root / "missing", root / "dist", "1.2.3", "x64")


if __name__ == "__main__":
    unittest.main()
