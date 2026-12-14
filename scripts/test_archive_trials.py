"""Fast offline checks. Run with python scripts/test_archive_trials.py."""
import csv
from pathlib import Path
import shutil
import tempfile
import unittest
from xml.etree import ElementTree

import archive_chart
import archive_report
from archive_trials import identity, verify


class ArchiveTests(unittest.TestCase):
    def test_compare_exact_file_set_and_contents(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            src = root / "original"
            src.mkdir()
            (src / "a").write_bytes(b"content")
            (src / "b").touch()
            digest = identity(src)
            dest = root / "restored"
            output = dest / src.name
            shutil.copytree(src, output)
            verify(src, dest, False)
            verify(src, output, True)
            for wrong in (b"CONTENT", b"conten", b"content!"):
                (output / "a").write_bytes(wrong)
                with self.assertRaises(ValueError):
                    verify(src, dest, False)
            (output / "a").write_bytes(b"content")
            (output / "extra").touch()
            with self.assertRaises(ValueError):
                verify(src, dest, False)
            (output / "extra").unlink()
            (output / "b").unlink()
            with self.assertRaises(ValueError):
                verify(src, dest, False)
            (src / "a").rename(src / "c")
            self.assertNotEqual(digest, identity(src))

    def test_published_results(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/v0.3.0"
        data = archive_report.read_trials(folder)
        self.assertEqual("\n".join(archive_report.report(data)).strip(),
                         (folder / "README.md").read_text(encoding="utf-8").strip())
        svg = archive_chart.chart(folder)
        ElementTree.fromstring(svg)
        self.assertEqual(svg, (folder / "silesia.svg").read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as tmp:
            for group in archive_report.GROUPS:
                shutil.copyfile(folder / f"{group}.csv", Path(tmp) / f"{group}.csv")
            path = Path(tmp) / "public.csv"
            with path.open(encoding="utf-8") as f:
                rows = list(csv.reader(f))
            for index, value in ((2, "0"*64), (4, "9"), (7, "nan"), (-1, "no")):
                sample = rows[1].copy()
                sample[index] = value
                with path.open("w", newline="", encoding="utf-8") as f:
                    csv.writer(f).writerows([rows[0], sample, *rows[2:]])
                with self.assertRaises(ValueError):
                    archive_report.read_trials(Path(tmp))


if __name__ == "__main__":
    unittest.main()
