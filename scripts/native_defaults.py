"""Compare explicitly chosen containers with each program's default tuning.

No level or thread switches. Report whole archive workflows, including the TAR
process and pipe for standalone codecs. Test and cross-read both directions.
"""
import argparse
import csv
import os
from pathlib import Path
import random
import shutil
import sys
import tempfile

from archive_trials import FIELDS, identity, timed, verify


FORMATS = {
    "zip": "7za", "7z": "7za", "tar.zst": "zstd", "tar.gz": "gzip", "tar.bz2": "bzip2",
    "tar.br": "brotli", "tar.xz": "xz", "tar.lzma": "xz", "tar": "tar",
}


def commands(tools, source, fmt, app, arc, dest):
    exe = tools[app]
    tar = tools["tar"]
    name = source.name
    if app == "quarkfold":
        return ([exe, "create", arc, name], [exe, "test", arc], [exe, "extract", arc, dest])
    if app == "7za":
        return ([exe, "a", "-t" + fmt, arc, name], [exe, "t", arc], [exe, "x", arc, f"-o{dest}"])
    if app == "tar":
        # GNU tar treats a colon in an archive name as a remote host.
        filename = Path(os.path.relpath(arc, source.parent)).as_posix()
        return ([tar, "-cf", filename, name], [tar, "-tf", filename],
                [tar, "-xf", filename, "-C", Path(os.path.relpath(dest, source.parent)).as_posix()])
    flags = ["--format=lzma"] if fmt == "tar.lzma" else []
    decoder = [exe, *flags, "-d", "-c", arc]
    return (([tar, "-cf", "-", name], [exe, *flags, "-c"], arc),
            [exe, *flags, "-t", arc], (decoder, [tar, "-xf", "-"]))


def run(cmd, parent, dest=None, needs_dir=False):
    if needs_dir and dest is not None:
        dest.mkdir()
    if isinstance(cmd, tuple):
        return timed(cmd[0], dest or parent, *cmd[1:])
    return timed(cmd, parent)


def compare(tools, src, fmt, name, root):
    with tempfile.TemporaryDirectory(dir=root) as trial:
        arc = Path(trial) / ("bundle." + fmt)
        out = Path(trial) / "out"
        other = Path(trial) / "cross"
        pack, test, extract = commands(tools, src, fmt, name, arc, out)
        opposite = FORMATS[fmt] if name == "quarkfold" else "quarkfold"
        create = run(pack, src.parent)
        check = run(test, src.parent)
        restore = run(extract, src.parent, out, name not in ("7za", "quarkfold"))
        verify(src, out, False)
        cross = commands(tools, src, fmt, opposite, arc, other)[2]
        run(cross, src.parent, other, opposite not in ("7za", "quarkfold"))
        verify(src, other, False)
        return arc.stat().st_size, *zip(create, check, restore)


def main(opts):
    for name in ("GZIP", "XZ_DEFAULTS", "XZ_OPT", "ZSTD_CLEVEL", "ZSTD_NBTHREADS",
                 "BZIP2", "BZIP", "TAR_OPTIONS"):
        os.environ.pop(name, None)
    tools = {}
    for name in {"quarkfold", "tar", *(FORMATS[f] for f in opts.formats)}:
        path = getattr(opts, name) or shutil.which(name)
        if not path:
            raise ValueError(f"Set --{name} explicitly")
        tools[name] = Path(path).resolve(strict=True)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS)
    with tempfile.TemporaryDirectory(dir=opts.work) as folder:
        root = Path(folder).resolve()
        for source in opts.folders:
            src = source.resolve(strict=True)
            size, digest = identity(src)
            methods = [(fmt, app) for fmt in opts.formats for app in ("quarkfold", FORMATS[fmt])]
            random.Random(src.name).shuffle(methods)
            for i in range(opts.passes):
                for pos, (fmt, app) in enumerate(methods, 1):
                    print(src.name, i+1, fmt, app, file=sys.stderr, flush=True)
                    packed, times, peaks = compare(tools, src, fmt, app, root)
                    writer.writerow([src.name, size, digest, f"{fmt}/{app}", i+1, pos,
                                     packed, *times, *peaks, "yes"])
                    sys.stdout.flush()
                shift = max(1, len(methods) // opts.passes)
                methods = methods[shift:] + methods[:shift]
            if identity(src) != (size, digest):
                raise ValueError("Source changed during trials")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("quarkfold")
    parser.add_argument("folders", nargs="+", type=Path)
    for tool in sorted(set(FORMATS.values())):
        parser.add_argument("--" + tool)
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    parser.add_argument("--formats", nargs="+", choices=tuple(FORMATS), default=list(FORMATS))
    parser.add_argument("--passes", type=int, choices=range(1, 10), default=3)
    main(parser.parse_args())
