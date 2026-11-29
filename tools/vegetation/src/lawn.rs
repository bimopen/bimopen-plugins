// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lawn: the region's surface and grass tufts scattered inside it, fewer at coarser LOD.

use crate::shape::Mesh;

/// Tufts per square metre by LOD (0 = finest).
pub fn density(lod: u8) -> f64 { match lod { 0 => 16.0, 1 => 4.0, _ => 0.0 } }

pub fn inside(p: (f64, f64), poly: &[(f64, f64)]) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 { c = !c; }
    }
    c
}

/// Tuft positions on a jittered grid (deterministic).
pub fn tufts(poly: &[(f64, f64)], lod: u8) -> Vec<(f64, f64)> {
    let d = density(lod);
    if d == 0.0 || poly.len() < 3 { return vec![]; }
    let step = 1.0 / d.sqrt();
    let (x0, x1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let mut out = vec![];
    let mut seed = 0x9e3779b9u32;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f64 / u32::MAX as f64 };
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let p = (x + rnd() * step, y + rnd() * step);
            if inside(p, poly) { out.push(p); }
            x += step;
        }
        y += step;
    }
    out
}

/// A tuft: three crossed blades, 0.12 m high, swaying at the tips.
pub fn tuft_mesh() -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] };
    for k in 0..3 {
        let a = std::f32::consts::PI * k as f32 / 3.0;
        let (c, s) = (a.cos() * 0.03, a.sin() * 0.03);
        let b = m.sway.len() as u32;
        for (x, y, z, w) in [(-c, -s, 0.0, 0.0), (c, s, 0.0, 0.0), (0.0, 0.0, 0.12, 1.0)] {
            m.pos.extend([x, y, z]); m.nrm.extend([-s, c, 0.0]); m.uv.extend([0.5, z / 0.12]); m.sway.push(w);
        }
        m.idx.extend([b, b + 1, b + 2]);
    }
    m
}

/// The region as a fan of triangles at z = 0 (convex or star-shaped outlines).
pub fn surface(poly: &[(f64, f64)]) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] };
    for &(x, y) in poly { m.pos.extend([x as f32, y as f32, 0.0]); m.nrm.extend([0.0, 0.0, 1.0]); m.uv.extend([x as f32, y as f32]); m.sway.push(0.0); }
    for i in 1..poly.len().saturating_sub(1) as u32 { m.idx.extend([0, i, i + 1]); }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tufts_by_lod_inside() {
        let sq = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        let fine = tufts(&sq, 0);
        assert!(fine.len() > 200 && fine.len() < 300, "{}", fine.len());
        assert!(tufts(&sq, 1).len() < fine.len());
        assert!(tufts(&sq, 2).is_empty());
        assert!(fine.iter().all(|&p| inside(p, &sq)));
        assert_eq!(surface(&sq).idx.len(), 6);
    }
}
