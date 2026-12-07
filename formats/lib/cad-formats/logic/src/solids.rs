// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The model of a 3D view as parts in the model's coordinates (metres, Z up), shared by the
//! 3D exports (DWG/DXF solids and the 3D formats).

use bimopen_geom::V3;
use bimopen_io::ExportOptions;
use bimopen_model::Document;

pub use bimopen_regen::model3d::Part;

/// The parts the 3D view of `eo` shows (`{3D}` when it names none), section box applied.
pub fn parts(doc: &Document, eo: &ExportOptions) -> Vec<Part> {
    bimopen_regen::model3d::parts(doc, eo.view3d_view)
}

pub use bimopen_geom::triangle_normal as normal;


/// A name safe in the formats' identifiers: letters, digits and `_`.
pub fn ident(s: &str) -> String {
    let o: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if o.is_empty() { "_".into() } else { o }
}

/// The points of the triangles, each once (by its exact coordinates), and each triangle's
/// three indices.
pub fn indexed(tris: &[[V3; 3]]) -> (Vec<V3>, Vec<[usize; 3]>) {
    let mut seen: std::collections::HashMap<[u64; 3], usize> = std::collections::HashMap::new();
    let mut pts = Vec::new();
    let idx = tris
        .iter()
        .map(|t| {
            t.map(|p| {
                *seen.entry([p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).or_insert_with(|| {
                    pts.push(p);
                    pts.len() - 1
                })
            })
        })
        .collect();
    (pts, idx)
}
