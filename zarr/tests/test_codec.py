import json
import subprocess
import sys

import numpy as np
import pytest
import zarr
from numcodecs.registry import get_codec
from zarr.registry import get_codec_class

from quarkfold_zarr import QFold, QFoldCodec


@pytest.mark.parametrize("version", [2, 3])
@pytest.mark.parametrize("preset", ["fast", "balanced", "small"])
def test_file_store_and_fresh_interpreter(tmp_path, version, preset):
    path = tmp_path / "scene.zarr"
    data = np.arange(139 * 177, dtype="<u2").reshape(139, 177)
    codec = QFoldCodec(preset) if version == 3 else QFold(preset)
    a = zarr.create_array(
        store=str(path), data=data, chunks=(64, 64), zarr_format=version,
        compressors=[codec] if version == 3 else codec,
    )
    # Unaligned writes span four chunks. Last row and column also need padding.
    a[62:70, 60:69] = 9
    data[62:70, 60:69] = 9
    assert a[:].tobytes() == data.tobytes()
    # Reopen without importing the plugin or manually registering codecs.
    code = """
import sys, zarr
a = zarr.open_array(sys.argv[1], mode="r")
sys.stdout.buffer.write(a[:].tobytes())
"""
    restored = subprocess.check_output([sys.executable, "-I", "-c", code, str(path)])
    assert restored == data.tobytes()


def test_independent_chunks_and_crc():
    objects = {}
    pixels = np.arange(256 * 256, dtype="<u2").reshape(256, 256)
    a = zarr.create_array(store=zarr.storage.MemoryStore(store_dict=objects), data=pixels,
                          chunks=(128, 128), compressors=[QFoldCodec()], zarr_format=3)
    key = "c/1/1"
    original = objects[key]
    wire = bytearray(original.to_bytes())
    assert wire[:8] == b"QFZC\r\n\x1a\x02"
    wire[-1] ^= 1
    objects[key] = type(original).from_bytes(bytes(wire))
    assert a[:32, :32].tobytes() == pixels[:32, :32].tobytes()
    with pytest.raises(ValueError):
        a[:]


@pytest.mark.parametrize("dtype", ["<f4", "<f8", "i1", "<i2", "<u4", "<c8", "bool"])
def test_3d_numeric_arrays(dtype):
    rng = np.random.default_rng(42)
    source = rng.integers(0, 200, size=(3, 81, 77)).astype(dtype)
    if source.dtype.kind == "f":
        source[0, 0, :4] = [-0.0, np.nan, -np.inf, np.inf]
    a = zarr.create_array(store=zarr.storage.MemoryStore(), data=source,
                          chunks=(2, 64, 64), compressors=[QFoldCodec()], zarr_format=3)
    assert a[:].tobytes() == source.tobytes()


@pytest.mark.parametrize("order", ["F", "C"])
def test_numcodecs_output_buffer(order):
    raw = np.array(np.arange(128 * 128).reshape(128, 128), dtype=">i2", order=order)
    codec = QFold()
    encoded = codec.encode(raw)
    out = np.empty_like(raw)
    assert codec.decode(encoded, out=out) is out
    assert out.tobytes() == raw.tobytes()
    for size in (raw.nbytes - 1, raw.nbytes + 1):
        with pytest.raises(ValueError):
            codec.decode(encoded, out=bytearray(size))
    with pytest.raises(ValueError):
        codec.decode(encoded[:-1])
    with pytest.raises(TypeError):
        codec.encode(np.array([object()], dtype=object))


def test_codec_configuration():
    spec = json.loads(json.dumps(QFoldCodec("fast").to_dict()))
    assert get_codec_class(spec["name"]).from_dict(spec) == QFoldCodec("fast")
    assert get_codec(QFold("small").get_config()) == QFold("small")
    for codec in (QFold, QFoldCodec):
        with pytest.raises(ValueError):
            codec(preset="unknown")
    with pytest.raises(ValueError):
        QFoldCodec.from_dict({"name": "unexpected"})
