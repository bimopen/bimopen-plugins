// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! STL: the 3D view's triangles as a binary STL, in millimetres.

use bimopen_cad_logic::solids::{normal, parts};
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;

/// The 3D view of `eo` as a binary STL.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let tris: Vec<_> = parts(doc, eo).into_iter().flat_map(|p| p.tris).collect();
    let mut o = Vec::with_capacity(84 + tris.len() * 50);
    let mut head = *b"BIMopen STL, millimetres                                                        ";
    head[79] = b' ';
    o.extend_from_slice(&head);
    o.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in &tris {
        let n = normal(t);
        for v in [n.x, n.y, n.z] {
            o.extend_from_slice(&(v as f32).to_le_bytes());
        }
        for p in t {
            for v in [p.x, p.y, p.z] {
                o.extend_from_slice(&((v * 1000.0) as f32).to_le_bytes());
            }
        }
        o.extend_from_slice(&[0, 0]);
    }
    Ok(o)
}
