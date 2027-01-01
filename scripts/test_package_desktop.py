import importlib.util
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location("package_desktop", Path(__file__).with_name("package-desktop.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PackageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.bundle = self.root / "bundle"
        (self.bundle / "data").mkdir(parents=True)
        (self.bundle / "data" / "assets").write_text("fixture")

    def test_linux_archive(self):
        (self.bundle / "openstream").write_text("app")
        archive = module.package(self.bundle, self.root / "dist", "linux", "1.2.3")
        with tarfile.open(archive) as contents:
            self.assertIn("./openstream", contents.getnames())
            self.assertIn("./data/assets", contents.getnames())

    def test_windows_archive(self):
        (self.bundle / "openstream.exe").write_text("app")
        archive = module.package(self.bundle, self.root / "dist", "windows", "1.2.3", "arm64")
        with zipfile.ZipFile(archive) as contents:
            self.assertIn("openstream.exe", contents.namelist())
        self.assertIn("arm64", archive.name)

    def test_rejects_incomplete_bundle_and_nested_output(self):
        with self.assertRaises(ValueError):
            module.package(self.bundle, self.root / "dist", "linux", "1.2.3")
        (self.bundle / "openstream").write_text("app")
        with self.assertRaises(ValueError):
            module.package(self.bundle, self.bundle / "dist", "linux", "1.2.3")


if __name__ == "__main__":
    unittest.main()
