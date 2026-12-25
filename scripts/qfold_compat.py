"""Check current archives and optionally exercise the 0.4.0 and 0.5.0 readers."""
import argparse
import base64
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile


# Fixed archives from the released 0.8.0 Windows CLI. v2 and v5 contain
# sample.txt, v3 stores identical files, and v4 stores a shared section.
# The current CLI must be able to restore every version without writing one.
LEGACY = {
    2: (
        "UUZBUg0KGgICAAgAAGYAAACxmHGUKLUv/QAI7QIAsoMNFaA5YwBEtJcWlT16646k3FLW920xZUCRkuFQ24iNU"
        "ctW+85ERKh5zsKnin+q6P/YwgIjKciuDSCwEhHTASDxg6UUXGNCEqQATHcRBaYdBmfhGGurQMDh2AS8/wAIAA"
        "AAAAAAsZhxlA=="
    ),
    3: (
        "UUZBUg0KGgMCAAoKAMcAAADxxKk9KLUv/QBQFAMAxANmaXJzdC5iaW4AMDAwMDY0NAAwMjQ3MDMzMjQxNjAwA"
        "DAwMTEwMTQAMHVzdGFyICAwMFF1YXJrRm9sZAoNAPP9LTkGEIANhM9SxBoukjsBOAYGYBUz2c0MV04Aw7kJIA"
        "FMAAAIUQEA/P85EAJMAAAIYQEA/P85EAJMAAAIawEA/P85EAJMAAAIbwEA/P85EAJNAQCIZGNvcHkwMDAwMDE"
        "wNjczAFEGAP3lfgAG1ALmGhCQvQELCMhOxK+CK/8ACgoAAAAAAPHEqT0="
    ),
    4: (
        "UUZBUg0KGgQCAAAEAHAAAABlmy/RKLUv/QBA3AIAdANmaXJzdC5iaW4AMDAwMDY0NDAwMDI0NzAzMzI0MTYwM"
        "TEwMTQAMHVzdGFyICBRdWFya0ZvbGQKDQDz/S05gnAEYAHYIBAgALRmkIAvEAeLv7gY3Fi5zE0ACU0AAAhRAQ"
        "D8/zkQAgIAAAQAJwAAAPcLiM4otS/9AECUAABQYXJrRm9sZApRdQEA8//NCxJNAAAIawEA/P85EAICAAAEAIg"
        "AAAC4hgkPKLUv/QBAlAAAUG9sZApRdWFya0YBAPP/zQsSVQMA9ANkY29weS5iaW4AMDAwMDY0NDAwMDQwMDA0"
        "NQAwNzAzMzI0MTYxMDcxMABSdXN0YXIgIAMACgABAAAIAAMAAgAPANv7IwRiTsBowBIIRwAWgA0CgQiA2QwS8"
        "AVi7BQWkGNFMIibjl8FVwIACgAAIgAAADHP01IotS/9ABDNAABwYXJrRm9sZApRdWVuZAACANfhflJB/4IE/w"
        "AKDAAAAAAAbAzXPg=="
    ),
    5: (
        "UUZBUg0KGgUCZAAAABoAAACrsje9KLUv/QAAjQAAUFF1YXJrRm9sZAoBANepIAH/ZAAAAAAAAACrsje9KLUv/"
        "SA5ZQEAFAIBAAAAAGQAgENtOAAKAHNhbXBsZS50eHQBGgAAAKuyN70DAEvlD4wegBE1AAAAAAAAADkAAAAAAA"
        "AAcudzNVQUKpRxbmsuGPLJGO/40DHj8SUarKbq/Cj3lStRRjVJRFgNCg=="
    ),
}


def check_version(path, version):
    with path.open("rb") as f:
        if f.read(8) != b"QFAR\r\n\x1a" + bytes([version]):
            raise ValueError(f"Expected QFold v{version} in {path}")


def check_legacy(cli, previous, work):
    shared = b"QuarkFold\n" * 65536
    for version, encoded in LEGACY.items():
        name = f"v{version}"
        archive = work / (name + ".qfold")
        archive.write_bytes(base64.b64decode(encoded, validate=True))
        check_version(archive, version)
        if version in (2, 5):
            files = {"sample.txt": b"QuarkFold\n" * 10}
        else:
            files = {"first.bin": shared, "copy.bin": shared + (b"end" if version == 4 else b"")}
        run(cli, work, "list", archive)
        run(cli, work, "test", archive)
        check_restore(cli, work, archive, name, files)
        if previous:
            run(previous, work, "test", archive)
            check_restore(previous, work, archive, name + "-previous", files)
        if version == 5:
            check_restore(cli, work, archive, "v5-selected", files, "sample.txt")
            run(cli, work, "edit", archive, "upgraded.qfold", "--rename", "sample.txt", "new.txt")
            check_version(work / "upgraded.qfold", 6)
            check_restore(cli, work, "upgraded.qfold", "upgraded", {"new.txt": files["sample.txt"]})
        print(f"Verified v{version} fixture")


def run(cli, work, *args, reject=False):
    result = subprocess.run([cli, *args], cwd=work, capture_output=True)
    if (result.returncode != 0) != reject:
        raise RuntimeError(f"{cli} {args} exited {result.returncode}: {result.stderr!r}")


