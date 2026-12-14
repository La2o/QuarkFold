"""Measure peak process RAM for the Sentinel test. No network access."""

import argparse
import csv
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from statistics import median


def peak_mib():
    if sys.platform == "win32":
        import psutil
        return psutil.Process().memory_info().peak_wset / (1 << 20)
    import resource
    high = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return high / (1 << 20 if sys.platform == "darwin" else 1024)


def worker(path, name, operation, concurrency, size):
    import numpy as np
    import zarr
    from zarr.codecs import BloscCodec, ZstdCodec
    from benchmark import DEFAULT, PIXEL_SHA256, QFoldCodec

    zarr.config.set({"async.concurrency": concurrency})
    codecs = {
        "QFold Fast": QFoldCodec("fast"),
        "Zstd 3": ZstdCodec(level=3),
        "Blosc shuffle": BloscCodec(cname="zstd", clevel=3, shuffle="shuffle", typesize=2),
    }
    baseline = peak_mib()
    if size:
        # Grow only the on-disk array. Keep one 8 MiB window in memory.
        if operation == "write":
            data = np.load(DEFAULT, allow_pickle=False)
            if hashlib.sha256(memoryview(data)).hexdigest() != PIXEL_SHA256:
                raise ValueError("Wrong source")
            array = zarr.create_array(store=path, zarr_format=3, dtype=data.dtype,
                                      shape=(2048 * (size // 8), 2048), chunks=(512, 512),
                                      filters=[], compressors=[codecs[name]])
            for offset in range(0, array.shape[0], 2048):
                array[offset:offset + 2048, :] = data
        else:
            array = zarr.open_array(store=path, mode="r")
            if operation == "read":
                for offset in range(0, array.shape[0], 2048):
                    data = array[offset:offset + 2048, :]
                    if hashlib.sha256(memoryview(data)).hexdigest() != PIXEL_SHA256:
                        raise ValueError("Wrong window")
                    del data
            else:
                data = array[-512:, -512:]
        peak = peak_mib()
        if operation == "tile":
            reference = np.load(DEFAULT, allow_pickle=False, mmap_mode="r")
            if data.tobytes() != reference[-512:, -512:].tobytes():
                raise ValueError("Incorrect tile")
        print(json.dumps([baseline, peak]))
        return
    if operation == "write":
        data = np.load(DEFAULT, allow_pickle=False)
        array = zarr.create_array(store=path, zarr_format=3, data=data, chunks=(512, 512),
                                  filters=[], compressors=[codecs[name]])
    else:
        array = zarr.open_array(store=path, mode="r")
        data = array[:] if operation == "read" else array[:512, :512]
    peak = peak_mib()
    if operation == "tile":
        reference = np.load(DEFAULT, allow_pickle=False, mmap_mode="r")
        if data.tobytes() != reference[:512, :512].tobytes():
            raise ValueError("Incorrect tile")
    elif hashlib.sha256(data.tobytes()).hexdigest() != PIXEL_SHA256:
        raise ValueError("Incorrect pixels")
    print(json.dumps([baseline, peak]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--concurrency", type=int, choices=[1, 4, 8, 16], default=8)
    parser.add_argument("--worker", nargs=3, help=argparse.SUPPRESS)
    parser.add_argument("--scale", action="store_true", help="stream fixed windows of a growing array")
    parser.add_argument("--size", type=int, choices=[0, 8, 32, 128, 512], default=0, help=argparse.SUPPRESS)
    parser.add_argument("--csv", type=Path, help="write individual verified measurements")
    args = parser.parse_args()
    if args.worker:
        worker(*args.worker, args.concurrency, args.size)
        return
    print("Median of three fresh processes per operation, peak MiB including Python")
    print("Codec             import     write      read      tile")
    cases = [(name, 0) for name in ("QFold Fast", "Zstd 3", "Blosc shuffle")]
    if args.scale:
        cases = [("QFold Fast", size) for size in (8, 32, 128, 512)]
    rows = []
    samples = {case: {k: [] for k in ("import", "write", "read", "tile")} for case in cases}
    for offset in range(3):
        for name, size in cases[offset:] + cases[:offset]:
            peaks = samples[name, size]
            with tempfile.TemporaryDirectory() as folder:
                path = str(Path(folder) / "scene.zarr")
                for op in ("write", "read", "tile"):
                    run = subprocess.check_output([sys.executable, __file__, "--worker", path,
                                                   name, op, "--size", str(size), "--concurrency", str(args.concurrency)])
                    baseline, peak = json.loads(run)
                    peaks["import"].append(baseline)
                    peaks[op].append(peak)
                    rows.append((offset + 1, name, size or 8, op, args.concurrency, baseline, peak))
    for (name, size), peaks in samples.items():
        label = f"{size} MiB" if size else name
        print(f"{label:14}" + "".join(f"{median(v):10.1f}" for v in peaks.values()), flush=True)

    if args.csv:
        with args.csv.open("w", encoding="utf-8", newline="") as output:
            writer = csv.writer(output, lineterminator="\n")
            writer.writerow(["round", "codec", "size_mib", "operation", "concurrency", "import_mib", "peak_mib"])
            writer.writerows(rows)


if __name__ == "__main__":
    main()
