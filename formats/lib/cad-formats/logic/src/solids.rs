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

/// The unit normal of a triangle (zero when degenerate).
pub fn normal(t: &[V3; 3]) -> V3 {
    let (a, b) = (t[1] - t[0], t[2] - t[0]);
    let n = V3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
    let l = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
    if l > 1e-15 { V3::new(n.x / l, n.y / l, n.z / l) } else { V3::new(0.0, 0.0, 0.0) }
}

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
