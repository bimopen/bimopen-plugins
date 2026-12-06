// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The model of a 3D view as parts in the model's coordinates (metres, Z up), shared by the
//! 3D exports (DWG/DXF solids and the 3D formats).

use bimopen_geom::V3;
use bimopen_io::ExportOptions;
use bimopen_model::{Document, ElementId};

/// One element's part: its triangles in model coordinates.
pub struct Part {
    /// The element.
    pub id: ElementId,
    /// Its category's name.
    pub category: String,
    /// Its material's name (else its colour as `RRGGBB`).
    pub material: String,
    /// Its colour (linear rgba).
    pub color: [f32; 4],
    /// Its triangles.
    pub tris: Vec<[V3; 3]>,
}

/// The parts the 3D view of `eo` shows (`{3D}` when it names none), section box applied.
pub fn parts(doc: &Document, eo: &ExportOptions) -> Vec<Part> {
    let view = eo.view3d_view;
    let r = bimopen_regen::regen(doc);
    let mut items: Vec<_> =
        bimopen_regen::model3d::build(doc, &r).into_iter().filter(|i| doc.shows(view, i.id) && doc.category_visible(view, i.category)).collect();
    if let Some(b) = view.and_then(|v| doc.view_3d(v)).and_then(|v| v.section_box).filter(|b| b.active) {
        items.retain(|i| bimopen_regen::model3d::touches_box(i, &b));
    }
    items
        .into_iter()
        .filter(|i| !i.shape.tris.is_empty())
        .map(|i| {
            let tris = i.shape.tris.iter().map(|t| t.p.map(|p| i.place.as_ref().map_or(p, |x| x.point(p)))).collect();
            let material = match i.material.and_then(|m| doc.material(m)) {
                Some(m) => m.name.clone(),
                None => {
                    let c = i.color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
                }
            };
            Part { id: i.id, category: i.category.label().to_string(), material, color: i.color, tris }
        })
        .collect()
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
