"""Fast offline checks. Run with python scripts/test_archive_trials.py."""
import csv
from contextlib import redirect_stdout
from io import StringIO
import hybrid_formats
import hybrid_report
import v6_report
import roadmap_report
from pathlib import Path
import shutil
import struct
import tempfile
import unittest
from xml.etree import ElementTree

import settings_report
import development_report
import archive_chart
import archive_report
import v6_compact
import v6_restore_compare
from archive_trials import identity, verify


class ArchiveTests(unittest.TestCase):
    def test_restore_targets(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            a, b = root / "a", root / "z" / "a"
            b.parent.mkdir()
            a.write_bytes(b"one")
            b.write_bytes(b"largest")
            targets = v6_restore_compare.targets
            self.assertEqual(targets(root, False, False), [None])
            self.assertEqual(targets(root, True, False), [None, b])
            self.assertEqual(targets(root, False, True), [a, b])

    def test_compact_samples_and_frame_counts(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            samples = root / "sample"
            samples.mkdir()
            source = root / "source"
            chunks = [bytes([n]) * v6_compact.WIDTH for n in range(v6_compact.COUNT)]
            source.write_bytes(b"".join(chunks))
            output = v6_compact.sample(source, samples)
            self.assertEqual([file.read_bytes() for file in sorted(output.iterdir())], chunks)
            source.write_bytes(b"short")
            with self.assertRaises(ValueError):
                v6_compact.sample(source, root)
            header = b"QFAR\r\n\x1a\x06"
            frame = struct.pack("<III", 2, 1, 0) + b"x"
            source.write_bytes(header + b"\x8a" + frame + b"\x09" + frame + b"\xff")
            self.assertEqual(v6_compact.layout(source)[2:], (2, 1))
            source.write_bytes(header + b"\x8a" + frame)
            with self.assertRaises(ValueError):
                v6_compact.layout(source)

    def test_roadmap_tables(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/v6-roadmap"
        self.assertEqual("\n".join(roadmap_report.report(folder)).strip(),
                         (folder / "TABLES.md").read_text(encoding="utf-8").strip())

    def test_sparse_verification_scope(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/v6-roadmap"
        with (folder / "scale.csv").open(encoding="utf-8-sig", newline="") as f:
            rows = list(csv.DictReader(f))
        self.assertEqual({int(r["gib"]) for r in rows}, {1, 50, 200})
        self.assertEqual([(int(r["gib"]), r["method"], r["run"]) for r in rows if r["extract_ms"]],
                         [(1, "current", "1"), (50, "current", "1")])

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

    def test_v6_tuning(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/v6-tuning"
        self.assertEqual("\n".join(v6_report.report(folder)).strip(),
                         (folder / "TABLES.md").read_text(encoding="utf-8").strip())
        for name, count, methods, runs in [
            ("balanced.csv", 8, ["previous", "current"], 6),
            ("size.csv", 4, ["small", "7z", "rar"], 3),
        ]:
            path = folder / name
            self.assertEqual(len(v6_report.read(path, methods, runs)), count)
            with tempfile.TemporaryDirectory() as tmp:
                bad = Path(tmp) / name
                text = path.read_text(encoding="utf-8")
                for altered in (text.replace(",yes", ",no", 1), text.rsplit("\n", 2)[0]):
                    bad.write_text(altered, encoding="utf-8")
                    with self.assertRaises(ValueError):
                        v6_report.read(bad, methods, runs)

    def test_format_winners(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/hybrid"
        output = StringIO()
        with redirect_stdout(output):
            hybrid_formats.report(folder / "formats.csv")
        tables = output.getvalue().strip()
        self.assertIn(tables, (folder / "FORMATS.md").read_text(encoding="utf-8"))
        # The landing page now links the historical table and renders
        # the current preset comparison from a separate set of trials.
        landing = (folder.parents[1] / "README.md").read_text(encoding="utf-8")
        self.assertIn("(benchmarks/hybrid/FORMATS.md)", landing)
        self.assertIn("benchmarks/presets/mix.svg", landing)
        first = [{"create_ms": "101", "archive_bytes": "200"}]
        second = [{"create_ms": "100", "archive_bytes": "199"}]
        self.assertEqual(hybrid_report.marked((first, second), "create_ms"), ["101.00", "100.00"])
        self.assertEqual(hybrid_report.marked((first, second), "archive_bytes"), ["200", "✅ 199"])

    def test_hybrid_results(self):
        folder = Path(__file__).resolve().parents[1] / "benchmarks/hybrid"
        output = StringIO()
        with redirect_stdout(output):
            hybrid_report.render(folder)
        self.assertEqual(output.getvalue().strip(),
                         (folder / "TABLES.md").read_text(encoding="utf-8").strip())
        self.assertEqual(len(hybrid_report.load(folder / "paired.csv")), 20)
        self.assertEqual(len(hybrid_report.load(folder / "individual.csv")), 12)
        self.assertEqual(len(hybrid_report.load(folder / "binaries.csv")), 2)
        self.assertEqual(len(hybrid_report.load(folder / "large-check.csv")), 4)
        rows = (folder / "individual.csv").read_text(encoding="utf-8").splitlines()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "invalid.csv"
            for invalid in [rows[:-1], rows + [rows[1]],
                            [row.replace(",yes", ",no") for row in rows]]:
                path.write_text("\n".join(invalid), encoding="utf-8")
                with self.assertRaises(ValueError):
                    hybrid_report.load(path)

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
