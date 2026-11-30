// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lawn: the region's surface and grass tufts scattered inside it, fewer at coarser LOD.

use crate::shape::Mesh;

/// Turf patches per square metre by LOD (0 = finest); each patch holds many blades.
pub fn density(lod: u8) -> f64 { match lod { 0 => 16.0, 1 => 4.0, _ => 0.0 } }

/// Blades per patch and segments per blade by LOD.
fn blades(lod: u8) -> (u32, u32) { match lod { 0 => (60, 4), _ => (40, 2) } }

/// A turf patch (one cell, side `1/sqrt(density)`): tapered, curved, leaning blades of varied height.
pub fn turf_mesh(lod: u8, seed: u32) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] };
    let side = (1.0 / density(lod).max(1.0).sqrt()) as f32;
    let (n, seg) = blades(lod);
    let mut s = seed.wrapping_mul(2654435761) | 1;
    let mut r = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 };
    for _ in 0..n {
        let (x, y) = ((r() - 0.5) * side, (r() - 0.5) * side);
        let h = 0.07 + 0.11 * r() * r() + 0.04 * r();
        let w = 0.004 + 0.004 * r();
        let a = r() * std::f32::consts::TAU;
        let (ca, sa) = (a.cos(), a.sin());
        let lean = (0.15 + 0.5 * r()) * h;
        let b = m.sway.len() as u32;
        for k in 0..=seg {
            let t = k as f32 / seg as f32;
            let ww = if k == seg { 0.0 } else { w * (1.0 - t * t * 0.9) };
            let (cx, cy, cz) = (x - sa * t * t * lean, y + ca * t * t * lean, t * h - t * t * lean * 0.3);
            for side in [-1.0f32, 1.0] {
                if k == seg && side > 0.0 { break; }
                m.pos.extend([cx + side * ww * ca, cy + side * ww * sa, cz]);
                m.nrm.extend([-sa * 0.35, ca * 0.35, 1.0]);
                m.uv.extend([0.5 + side * 0.5, t]);
                m.sway.push(t * t);
            }
        }
        for k in 0..seg - 1 { let a = b + 2 * k; m.idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]); }
        let a = b + 2 * (seg - 1);
        m.idx.extend([a, a + 1, a + 2]);
    }
    m
}

/// Lawn colour by northern month: fresh in spring, drier in late summer, dull in winter.
pub fn lawn_colour(month: u8) -> (f32, f32, f32) {
    match month { 3..=5 => (0.30, 0.58, 0.20), 6 | 7 => (0.33, 0.52, 0.20), 8 | 9 => (0.42, 0.50, 0.24), 10 | 11 => (0.34, 0.47, 0.22), _ => (0.32, 0.42, 0.24) }
}

/// Patch tint: the lawn colour with a smooth per-position variation (clumps, dry spots).
pub fn patch_tint(base: (f32, f32, f32), p: (f64, f64)) -> (f32, f32, f32) {
    let v = ((p.0 * 0.83).sin() * (p.1 * 0.61).cos() * 0.5 + (p.0 * 2.3 + p.1 * 1.7).sin() * 0.25) as f32;
    (base.0 * (1.0 + 0.10 * v), base.1 * (1.0 + 0.06 * v), base.2 * (1.0 - 0.05 * v))
}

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

/// The region as a fan of triangles at z = 0 (convex or star-shaped outlines).
pub fn surface(poly: &[(f64, f64)]) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] };
    for &(x, y) in poly { m.pos.extend([x as f32, y as f32, 0.0]); m.nrm.extend([0.0, 0.0, 1.0]); m.uv.extend([x as f32, y as f32]); m.sway.push(0.0); }
    for i in 1..poly.len().saturating_sub(1) as u32 { m.idx.extend([0, i, i + 1]); }
    m
}

/// Fallen leaves under a crown of radius `rc`: small flat cards, denser near the trunk.
pub fn litter_mesh(rc: f64, count: u32, seed: u32) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] };
    let mut s = seed.wrapping_mul(2246822519) | 1;
    let mut r = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f64 / u32::MAX as f64 };
    for _ in 0..count {
        let (d, a, b) = (rc * r().sqrt() * 1.1, r() * std::f64::consts::TAU, r() * std::f64::consts::TAU);
        let (x, y, l) = (d * a.cos(), d * a.sin(), 0.03 + 0.03 * r());
        let z = 0.004 + 0.004 * r();
        let k = m.sway.len() as u32;
        for (u, v) in [(-1.0, -0.4), (1.0, -0.4), (1.0, 0.4), (-1.0, 0.4)] {
            m.pos.extend([(x + l * (u * b.cos() - v * b.sin())) as f32, (y + l * (u * b.sin() + v * b.cos())) as f32, z as f32]);
            m.nrm.extend([0.0, 0.0, 1.0]); m.uv.extend([(u as f32 + 1.0) / 2.0, (v as f32 + 0.4) / 0.8]); m.sway.push(0.0);
        }
        m.idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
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
        let (t0, t1) = (turf_mesh(0, 1), turf_mesh(1, 1));
        assert!(t0.idx.len() / 3 > 300 && t1.idx.len() < t0.idx.len());
        assert!(t0.pos.chunks(3).all(|p| p[2] >= 0.0 && p[2] < 0.3));
    }
}
