"""Populate the local libFuzzer corpus with reproducible synthetic inputs."""
from pathlib import Path
from struct import pack


def seed(target, name, data):
    folder = Path(__file__).resolve().parent / "corpus" / target
    folder.mkdir(exist_ok=True, parents=True)
    (folder / name).write_bytes(data)


if __name__ == "__main__":
    seed("rows", "literal", pack("<HBI", 4, 0, 4) + b"note")
    # Four padded, four-digit values, each followed by a newline.
    seed("rows", "packed", pack("<HBHH", 36, 1, 4, 4) + b"row "
         + pack("<H", 1) + b"\n" + bytes([4, 0, 4, 0x21, 0x43]))
    seed("rows", "columns", b"".join(
        f"r={i:04} sample={i*i:05}\n".encode("ascii") for i in range(96)))
    seed("filters", "odd", bytes(range(33)))
    seed("filters", "wrap", b"\xff\x00\x80\x7f" * 16)
    seed("filters", "tile", bytes([26]) + bytes(range(256)) * 64)
