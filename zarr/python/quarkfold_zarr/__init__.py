"""Independent lossless QFold chunks for Zarr format 3 and format 2."""

import asyncio
from dataclasses import dataclass

from numcodecs.abc import Codec
from numcodecs.compat import ensure_contiguous_ndarray
from zarr.abc.codec import BytesBytesCodec

from . import _native
from .convert import convert_array

__all__ = ["QFoldCodec", "QFold", "convert_array"]
_NAME = "quarkfold.qfzc"


def _validate(preset):
    if not isinstance(preset, str) or preset not in ("fast", "balanced", "small"):
        raise ValueError("preset must be fast, balanced or small")


@dataclass(frozen=True)
class QFoldCodec(BytesBytesCodec):
    """Zarr format 3 compressor. Each chunk is independently decodable."""

    preset: str = "balanced"
    is_fixed_size = False

    def __post_init__(self):
        _validate(self.preset)

    def to_dict(self):
        return {"name": _NAME, "configuration": {"preset": self.preset}}

    @classmethod
    def from_dict(cls, data):
        if data.get("name") != _NAME:
            raise ValueError("Expected a QFold chunk codec")
        return cls(**data.get("configuration", {}))

    def compute_encoded_size(self, input_byte_length, chunk_spec):
        raise NotImplementedError("QFold produces variable-length chunks")

    def _compress(self, buf, spec):
        if len(buf) > _native.MAX_BYTES:
            raise ValueError("Chunk exceeds 256 MiB")
        width = 0
        if len(spec.shape) >= 2 and getattr(spec.dtype, "item_size", None) == 2:
            width = spec.shape[-1]
        return spec.prototype.buffer.from_bytes(_native.encode(buf.to_bytes(), self.preset, width))

    @staticmethod
    def _decompress(buf, spec):
        # The previous codec in the pipeline may produce a variable number of bytes.
        raw = _native.decode(buf.to_bytes(), _native.MAX_BYTES)
        return spec.prototype.buffer.from_bytes(raw)

    async def _encode_single(self, chunk_bytes, chunk_spec):
        return await asyncio.to_thread(self._compress, chunk_bytes, chunk_spec)

    async def _decode_single(self, chunk_bytes, chunk_spec):
        return await asyncio.to_thread(self._decompress, chunk_bytes, chunk_spec)


def _buffer(data, limit=None):
    arr = ensure_contiguous_ndarray(data, max_buffer_size=limit)
    if arr.dtype.hasobject:
        raise TypeError("QFold requires a byte buffer without object references")
    return arr.view("u1")


class QFold(Codec):
    """Numcodecs compressor for Zarr format 2 stores."""

    codec_id = _NAME

    def __init__(self, preset="balanced"):
        _validate(preset)
        self.preset = preset

    def encode(self, buf):
        arr = ensure_contiguous_ndarray(buf, max_buffer_size=_native.MAX_BYTES, flatten=False)
        width = 0
        if arr.ndim >= 2 and arr.itemsize == 2:
            width = arr.shape[-1] if arr.flags.c_contiguous else arr.shape[0]
        return _native.encode(_buffer(arr).tobytes(), self.preset, width)

    def decode(self, buf, out=None):
        target = None if out is None else _buffer(out, _native.MAX_BYTES)
        limit = _native.MAX_BYTES if target is None else target.nbytes
        encoded = buf if isinstance(buf, bytes) else _buffer(buf).tobytes()
        raw = _native.decode(encoded, limit)
        if target is None:
            return raw
        if len(raw) != target.nbytes:
            raise ValueError("Incorrect output buffer size")
        memoryview(target)[:] = raw
        return out
