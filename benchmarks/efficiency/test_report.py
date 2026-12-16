import csv
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

import report


class SavingsTests(unittest.TestCase):
    def test_combines_totals_before_taking_median_and_drops_warmup(self):
        mib = 1 << 20
        samples = {}
        for method in report.METHODS:
            for run in range(4):
                samples["a", method, run] = (4 * mib, mib, 1000, 5, 6, 1024)
                samples["b", method, run] = (
                    8 * mib,
                    7 * mib,
                    [1, 3000, 1000, 7000][run],
                    3,
                    9,
                    2048,
                )
        row = report.summarize(samples, ["a", "b"])[report.QF]
        self.assertEqual((row["low"], row["rate"], row["high"]), (0.5, 1, 2))
        self.assertEqual(row["peak"], 2)

    def test_no_winner_for_expansion(self):
        trials = {
            ("test", m, i): (1024, 2048, 1000, 1, 1, 1024)
            for m in report.METHODS
            for i in (1, 2, 3)
        }
        rows = report.summarize(trials, ["test"])
        self.assertLess(rows[report.QF]["rate"], 0)
        for line in report.table(rows).splitlines()[2:]:
            self.assertNotIn("✅", line.split("|")[2])

    def test_bad_trials_are_rejected(self):
        with (report.HERE / "trials.csv").open() as f:
            header, *rows = list(csv.reader(f))
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "bad.csv"
            for bad in [rows[1:], rows[:-1] + [rows[0]], rows[:-1] + [rows[-1][:-1] + ["no"]]]:
                with path.open("w", newline="") as f:
                    csv.writer(f).writerows([header, *bad])
                with self.assertRaises(ValueError):
                    report.read_rows(path)

    def test_chart_matches_verified_data(self):
        trials = report.read_rows(report.HERE / "trials.csv")
        chart = report.chart(
            report.summarize(trials, report.PUBLIC),
            {d: report.summarize(trials, [d]) for d in report.PUBLIC},
        )
        ET.fromstring(chart)
        self.assertEqual(chart, (report.HERE / "efficiency.svg").read_text(encoding="utf8"))


if __name__ == "__main__":
    unittest.main()
