"""Create an optional local mixed folder from explicitly selected source trees."""

import argparse
import os
import random
import shutil
import stat
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

MIB = 1 << 20
# Quotas are ceilings. Avoid synthetic padding, truncation and repeating inputs.
GROUPS = (
    ("Media", 3072, "data", "avi mp4", 1400),
    ("Archives", 2048, "data", "zip xz", 500),
    ("Tables", 1536, "data", "csv parquet npz", 1000),
    ("Applications", 1536, "data apps", "dll pyd lib exe", 2100),
    ("Documents", 768, "data", "pdf pptx docx jpg png txt", 1600),
    ("Sources", 512, "data code", "py rs h c cpp md", 3600),
    ("Packages", 768, "packages", "zip gz apk msix appimage exe 7z", 500),
)
SKIP = {".git", ".ssh", ".env", "secrets", "profiles", ".aws", ".gnupg"}


def ordinary(meta):
    return not (
        getattr(meta, "st_file_attributes", 0) & 1024 or stat.S_ISLNK(meta.st_mode)
    )


def scan(root):
    with os.scandir(root) as entries:
        items = sorted(entries, key=lambda e: e.name.lower())
    for e in items:
        m = e.stat(follow_symlinks=False)
        if not ordinary(m) or e.name.lower() in SKIP:
            continue
        if stat.S_ISDIR(m.st_mode):
            yield from scan(Path(e.path))
        elif stat.S_ISREG(m.st_mode) and 0 < m.st_size <= 512 * MIB:
            yield Path(e.path), m.st_size


def sample(a):
    dest = a.output.absolute()
    if dest.exists() or not dest.parent.is_dir():
        raise ValueError("Use a new folder under an existing parent")
    pools = {}
    roots = []
    for key in ("data", "apps", "code", "packages"):
        pools[key] = []
        for root in getattr(a, key):
            root = root.absolute()
            if not root.name or not ordinary(root.lstat()) or not root.is_dir():
                raise ValueError("Choose ordinary folders below the drive root")
            path = root.resolve()
            if dest.resolve().is_relative_to(path) or any(
                path.is_relative_to(p) or p.is_relative_to(path) for p in roots
            ):
                raise ValueError("Choose non-overlapping inputs and a separate output")
            roots.append(path)
            for p, n in scan(root):
                rel = p.relative_to(root.parent)
                if len(str(rel)) < 153:
                    pools[key].append((p, n, rel))
    jobs = []
    rng = random.Random(a.seed)
    for label, mb, keys, extensions, cap in GROUPS:
        kinds = {"." + ext for ext in extensions.split()}
        options = [
            (p, n, r)
            for k in keys.split()
            for p, n, r in pools[k]
            if p.suffix.lower() in kinds
        ]
        rng.shuffle(options)
        split = cap // 2
        options[split:] = sorted(options[split:], key=lambda x: -x[1])
        space = mb * MIB
        count = 0
        for src, n, rel in options:
            if count == cap or not space:
                break
            if n <= space:
                jobs.append((src, dest / label / rel, n))
                space -= n
                count += 1
        print(label, count, "files", round(mb - space / MIB, 2), "MiB")
    if not jobs or len({d for _, d, _ in jobs}) != len(jobs):
        raise ValueError("No matches or colliding input names")
    if a.preview:
        return
    if shutil.disk_usage(dest.parent).free < sum(n for _, _, n in jobs):
        raise ValueError("Insufficient space for sample")
    dest.mkdir()

    def copy(job):
        p, d, n = job
        d.parent.mkdir(parents=True, exist_ok=True)
        if not ordinary(p.lstat()):
            raise ValueError("Source changed")
        with p.open("rb") as src, d.open("xb") as out:
            shutil.copyfileobj(src, out, 1 << 20)
        if d.stat().st_size != n:
            raise ValueError("Source size changed")
        m = p.stat()
        os.utime(d, ns=(m.st_atime_ns, m.st_mtime_ns))

    with ThreadPoolExecutor(4) as pool:
        list(pool.map(copy, jobs))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument(
        "--preview", action="store_true", help="print totals without copying files"
    )
    parser.add_argument("--seed", type=int, default=610)
    for key in ("data", "apps", "code", "packages"):
        parser.add_argument(
            "--" + key, type=Path, action="append", default=[], required=key == "data"
        )
    sample(parser.parse_args())
