"""Bounded local tests for the paired-run schedule, byte checks and medians."""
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


if __name__ == "__main__":
    unittest.main()
