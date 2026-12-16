"""Trusted encoder differential checks for the fast QLFC symbol list."""
import ctypes as C
import random


def samples():
    # Cycling N distinct symbols forces rank N - 1 until the terminal sweep.
    # Include the two sides of every 16-entry shuffle boundary.
    alphabet = bytes((i * 73 + 19) % 256 for i in range(256))
    widths = {1, 2, 3, 255, 256}
    for edge in range(16, 256, 16):
        widths.update((edge - 1, edge, edge + 1))
    for width in sorted(widths):
        yield f"cycle-{width}", alphabet[:width] * (32768 // width)

    # Produce a known rank trace without synthesizing compressed bytes.
    # The trailing list ensures every moved symbol will appear again, in
    # list order, so the reverse move-to-front encoder recovers each rank.
    order = list(alphabet)
    rng = random.Random(32591)
    ranks = list(range(1, 256))
    lengths = (1, 1, 2, 3, 7, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129)
    raw = bytearray()
    for _ in range(12):
        rng.shuffle(ranks)
        for rank in ranks:
            symbol = order.pop(0)
            raw.extend(bytes([symbol]) * rng.choice(lengths))
            order.insert(rank, symbol)
    raw.extend(order)
    yield "mixed-1-255", bytes(raw)


def check_moves(readers):
    """Check native encoder equality and guarded restores of valid single streams."""
    if len(readers) < 2:
        raise ValueError("expected a reference and at least one candidate")
    for lib in readers:
        lib.bsc_coder_compress.argtypes = (C.c_char_p, C.c_void_p, C.c_int, C.c_int, C.c_int)
        lib.bsc_coder_decompress.argtypes = (C.c_char_p, C.c_void_p, C.c_int, C.c_int)
    checked = 0
    for label, source in samples():
        n = len(source)
        reference = None
        for lib in readers:
            packed = C.create_string_buffer(n + 4096)
            used = lib.bsc_coder_compress(source, packed, n, 3, 1)
            if not 0 < used < n or packed[0] != b"\x01":
                raise ValueError(f"{label}: expected one compressed fast QLFC stream")
            if reference is None:
                reference = packed[:used]
            elif packed[:used] != reference:
                raise ValueError(f"{label}: encoder output changed")

        # Vary alignment and catch writes immediately before or after output.
        offset = 64 + checked % 32
        prefix = bytes([165]) * offset
        suffix = bytes([165]) * 64
        for lib in readers:
            out = C.create_string_buffer(offset + n + len(suffix))
            C.memset(out, 165, len(out))
            size = lib.bsc_coder_decompress(reference, C.byref(out, offset), 3, 1)
            if size != n or out[offset:offset + n] != source:
                raise ValueError(f"{label}: incorrect decoded length or bytes")
            if out[:offset] != prefix or out[offset + n:] != suffix:
                raise ValueError(f"{label}: output guard changed")
        checked += 1
    print(f"Verified {checked} fast QLFC streams at ranks 1-255 and {checked * len(readers)} guarded restores")
