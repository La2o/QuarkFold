"""Regenerate paired archives and compare every byte from both writers."""
import argparse
from filecmp import cmp
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v7-recovery"))
from run import source_pairs


def retain(exe, source, stem, *base):
    subprocess.run([exe, "retain", source, stem, *base], stdout=subprocess.DEVNULL, check=True)
    saved, = stem.parent.glob(stem.name + ".*")
    return saved


def compare(args):
    with tempfile.TemporaryDirectory() as tmp:
        for platform, current, base in source_pairs(Path(tmp), args):
            with tempfile.TemporaryDirectory(dir=tmp) as folder:
                root = Path(folder)
                pairs = []
                for label, tool in (("old", args.old), ("new", args.new)):
                    first = retain(tool, base, root / (label + "-base"))
                    full = retain(tool, current, root / (label + "-full"))
                    selected = retain(tool, current, root / (label + "-selected"), first)
                    pairs.append((first, full, selected))
                for left, right in zip(*pairs):
                    if left.suffix != right.suffix or not cmp(left, right, shallow=False):
                        raise ValueError(f"Archive changed on {platform} {current.name} at {left.name}")
                print(platform, current.name, "base, full and selected matched", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("old", "new", "cache", "before", "after"):
        parser.add_argument(name, type=Path)
    parser.set_defaults(stream=True, grouped=True)
    compare(parser.parse_args())
