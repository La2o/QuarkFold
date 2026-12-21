import tempfile
import unittest
from xml.etree import ElementTree

import report


class PresetChecks(unittest.TestCase):
    def test_chart_matches_all_verified_groups(self):
        data, sizes = report.load(report.HERE / "runs.csv")
        for d in report.CASES:
            chart = report.chart(data, d, sizes[d])
            ElementTree.fromstring(chart)
            self.assertEqual(chart, (report.HERE / (d + ".svg")).read_text(encoding="utf8"))
            for settings in report.NAMES.values():
                for setting in settings:
                    self.assertIn(setting, chart)

    def test_rejects_unverified_missing_duplicated_and_mixed_inputs(self):
        text = (report.HERE / "runs.csv").read_text(encoding="utf8")
        header, first, rest = text.split("\n", 2)
        with tempfile.TemporaryDirectory() as tmp:
            path = report.Path(tmp) / "bad.csv"
            for bad in [text.replace(",yes", ",no", 1), header + "\n" + rest,
                        text + first + "\n", text.replace(first.split(",")[1], "1", 1)]:
                path.write_text(bad, encoding="utf8")
                with self.assertRaises(ValueError):
                    report.load(path)


if __name__ == "__main__":
    unittest.main()
