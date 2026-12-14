"""Fast offline checks. Run with python scripts/test_archive_trials.py."""
import csv
from pathlib import Path
import shutil
import tempfile
import unittest
from xml.etree import ElementTree

import settings_report
import development_report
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

    def test_program_defaults(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/43321a8"
        self.assertEqual("\n".join(settings_report.report(folder)).strip(),
                         (folder / "TABLES.md").read_text(encoding="utf-8").strip())

    def test_development_results(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/3b886d9"
        label = "dev 3b886d9"
        data = archive_report.read_trials(folder)
        self.assertEqual("\n".join(archive_report.report(data, label)).strip(),
                         (folder / "README.md").read_text(encoding="utf-8").strip())
        self.assertEqual(archive_chart.chart(folder, label),
                         (folder / "silesia.svg").read_text(encoding="utf-8"))
        self.assertEqual("\n".join(development_report.tables(folder)).strip(),
                         (folder / "PAIRED.md").read_text(encoding="utf-8").strip())
        # The development suite must retain the entire release comparison.
        reference = archive_report.read_trials(folder.parent / "v0.3.0")
        self.assertEqual(set(data), set(reference))
        for name in reference:
            self.assertEqual(set(data[name]), set(reference[name]))
            self.assertEqual(data[name][archive_report.QF][0]["input_sha256"],
                             reference[name][archive_report.QF][0]["input_sha256"])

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
