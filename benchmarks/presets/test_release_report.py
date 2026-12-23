"""Check publication data, timings, treatment of warmups and matched preset charts."""
import csv
import json
import tempfile
import unittest
from pathlib import Path
from xml.etree import ElementTree

import release_report as report


class ReleaseReport(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.csv = self.root / "sample.csv"
        self.header = ("dataset,input_bytes,files,folders,threads,round,position,preset,format,"
                       "archive_bytes,create_ms,create_kib,extract_ms,extract_kib,verified")
        self.rows = [
            f"mix,1048576,2,1,8,{trial},{i},balanced,{method},{size},{ms},4096,500,2048,yes"
            for trial, ms in enumerate([9000, 250, 750])
            for i, (method, size) in enumerate([("qfold", 500000), ("7z", 450000)], 1)
        ]

    def write(self, rows):
        self.csv.write_text("\n".join([self.header, *rows]) + "\n", encoding="utf8")

    def test_excludes_warmup_counts_ties_and_uses_input_bytes(self):
        self.write(self.rows)
        report.render(self.csv, self.root, self.root / "site.json")
        rows = json.loads((self.root / "site.json").read_text())["datasets"]["mix"]["rows"]
        self.assertEqual(rows[0]["rounds"], 2)
        self.assertEqual(rows[0]["create_mib_s"], 2)
        self.assertEqual(rows[0]["extract_peak_mib"], 2)
        self.assertEqual(report.leaders(rows, "create_mib_s"), {"qfold", "7z"})
        self.assertEqual(report.leaders(rows, "archive_bytes"), {"7z"})
        self.assertEqual(report.leaders(rows, "saved_mib_s"), {"7z"})
        ElementTree.parse(self.root / "mix.svg")

    def test_rejects_mismatched_rounds_inputs_and_unverified_data(self):
        for remove in (0, 2, 5):
            self.write(self.rows[:remove] + self.rows[remove + 1:])
            with self.assertRaises(ValueError):
                report.load(self.csv)
        for before, after in [("yes", "no"), ("1048576", "999"), ("500000", "500001"),
                              ("4096", "NaN"), ("500,", "0,")]:
            self.write([self.rows[0].replace(before, after), *self.rows[1:]])
            with self.assertRaises(ValueError):
                report.load(self.csv)
        self.write([*self.rows, self.rows[-1]])
        with self.assertRaises(ValueError):
            report.load(self.csv)

    def test_readme_speed_claim_matches_every_balanced_pair(self):
        datasets = report.load(report.HERE / "0140/runs.csv")
        pairs = [(key, threads, pair) for key, data in datasets.items()
                 for threads, pair in report.paired(data)]
        self.assertEqual({(key, threads) for key, threads, _ in pairs},
                         {("mix", 1), ("mix", 8), ("canterbury", 1), ("silesia", 1)})
        for _, _, (qfold, seven) in pairs:
            self.assertLess(qfold["create_ms"], seven["create_ms"])
            self.assertLess(qfold["extract_ms"], seven["extract_ms"])
            self.assertGreater(qfold["archive_bytes"], seven["archive_bytes"])

    def test_published_tables_are_reproducible(self):
        source = report.HERE / "0140"
        target = self.root / "0140"
        target.mkdir()
        path = target / "runs.csv"
        path.write_bytes((source / "runs.csv").read_bytes())
        with path.open(encoding="utf8") as f:
            data = list(csv.DictReader(f))
        self.assertEqual({row["dataset"] for row in data}, {"mix", "canterbury", "silesia"})
        report.render(path, target)
        ElementTree.parse(target / "highlight.svg")
        for filename in ("highlight.svg", "mix.svg", "silesia.svg", "canterbury.svg", "RESULTS.md"):
            self.assertEqual((source / filename).read_text(encoding="utf8"),
                             (target / filename).read_text(encoding="utf8"))


if __name__ == "__main__":
    unittest.main()
