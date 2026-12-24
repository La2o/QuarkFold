"""Small local checks for the trial harness and cross-dataset audit."""
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from audit import inspect
from run_unique import commands, inventory, METHODS, seven_method


class UniqueInputs(unittest.TestCase):
    @patch("run_unique.subprocess.run")
    def test_archive_method_excludes_member_details(self, run):
        members = b"----------\nPath = sample\nMethod = LZMA2:22\n"
        run.return_value.stdout = b"Method = LZMA2:25 BCJ\r\n" + members
        self.assertEqual(seven_method("sample.7z"), "LZMA2:25 BCJ")
        run.return_value.stdout = members
        with self.assertRaises(ValueError):
            seven_method("sample.7z")

    def test_no_repeated_data(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = (Path(tmp, x) for x in ("first", "next"))
            a.mkdir()
            b.mkdir()
            (a / "one").write_bytes(b"example")
            (b / "two").write_bytes(b"example")
            with self.assertRaises(ValueError):
                inspect([a, b])
            (b / "two").write_bytes(b"0" * (2**20 - 2) + b"PK\x03\x04")
            self.assertEqual(inspect([a, b])[-1][-1], 1)
            (a / "copy").write_bytes(b"example")
            with self.assertRaises(ValueError):
                inventory(a, set())

    def test_cli_selection(self):
        args = SimpleNamespace(source=Path("sample"), cpus=8, before="before", after="after")
        for method in METHODS:
            with self.subTest(method=method), tempfile.TemporaryDirectory() as tmp:
                create, extract, archive, dest = commands(method, args, Path(tmp))
                self.assertIn("sample", create)
                self.assertIn(archive, create)
                self.assertIn(archive, extract)
                self.assertEqual(dest, Path(tmp) / "out")
                if method.startswith("qfold"):
                    self.assertIn("balanced", create)
                    self.assertEqual(create[0], "after" if method == "qfold" else "before")
                if method in ("7z", "7z-type"):
                    self.assertIn("-mqs=off" if method == "7z" else "-mqs=on", create)
                    self.assertIn("-mx=5", create)
                if method == "rar":
                    self.assertIn("-m3", create)
                if create[0] == "tar":
                    self.assertIn("--sort=name", create)


if __name__ == "__main__":
    unittest.main()
