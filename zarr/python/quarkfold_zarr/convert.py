"""Stream a single local Zarr array through the QFold chunk codec."""

import json
import math
import os
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
import zarr


def _open(root):
    store = zarr.storage.LocalStore(root, read_only=True)
    return zarr.open_array(store=store, mode="r")


def _regions(shape, chunks):
    grid = tuple((n + c - 1) // c for n, c in zip(shape, chunks, strict=True))
    for index in np.ndindex(grid):
        yield tuple(slice(i * c, min(n, (i + 1) * c))
                    for i, n, c in zip(index, shape, chunks, strict=True))


def _bits(value, dtype):
    # Compare element representations, including signed zeros and NaN payloads.
    return np.asarray(value, dtype=dtype).view(f"V{dtype.itemsize}")


def _metadata(array):
    return (
        array.metadata.zarr_format,
        array.shape,
        array.chunks,
        array.dtype,
        getattr(array.metadata, "dimension_names", None),
        getattr(array.metadata, "order", None),
        json.dumps(array.attrs.asdict(), sort_keys=True),
        None if array.fill_value is None else _bits(array.fill_value, array.dtype).tobytes(),
    )


def _copy(source, stage, preset):
    from . import QFold, QFoldCodec

    version = source.metadata.zarr_format
    options = ({"compressors": QFold(preset), "order": source.metadata.order}
               if version == 2 else
               {"compressors": [QFoldCodec(preset)], "dimension_names": source.metadata.dimension_names})
    writer = zarr.create_array(
        store=zarr.storage.LocalStore(stage),
        shape=source.shape, chunks=source.chunks, dtype=source.dtype,
        zarr_format=version, fill_value=source.fill_value, attributes=source.attrs.asdict(),
        filters=[], config={"write_empty_chunks": True}, **options,
    )
    reader = _open(stage)
    if _metadata(source) != _metadata(reader):
        raise ValueError("QFold conversion changed array metadata")

    fill = None if source.fill_value is None else _bits(source.fill_value, source.dtype)
    for region in _regions(source.shape, source.chunks):
        block = source[region]
        # Zarr's ordinary numeric equality can treat -0 as an empty +0 chunk.
        # Skip storage only for bitwise fill matches, preserving sparse inputs.
        if fill is None or not np.all(_bits(block, source.dtype) == fill):
            writer[region] = block
        restored = reader[region]
        if restored.shape != block.shape or restored.tobytes() != block.tobytes():
            raise ValueError(f"QFold verification failed at {region}")
        del block, restored


def convert_array(source, destination, *, preset="balanced"):
    """Copy one local numeric Zarr array into a new QFold store and reopen read-only.

    The source must remain unchanged during conversion. The destination parent
    must already exist. Verification checks metadata and every decoded chunk
    before publishing the result. See the README for supported layouts.
    """
    from . import _native, _validate

    _validate(preset)
    source = Path(source).resolve(strict=True)
    destination = Path(destination)
    if os.path.lexists(destination):
        raise FileExistsError(f"Destination already exists: {destination}")
    destination = destination.parent.resolve(strict=True) / destination.name
    if source in destination.parents:
        raise ValueError("Destination must be outside the source array")

    array = _open(source)
    if array.dtype.kind not in "biufc":
        raise TypeError("Expected a boolean, integer, floating-point or complex array")
    if array.shards is not None:
        raise ValueError("Sharded arrays are unsupported")
    chunks = array.chunks
    if chunks is None or any(c <= 0 for c in chunks):
        raise ValueError("Expected a regular grid with positive chunk dimensions")
    if math.prod(chunks) * array.dtype.itemsize > _native.MAX_BYTES:
        raise ValueError("Uncompressed chunk exceeds 256 MiB")

    with TemporaryDirectory(dir=destination.parent, prefix=".qfold-zarr-") as tmp:
        stage = Path(tmp) / "array"
        _copy(array, stage, preset)
        if os.path.lexists(destination):
            raise FileExistsError(f"Destination already exists: {destination}")
        stage.rename(destination)
    return _open(destination)
