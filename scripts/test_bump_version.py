import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("bump_version", Path(__file__).with_name("bump-version.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class BumpVersionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "rust").mkdir()
        (self.root / "pubspec.yaml").write_text("name: app\nversion: 0.1.0+1\n")
        (self.root / "rust/Cargo.toml").write_text('[workspace.package]\nversion = "0.1.0"\n')
        (self.root / "rust/Cargo.lock").write_text("original lock")

    @patch.object(module.subprocess, "run")
    def test_updates_both_versions(self, run):
        module.bump_version(self.root, "1.2.3", 7)
        self.assertIn("1.2.3+7", (self.root / "pubspec.yaml").read_text())
        self.assertIn('"1.2.3"', (self.root / "rust/Cargo.toml").read_text())
        run.assert_called_once()

    @patch.object(module.subprocess, "run", side_effect=subprocess.CalledProcessError(1, "cargo"))
    def test_restores_on_failure(self, _):
        with self.assertRaises(subprocess.CalledProcessError):
            module.bump_version(self.root, "1.2.3", 7)
        self.assertIn("0.1.0+1", (self.root / "pubspec.yaml").read_text())
        self.assertIn('"0.1.0"', (self.root / "rust/Cargo.toml").read_text())
        self.assertEqual((self.root / "rust/Cargo.lock").read_text(), "original lock")

    def test_rejects_invalid_versions(self):
        with self.assertRaises(ValueError):
            module.bump_version(self.root, "01.2.3", 7)
        with self.assertRaises(ValueError):
            module.bump_version(self.root, "1.2.3", 0)


if __name__ == "__main__":
    unittest.main()
