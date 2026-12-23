"""Regression checks for the Windows RAR comparison tables, runnable on any OS."""
import tempfile
import unittest
from pathlib import Path

from rar_report import table


HERE = Path(__file__).resolve().parent
DATA = HERE / "canterbury-0140.csv"


class RarComparisonTests(unittest.TestCase):
    def test_published_table_matches_verified_rounds(self):
        report = (HERE / "README.md").read_text(encoding="utf8")
        for csv_path in (DATA, HERE / "silesia-six-candidate.csv"):
            self.assertIn(table(csv_path), report)

    def test_invalid_measurements_do_not_publish(self):
        text = DATA.read_text(encoding="utf8")
        lines = text.splitlines()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "bad.csv"
            for broken in (
                text + lines[1],
                text.replace("yes", "no", 1),
                text.replace(",1,0,1,fast", ",1,0,3,fast", 1),
                text.replace(",694875,", ",694874,", 1),
                text.replace(",694875,", ",nan,", 1),
                "\n".join(lines[:-1]),
            ):
                path.write_text(broken, encoding="utf8")
                with self.assertRaises(ValueError):
                    table(path)


if __name__ == "__main__":
    unittest.main()
