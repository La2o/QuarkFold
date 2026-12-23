"""Check strict writer identity and paired-reader scheduling without macOS."""
from collections import Counter
from types import SimpleNamespace
import unittest

from intel import comparison_cases, rotation


class Rotation(unittest.TestCase):
    def setUp(self):
        self.args = SimpleNamespace(legacy="legacy", before="old", current="new",
                                    compare_writers=False)
        self.files = ("v5", "v6", "candidate")
        self.hashes = dict(zip(self.files, ("a", "b", "c")))

    def cases(self):
        return comparison_cases(self.args, *self.files, self.hashes)

    def test_strict_mode(self):
        with self.assertRaisesRegex(ValueError, "writers differ"):
            self.cases()
        self.hashes["candidate"] = "b"
        self.assertEqual(len(self.cases()), 4)

    def test_changed_writer_is_read_by_both_programs(self):
        self.args.compare_writers = True
        cases = self.cases()
        self.assertEqual(len(cases), 6)
        for path in ("v6", "candidate"):
            self.assertEqual([exe for _, exe, archive in cases if archive == path],
                             ["old", "new"])
        for i in range(1, 7):
            self.assertEqual(rotation(cases, i), rotation(cases, i + 6)[::-1])
        for position in range(6):
            seen = Counter(rotation(cases, i)[position] for i in range(1, 13))
            self.assertEqual(seen, Counter({case: 2 for case in cases}))


if __name__ == "__main__":
    unittest.main()
