"""Bounded local tests for paired baselines, scheduling, byte checks and medians."""
import io
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import paired


class PairedChecks(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.source = self.root / "input"
        self.source.mkdir()
        (self.source / "sample").write_bytes(b"match")
        self.programs = {"baseline": "previous", "candidate": "current"}

    @staticmethod
    def fake_cli(command, cwd):
        executable, action, archive = command[:3]
        if action == "create":
            archive.write_bytes(b"QFAR\r\n\x1a\x06" + executable.encode())
        elif action == "extract":
            restored = command[3] / "input"
            restored.mkdir(parents=True)
            (restored / "sample").write_bytes(b"match")
        return 10, 1024

    def test_covers_every_reader_writer_and_position(self):
        with patch.object(paired, "timed", self.fake_cli):
            rows = paired.measure(self.source, self.root, self.programs, 1, self.root)
        self.assertEqual(len(rows), 2 * 3 + 3 * 4 * 5)
        for writer in self.programs:
            for reader in self.programs:
                for phase in ("extract-ram", "extract-fs", "test"):
                    positions = sorted(r[5] for r in rows if r[4] and r[1:4] == [phase, writer, reader])
                    self.assertEqual(positions, [1, 2, 3, 4])
        for row in rows:
            if not row[4]:
                row[8] = 500
        self.assertIn("| 1 | create | candidate | - | 2 | 15 | 10.00 |", paired.report(rows))

    def test_unstable_writer_and_corrupt_cross_read_fail(self):
        for fault, error in (("create", "Inconsistent archive"), ("extract", "Different bytes")):
            def corrupt(command, cwd):
                metrics = self.fake_cli(command, cwd)
                if command[1] == fault == "create" and command[2].name.endswith("-1.qfold"):
                    with command[2].open("ab") as stream:
                        stream.write(b"?")
                if (command[1] == fault == "extract" and command[0] == "current"
                        and "baseline" in command[2].name):
                    (command[3] / "input" / "sample").write_bytes(b"wrong")
                return metrics

            with patch.object(paired, "timed", corrupt), self.assertRaisesRegex(ValueError, error):
                paired.measure(self.source, self.root, self.programs, 1, None)

    def test_unrecognized_binary_is_never_unpacked(self):
        path = self.root / "QuarkFold-Windows-x64.zip"
        path.write_bytes(b"untrusted")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            paired.cli_from_release(path, self.root)

    def test_exactly_one_baseline_and_original_release_labels(self):
        candidate = self.root / "candidate"
        candidate.touch()
        args = ["--candidate", str(candidate), "--corpus", "input", "--out", "results"]
        for options in ([], ["--package", "archive", "--pinned-root", "baseline"]):
            with patch("sys.stderr", io.StringIO()), self.assertRaises(SystemExit):
                paired.arguments(args + options)
        release = self.root / "published"
        release.touch()
        with patch.object(paired, "cli_from_release", return_value=release):
            programs = paired.programs_for(paired.arguments(args + ["--package", "archive"]), self.root)
        self.assertEqual(programs, {"0.14.0": release, "candidate": candidate.resolve()})

    def test_workflow_uses_the_same_pinned_baseline(self):
        workflow = Path(__file__).resolve().parents[2] / ".github/workflows/paired-restore.yml"
        lines = [line.strip() for line in workflow.read_text(encoding="utf-8").splitlines()]
        self.assertIn("ref: " + paired.PINNED, lines)
        self.assertLess(lines.index("ref: " + paired.PINNED), lines.index("path: baseline"))

    def test_pinned_build_needs_a_clean_checkout_and_distinct_executable(self):
        base = self.root / "baseline"
        binary = "quarkfold.exe" if paired.sys.platform == "win32" else "quarkfold"
        cli = base / "target" / "release" / binary
        cli.parent.mkdir(parents=True)
        cli.touch()
        candidate = self.root / binary
        candidate.touch()
        args = paired.arguments(["--candidate", str(candidate), "--pinned-root", str(base),
                                 "--corpus", "input", "--out", "results"])
        clean = [paired.PINNED + "\n", b""]
        with patch("subprocess.check_output", side_effect=clean):
            programs = paired.programs_for(args, self.root)
        self.assertEqual(programs, {paired.PINNED[:7]: cli.resolve(), "candidate": candidate.resolve()})
        for responses, msg in [(["0" * 40], "commit"), ([paired.PINNED, b" M Cargo.toml"], "changes")]:
            with patch("subprocess.check_output", side_effect=responses), self.assertRaisesRegex(ValueError, msg):
                paired.programs_for(args, self.root)
        args.candidate = cli
        with patch("subprocess.check_output", side_effect=clean), self.assertRaisesRegex(ValueError, "separate"):
            paired.programs_for(args, self.root)


if __name__ == "__main__":
    unittest.main()
