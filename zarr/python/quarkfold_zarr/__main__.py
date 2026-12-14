"""Local, verified array conversion with the QFold Zarr plugin."""

import argparse
import math

from . import convert_array


def main():
    parser = argparse.ArgumentParser(prog="python -m quarkfold_zarr", description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    convert = commands.add_parser("convert", help="Copy a local numeric array to a new QFold store")
    convert.add_argument("source")
    convert.add_argument("destination")
    convert.add_argument("--preset", choices=("fast", "balanced", "small"), default="balanced")
    args = parser.parse_args()
    try:
        result = convert_array(args.source, args.destination, preset=args.preset)
    except (OSError, TypeError, ValueError) as exc:
        parser.exit(1, f"Conversion failed: {exc}\n")
    print(f"Verified {result.nchunks:,} chunks, {math.prod(result.shape) * result.dtype.itemsize:,} "
          f"logical bytes. Created {args.destination}")


if __name__ == "__main__":
    main()
