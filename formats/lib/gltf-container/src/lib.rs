// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The glTF binary container (`.glb`) and its node matrices, shared by the glTF export and the
//! mesh-formats plugin's import.

use serde_json::Value;

/// Why an export or a read failed.
#[derive(Debug, thiserror::Error)]
pub enum GltfError {
    /// No element in the scene.
    #[error("nothing to export")]
    Empty,
    /// A file that is not a `.glb`.
    #[error("not a glTF binary file: {0}")]
    Format(&'static str),
    /// The JSON chunk.
    #[error("{0}")]
    Json(#[from] serde_json::Error),
}

/// A `.glb`: the header, the JSON chunk padded with spaces, the binary chunk padded with zeros.
pub fn glb(g: &Value, bin: &[u8]) -> Result<Vec<u8>, GltfError> {
    let mut js = serde_json::to_vec(g)?;
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    let mut b = bin.to_vec();
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    let total = 12 + 8 + js.len() + if b.is_empty() { 0 } else { 8 + b.len() };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    if !b.is_empty() {
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&b);
    }
    Ok(out)
}

/// Reads a `.glb` back: its JSON and its binary chunk.
pub fn read_glb(bytes: &[u8]) -> Result<(Value, Vec<u8>), GltfError> {
    let u32_at = |i: usize| bytes.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    if bytes.get(0..4) != Some(b"glTF") {
        return Err(GltfError::Format("magic"));
    }
    if u32_at(4) != Some(2) {
        return Err(GltfError::Format("version"));
    }
    if u32_at(8) != Some(bytes.len() as u32) {
        return Err(GltfError::Format("length"));
    }
    let jl = u32_at(12).ok_or(GltfError::Format("chunk"))? as usize;
    if bytes.get(16..20) != Some(b"JSON") {
        return Err(GltfError::Format("JSON chunk"));
    }
    let js = bytes.get(20..20 + jl).ok_or(GltfError::Format("JSON chunk"))?;
    let g: Value = serde_json::from_slice(js)?;
    let at = 20 + jl;
    let bin = match u32_at(at) {
        Some(bl) if bytes.get(at + 4..at + 8) == Some(b"BIN\0") => bytes.get(at + 8..at + 8 + bl as usize).ok_or(GltfError::Format("BIN chunk"))?.to_vec(),
        _ => Vec::new(),
    };
    Ok((g, bin))
}

/// The identity matrix (column-major).
pub const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// The product a · b of two column-major matrices.
pub fn mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            m[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    m
}

/// A node's `matrix`, or its translation, rotation (quaternion) and scale.
pub fn node_matrix(n: &Value) -> [f64; 16] {
    let f = |k: &str, d: &[f64]| n[k].as_array().map_or(d.to_vec(), |a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect());
    if let Some(m) = n["matrix"].as_array().filter(|a| a.len() == 16) {
        let mut out = IDENTITY;
        for (o, v) in out.iter_mut().zip(m) {
            *o = v.as_f64().unwrap_or(0.0);
        }
        return out;
    }
    let (t, q, s) = (f("translation", &[0.0; 3]), f("rotation", &[0.0, 0.0, 0.0, 1.0]), f("scale", &[1.0; 3]));
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let r = [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + z * w),
        2.0 * (x * z - y * w),
        2.0 * (x * y - z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + x * w),
        2.0 * (x * z + y * w),
        2.0 * (y * z - x * w),
        1.0 - 2.0 * (x * x + y * y),
    ];
    [r[0] * s[0], r[1] * s[0], r[2] * s[0], 0.0, r[3] * s[1], r[4] * s[1], r[5] * s[1], 0.0, r[6] * s[2], r[7] * s[2], r[8] * s[2], 0.0, t[0], t[1], t[2], 1.0]
}
