//! Python owns the immutable input while native compression runs without the GIL.
#![forbid(unsafe_code)]
use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};
use quarkfold_engine::{Preset, chunk};

#[pyfunction]
fn encode<'py>(
    py: Python<'py>,
    data: &[u8],
    preset: &str,
    width: usize,
) -> PyResult<Bound<'py, PyBytes>> {
    let preset = match preset {
        "fast" => Preset::Fast,
        "balanced" => Preset::Balanced,
        "small" => Preset::Small,
        _ => return Err(PyValueError::new_err("Unknown QFold preset")),
    };
    let buf = py
        .detach(|| chunk::encode_grid(data, preset, width))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(PyBytes::new(py, &buf))
}

#[pyfunction]
fn decode<'py>(py: Python<'py>, data: &[u8], limit: usize) -> PyResult<Bound<'py, PyBytes>> {
    let buf = py
        .detach(|| chunk::decode(data, limit))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(PyBytes::new(py, &buf))
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("MAX_BYTES", chunk::MAX_BYTES)?;
    m.add_function(wrap_pyfunction!(encode, m)?)?;
    m.add_function(wrap_pyfunction!(decode, m)?)?;
    Ok(())
}
