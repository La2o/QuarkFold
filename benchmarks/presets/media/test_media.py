"""Small positive and negative controls. Set QF_MEDIA_PROBE to the executable."""
import csv
import os
import random
import subprocess
import unittest

from measure import MIB, marker_stats, packet_stats, packets


def avi(*items):
    body = b"".join(b"00dc" + len(p).to_bytes(4, "little") + p + bytes(len(p) % 2)
                    for p in items)
    return b"RIFF" + b"\xff" * 4 + b"AVI LIST" + b"\xff" * 4 + b"movi" + body


def probe(data):
    exe = os.environ["QF_MEDIA_PROBE"]
    report = subprocess.run([exe], input=data, capture_output=True, check=True)
    return {tuple(values[:3]): values[4:]
            for values in (list(map(int, row)) for row in csv.reader(report.stdout.decode().splitlines()))}


class Media(unittest.TestCase):
    def test_padding_partial_tail_and_frame_rules(self):
        payload = b"X" * 4096
        self.assertEqual(list(packets(avi(b"x", b"xyz", b"partial")[:-3])), [(32, 1), (42, 3)])
        data = avi(payload, payload)
        self.assertEqual(packet_stats([data], 32768), (2, 8192, 2, 1, 4096, 0))
        self.assertEqual(packet_stats([data], 4127), (2, 8192, 2, 1, 4096, 0))
        self.assertEqual(packet_stats([data], 4136), (2, 8192, 2, 1, 4096, 4096))

    def test_shifted_match_bounds_and_marker_search(self):
        frame = 2 * MIB
        data = bytearray(random.Random(73).randbytes(frame + 8192))
        # Target starts one byte past the grid, with no aligned 4 KiB target.
        data[frame] = data[100] ^ 1
        data[frame + 1:frame + 4097] = data[101:4197]
        data[frame + 4097] = data[4197] ^ 1
        rows = probe(data)
        self.assertEqual(rows[2, 4096, 4096], [0, 0, 0])
        self.assertEqual(rows[2, 4096, 256], [0, 1, 4351])
        self.assertEqual(rows[4, 4096, 256], [0, 0, 0])
        self.assertEqual(marker_stats(bytes(data), frame), (2, 1, 4096))

    def test_source_alignment_and_window(self):
        frame = 2 * MIB
        data = bytearray(random.Random(29).randbytes(9 * frame + 4096))
        data[8 * frame:8 * frame + 4096] = data[101:4197]
        data[9 * frame:] = data[8192:12288]
        rows = probe(data)
        self.assertEqual(rows[2, 4096, 4096], [0, 1, 4096])
        self.assertEqual(rows[4, 4096, 4096], [1, 2, 8192])


if __name__ == "__main__":
    unittest.main()