def check_restore(cli, work, archive, name, expected, member=None):
    dest = work / name
    flags = ["--select", member] if member else []
    run(cli, work, "extract", archive, dest, *flags)
    actual = {p.relative_to(dest).as_posix(): p.read_bytes()
              for p in dest.rglob("*") if p.is_file()}
    if actual != expected:
        raise ValueError(f"{archive} failed path or content comparison in {dest}")


def check_shared_edges(cli, reader, work):
    # The selected member needs an earlier ordinary file to reconstruct both
    # extended edges. Only the requested member may reach the destination.
    shared = hashlib.shake_256(b"v6 shared content").digest(1 << 20)
    members = {}
    for i in range(3):
        edge = hashlib.shake_256(bytes([i])).digest(4096)
        cut = 321 + i * 409
        name = f"rev-{i}.bin"
        members[name] = edge[:cut] + shared + edge[cut:]
        (work / name).write_bytes(members[name])
    archive = "edges.qfold"
    run(cli, work, "create", archive, *members, "--preset", "small", "--thorough")
    check_version(work / archive, 6)
    check_restore(reader, work, archive, "edges-full", members)
    selected = "rev-2.bin"
    check_restore(reader, work, archive, "edges-selected", {selected: members[selected]}, selected)
    print("Verified full and selective restore of shifted revisions")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=Path("target/release") /
                        ("quarkfold.exe" if os.name == "nt" else "quarkfold"))
    parser.add_argument("--previous", type=Path, help="QuarkFold 0.4.0 CLI")
    parser.add_argument("--v6-reader", type=Path, help="QuarkFold 0.5.0 CLI")
    args = parser.parse_args()
    cli = args.cli.resolve(strict=True)
    previous = args.previous.resolve(strict=True) if args.previous else None
    reader = args.v6_reader.resolve(strict=True) if args.v6_reader else cli
    shared = hashlib.shake_256(b"QuarkFold").digest(131072)
    member = "sample/copy.bin"
    # Small can put the first text into the frame of the random bytes, which is
    # never saved for a restart. The numbers get a frame of their own.
    numbers = "".join(f"{i * i * 7919 % 1000003}\n" for i in range(20000)).encode()
    files = {"sample/base.bin": shared, member: shared, "sample/empty": b"",
             "sample/data.txt": b"ACGTTACA" * 16384, "sample/numbers.txt": numbers}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "sample").mkdir()
        for path, data in files.items():
            (work / path).write_bytes(data)
        check_legacy(cli, previous, work)
        check_shared_edges(cli, reader, work)
        for name, flags in [
            ("default", []), ("fast", ["--preset", "fast"]), ("small", ["--preset", "small"]), ("thorough", ["--thorough"]),
        ]:
            archive = name + ".qfold"
            run(cli, work, "create", archive, "sample", *flags)
            check_version(work / archive, 6)
            run(cli, work, "test", archive)
            check_restore(cli, work, archive, name, files)
            check_restore(cli, work, archive, name + "-selected", {member: shared}, member)
            if reader != cli:
                check_restore(reader, work, archive, name + "-old-reader", files)
            if name == "default":
                # Indexed previews share the v6 payload layout and use a distinct magic.
                preview = "preview.q6lab"
                (work / preview).write_bytes(b"Q6LAB\r\n\x02" + (work / archive).read_bytes()[8:])
                run(cli, work, "test", preview)
                check_restore(cli, work, preview, "preview", files)
            if previous:
                run(previous, work, "test", archive, reject=True)
            print(f"Verified {archive} (v6)")
        # Check that optional restart state is independent of the archive.
        for name in ("first", "retry"):
            archive = name + ".qfold"
            run(cli, work, "create", archive, "sample", "--resume", "frames", "--preset", "small")
            check_version(work / archive, 6)
            check_restore(reader, work, archive, name, files)
        if not any((work / "frames").glob("*.qfc")):
            raise ValueError("No restart frames written")
        original = (work / "retry.qfold").read_bytes()
        (work / "notes.txt").write_bytes(b"notes")
        run(cli, work, "edit", "retry.qfold", "edited.qfold", "--add", "notes.txt",
            "--remove", member, "--rename", "sample/data.txt", "sample/changed.txt")
        edited = dict(files)
        del edited[member]
        edited["notes.txt"] = b"notes"
        edited["sample/changed.txt"] = edited.pop("sample/data.txt")
        check_version(work / "edited.qfold", 6)
        check_restore(reader, work, "edited.qfold", "edited", edited)
        run(cli, work, "edit", "retry.qfold", "retry.qfold", "--remove", member, reject=True)
        if (work / "retry.qfold").read_bytes() != original:
            raise ValueError("Edit changed the original")
        print("Verified checkpointed and edited v6 archives")
        for flag in ("--v5", "--indexed", "--legacy", "--deduplicate", "--deep-deduplicate"):
            run(cli, work, "create", "invalid.qfold", "sample", flag, reject=True)
            run(cli, work, "bench", "sample", flag, reject=True)
        for suffix in ("q6lab", "q7lab"):
            run(cli, work, "create", "invalid." + suffix, "sample", reject=True)
        if any(work.glob("invalid.*")):
            raise ValueError("Rejected creation left an archive")


if __name__ == "__main__":
    main()
