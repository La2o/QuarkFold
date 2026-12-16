"""Count logical reads by the Windows QuarkFold creation process on four fixtures."""
import csv
import ctypes
from pathlib import Path
import subprocess
import sys
import tempfile
from archive_trials import inputs, verify, identity


def main(cli):
    if sys.platform != "win32":
        raise SystemExit("This supplemental counter requires Windows")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("dataset input_bytes input_sha256 mode run read_operations read_bytes verified".split())
    cases = {"equal-size", "shifted", "duplicate_zips", "noise"}
    settings = [("default", []), ("thorough", ["--thorough"])]
    if b"--deduplicate" in subprocess.check_output([cli, "create", "--help"]):
        settings = [("default", []), ("legacy-dedup", ["--deduplicate"]),
                    ("legacy-deep", ["--deep-deduplicate"])]
    with tempfile.TemporaryDirectory(dir="artifacts") as tmp:
        root = Path(tmp).resolve()
        for name, path, _ in inputs("synthetic", root, root, None, []):
            if name not in cases:
                continue
            size, digest = identity(path)
            for i in range(3):
                for mode, flags in settings[i:] + settings[:i]:
                    with tempfile.TemporaryDirectory(dir=root) as work:
                        archive = Path(work) / "test.qfold"
                        restored = Path(work) / "restored"
                        with subprocess.Popen([cli, "create", archive, path, "--threads", "8", *flags],
                                              stdout=subprocess.DEVNULL) as proc:
                            if proc.wait():
                                raise RuntimeError(f"Failed to archive {name}")
                            counts = (ctypes.c_uint64 * 6)()
                            ok = ctypes.windll.kernel32.GetProcessIoCounters(
                                ctypes.c_void_p(int(proc._handle)), ctypes.byref(counts))
                            if not ok:
                                raise ctypes.WinError()
                        subprocess.run([cli, "test", archive], check=True, stdout=subprocess.DEVNULL)
                        subprocess.run([cli, "extract", archive, restored], check=True, stdout=subprocess.DEVNULL)
                        verify(path, restored, False)
                        writer.writerow([name, size, digest, mode, i+1, counts[0], counts[3], "yes"])


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
