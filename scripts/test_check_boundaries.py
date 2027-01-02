import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check-boundaries.py"
SPEC = importlib.util.spec_from_file_location("check_boundaries", SCRIPT)
assert SPEC and SPEC.loader
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class CheckBoundariesTests(unittest.TestCase):
    def _make_clean_repo(self, root: Path) -> None:
        (root / "rust" / "crates" / "core" / "src").mkdir(parents=True)
        (root / "rust" / "Cargo.toml").write_text(
            '[workspace.lints.rust]\nunsafe_code = "forbid"\n',
            encoding="utf-8",
        )
        (root / "rust" / "crates" / "core" / "src" / "lib.rs").write_text(
            "pub fn ok() {}\n",
            encoding="utf-8",
        )
        (root / "lib" / "features").mkdir(parents=True)
        (root / "lib" / "features" / "home.dart").write_text(
            "import '../data/repo.dart';\n",
            encoding="utf-8",
        )

    def test_clean_repo_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._make_clean_repo(root)
            self.assertEqual(MODULE.check_repo(root), [])

    def test_rejects_direct_frb_import_in_ui(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._make_clean_repo(root)
            (root / "lib" / "features" / "home.dart").write_text(
                "import '../src/rust/frb_generated.dart';\n",
                encoding="utf-8",
            )
            errors = MODULE.check_repo(root)
            self.assertTrue(any("frb_generated" in e for e in errors))

    def test_rejects_missing_unsafe_forbid_lint(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._make_clean_repo(root)
            (root / "rust" / "Cargo.toml").write_text("[workspace]\n", encoding="utf-8")
            errors = MODULE.check_repo(root)
            self.assertTrue(any("unsafe_code" in e for e in errors))

    def test_rejects_sidecar_invocation(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._make_clean_repo(root)
            (root / "rust" / "crates" / "core" / "src" / "lib.rs").write_text(
                'Command::new("yt-dlp");\n',
                encoding="utf-8",
            )
            errors = MODULE.check_repo(root)
            self.assertTrue(any("forbidden external media tool" in e for e in errors))

    def test_detects_leaked_recipe_id_and_host(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "app"
            recipes = Path(tmp) / "recipes"
            self._make_clean_repo(root)
            (recipes / "sample").mkdir(parents=True)
            (recipes / "sample" / "manifest.json").write_text(
                json.dumps(
                    {
                        "id": "samplecat",
                        "permissions": {"hosts": ["*.samplecat.example"]},
                    }
                ),
                encoding="utf-8",
            )
            (root / "rust" / "crates" / "core" / "src" / "lib.rs").write_text(
                'const HOST: &str = "samplecat.example";\n',
                encoding="utf-8",
            )
            errors = MODULE.check_repo(root, recipes_dir=recipes)
            self.assertTrue(any("samplecat" in e for e in errors))


if __name__ == "__main__":
    unittest.main()
