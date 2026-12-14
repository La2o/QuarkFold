import subprocess
import sys

import numpy as np
import pytest
import zarr

from quarkfold_zarr import QFold, QFoldCodec, convert_array


@pytest.mark.parametrize("version", [2, 3])
@pytest.mark.parametrize("dtype", [">i2", "u8", "f2", "f4", "c16", "bool"])
def test_preserves_metadata_and_odd_edges(tmp_path, dtype, version):
    source = tmp_path / "input.zarr"
    dest = tmp_path / "result.zarr"
    values = np.arange(3 * 17 * 23).reshape(3, 17, 23).astype(dtype)
    if dtype == "c16":
        values += values * 1j
    attrs = {"unit": "m", "frames": {"order": [1, 2]}, "description": "Δ"}
    names = ("time", "y", "x")
    if version == 2:
        attrs["_ARRAY_DIMENSIONS"] = list(names)
    a = zarr.create_array(
        store=str(source), zarr_format=version, shape=values.shape, dtype=dtype,
        attributes=attrs, chunks=(2, 7, 8), fill_value=True if dtype == "bool" else 3,
        **({"dimension_names": names} if version == 3 else {"order": "F"}),
    )
    a[:, 1:] = values[:, 1:]
    original = zarr.open_array(str(source), mode="r")
    new = convert_array(source, dest, preset="fast")
    assert new.read_only
    assert new.shape == original.shape
    assert new.chunks == original.chunks
    assert new.dtype == original.dtype
    assert new.fill_value == original.fill_value
    assert new.attrs.asdict() == attrs
    assert new.metadata.zarr_format == version
    if version == 2:
        assert new.metadata.order == "F"
        assert new.metadata.compressor.get_config() == QFold("fast").get_config()
    else:
        assert new.metadata.dimension_names == names
        assert new.metadata.codecs[-1] == QFoldCodec("fast")
    assert new[:].tobytes() == original[:].tobytes()


@pytest.mark.parametrize("version", [2, 3])
@pytest.mark.parametrize("fill", [0.0, np.nan])
def test_bitwise_fill_and_sparse_chunks(tmp_path, version, fill):
    source = tmp_path / "input.zarr"
    a = zarr.create_array(
        store=str(source), zarr_format=version, dtype="f4", shape=(8,), chunks=(2,),
        fill_value=fill, config={"write_empty_chunks": True},
    )
    a[:2] = [-0.0, -0.0]
    a[2:4] = np.array([0x7fc00001, 0x7fc00002], dtype="u4").view("f4")
    a[4:6] = [np.inf, -np.inf]
    b = convert_array(source, tmp_path / "result.zarr")
    assert a[:].tobytes() == b[:].tobytes()
    assert b.nchunks_initialized == 3


@pytest.mark.parametrize("version", [2, 3])
@pytest.mark.parametrize("shape,chunks", [((), ()), ((2, 0, 3), (1, 2, 4))])
def test_zero_extent_and_scalar(tmp_path, version, shape, chunks):
    source = tmp_path / "source"
    original = zarr.create_array(store=str(source), zarr_format=version, shape=shape,
                                 chunks=chunks, dtype="i4", fill_value=-1)
    if shape == ():
        original[()] = 27
    result = convert_array(source, tmp_path / "converted")
    assert result.shape == shape
    assert result[...].tobytes() == original[...].tobytes()


def test_only_reads_one_chunk_at_a_time_and_verifies(tmp_path, monkeypatch):
    source = tmp_path / "source"
    dest = tmp_path / "converted"
    original = np.arange(25, dtype="u2")
    zarr.create_array(store=str(source), data=original, chunks=(4,), zarr_format=3)
    get = zarr.Array.__getitem__
    blocks = []

    def checked_read(array, region):
        value = get(array, region)
        assert value.size <= 4
        blocks.append(value.size)
        if len(blocks) == 14:
            # Simulate silent damage on the final verification read.
            return value + 1
        return value

    with monkeypatch.context() as patch:
        patch.setattr(zarr.Array, "__getitem__", checked_read)
        with pytest.raises(ValueError, match="verification failed"):
            convert_array(source, dest)
    assert blocks == [4] * 12 + [1, 1]
    assert list(tmp_path.iterdir()) == [source]
    assert zarr.open_array(str(source), mode="r")[:].tobytes() == original.tobytes()


def test_refuses_to_overwrite_or_modify_source(tmp_path):
    source = tmp_path / "source"
    dest = tmp_path / "dest"
    zarr.create_array(store=str(source), data=np.arange(6), zarr_format=3)
    dest.mkdir()
    with pytest.raises(FileExistsError):
        convert_array(source, dest)
    (dest / "sentinel").write_bytes(b"unrelated")
    with pytest.raises(FileExistsError):
        convert_array(source, dest)
    assert (dest / "sentinel").read_bytes() == b"unrelated"
    with pytest.raises(FileExistsError):
        convert_array(source, source)
    with pytest.raises(ValueError, match="outside the source"):
        convert_array(source, source / "misplaced")
    assert not (source / "misplaced").exists()


def test_rejects_unsupported_stores_before_writing(tmp_path):
    dest = tmp_path / "dest"
    for i, (options, error, message) in enumerate([
        (dict(dtype="S4", zarr_format=2), TypeError, "boolean"),
        (dict(dtype="f8", chunks=(1 << 26,)), ValueError, "256 MiB"),
        (dict(dtype="u1", chunks=(2,), shards=(4,)), ValueError, "Sharded"),
    ]):
        source = tmp_path / str(i)
        zarr.create_array(store=str(source), shape=(8,), **options)
        with pytest.raises(error, match=message):
            convert_array(source, dest)
        assert not dest.exists()


def test_module_cli(tmp_path):
    source = tmp_path / "source"
    dest = tmp_path / "dest"
    data = np.arange(21, dtype="u1")
    zarr.create_array(store=str(source), data=data, chunks=(8,), zarr_format=3)
    command = [sys.executable, "-m", "quarkfold_zarr", "convert", str(source), str(dest),
               "--preset", "small"]
    result = subprocess.run(command, text=True, capture_output=True, check=True)
    assert "Verified 3 chunks" in result.stdout
    assert zarr.open_array(str(dest), mode="r")[:].tobytes() == data.tobytes()
    assert subprocess.run(command, capture_output=True).returncode != 0


def test_preserves_v2_null_fill(tmp_path):
    source = tmp_path / "v2"
    original = zarr.create_array(store=str(source), zarr_format=2, shape=(9,), chunks=(3,),
                                 dtype="u2", fill_value=None)
    original[3:6] = 1
    result = convert_array(source, tmp_path / "converted")
    assert result.fill_value is None
    assert original[:].tobytes() == result[:].tobytes()


def test_destination_claimed_during_conversion(tmp_path, monkeypatch):
    source = tmp_path / "source"
    dest = tmp_path / "dest"
    zarr.create_array(store=str(source), data=np.arange(3), chunks=(3,), zarr_format=3)
    get = zarr.Array.__getitem__

    def claim_destination(array, region):
        if not dest.exists():
            dest.mkdir()
            (dest / "other").write_bytes(b"external")
        return get(array, region)

    monkeypatch.setattr(zarr.Array, "__getitem__", claim_destination)
    with pytest.raises(FileExistsError):
        convert_array(source, dest)
    assert list(dest.iterdir()) == [dest / "other"]
    assert (dest / "other").read_bytes() == b"external"
    assert set(tmp_path.iterdir()) == {source, dest}
