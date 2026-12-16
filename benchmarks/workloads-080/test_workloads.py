import csv
import json
from pathlib import Path
import tempfile
import unittest

import render


class WorkloadTests(unittest.TestCase):
    def test_committed_report_and_warmups(self):
        trials = render.load()
        self.assertEqual(len(trials), 240)
        expected = (render.HERE / "RESULTS.md").read_text(encoding="utf8")
        self.assertEqual(render.render(trials), expected)
        for key in list(trials):
            if key[-1] == 0:
                del trials[key]
        self.assertEqual(render.render(trials), expected)
        self.assertEqual(expected.count("Extract peak MiB"), 4)

    def test_mismatched_manifest_order_and_memory(self):
        with tempfile.TemporaryDirectory() as td:
            dest = Path(td)
            manifest = json.loads((render.HERE / "manifest.json").read_text())
            with (render.HERE / "trials.csv").open(newline="") as data:
                reader = csv.DictReader(data)
                rows = list(reader)
            for edit in ["order", "extract_peak_kib", "manifest"]:
                with self.subTest(edit=edit):
                    samples = [row.copy() for row in rows]
                    if edit == "order":
                        samples[0]["position"], samples[1]["position"] = (
                            samples[1]["position"], samples[0]["position"]
                        )
                    elif edit == "manifest":
                        manifest["inputs"]["sqlite-c"]["input_sha256"] = "0" * 64
                    else:
                        samples[0][edit] = "0"
                    (dest / "manifest.json").write_text(json.dumps(manifest))
                    with (dest / "trials.csv").open("w", newline="") as f:
                        writer = csv.DictWriter(f, reader.fieldnames)
                        writer.writeheader()
                        writer.writerows(samples)
                    with self.assertRaises(ValueError):
                        render.load(dest)


if __name__ == "__main__":
    unittest.main()
