// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lawn: the region's surface and grass tufts scattered inside it, fewer at coarser LOD.

use crate::shape::Mesh;
use std::f64::consts::TAU;

/// Turf patches per square metre by LOD (0 = finest); each patch holds many blades.
pub fn density(lod: u8) -> f64 { match lod { 0 => 16.0, 1 => 4.0, _ => 0.0 } }

/// Blade grid spacing, blades per cell (template), base width and height factor by LOD (the mockup's near/mid bands).
fn band(lod: u8) -> (f64, u32, f64, f64, f64) { match lod { 0 => (0.05, 1, 0.009, 1.0, 150.0), _ => (0.15, 3, 0.022, 0.9, 120.0) } }

fn fract(x: f64) -> f64 { x - x.floor() }
fn smooth(e0: f64, e1: f64, x: f64) -> f64 { let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// The mockup's `h21` hash.
pub fn h21(x: f64, y: f64) -> f64 {
    let (mut a, mut b) = (fract(x * 123.34), fract(y * 456.21));
    let d = a * (a + 45.32) + b * (b + 45.32);
    a += d; b += d;
    fract(a * b)
}
/// The mockup's value noise `vn`.
pub fn vn(x: f64, y: f64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let (f, g) = (fract(x), fract(y));
    let (f, g) = (f * f * (3.0 - 2.0 * f), g * g * (3.0 - 2.0 * g));
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    l(l(h21(i, j), h21(i + 1.0, j), f), l(h21(i, j + 1.0), h21(i + 1.0, j + 1.0), f), g)
}

/// Meadow-grass preset: height, density, variation, wide-blade mix, flowers, clover, worn.
const MEADOW: (f64, f64, f64, f64, f64, f64, f64) = (0.16, 140.0, 0.5, 0.35, 0.004, 0.04, 0.05);

/// A turf patch (side `1/sqrt(density)`): the mockup's blade template and per-blade hashes, baked.
pub fn turf_mesh(lod: u8, seed: u32) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
    let side = 1.0 / density(lod).max(1.0).sqrt();
    let (sp, per, width, hk, dref) = band(lod);
    let (hgt, dens, var, mix, flow, clover, worn0) = MEADOW;
    let (uh, ud, sd) = (hgt * hk, (dens / dref).min(1.0), seed as f64);
    let n = (side / sp).round() as i32;
    for gy in 0..n {
        for gx in 0..n {
            let cell = ((gx as f64 + 0.5) * sp - side / 2.0, (gy as f64 + 0.5) * sp - side / 2.0);
            let ck = ((cell.0 / sp + 0.5).floor() + sd * 17.13, (cell.1 / sp + 0.5).floor() + sd * 17.13);
            let hh = |o: f64| h21(ck.0 + o, ck.1 + o);
            let (h1, h2, h3, h4) = (hh(0.0), hh(3.1), hh(7.7), hh(11.3));
            let p = (cell.0 + (h1 - 0.5) * sp * 1.35, cell.1 + (h2 - 0.5) * sp * 1.35);
            // Noise sampled in a seed-shifted frame: each patch variant differs.
            let q = (p.0 + sd * 3.7, p.1 + sd * 5.1);
            let clump = vn(q.0 * 1.7 + sd, q.1 * 1.7 + sd);
            let (h6, h7) = (hh(23.7), hh(31.1));
            let worn = smooth(worn0, worn0 - 0.12, vn(q.0 * 0.16 + sd * 3.0, q.1 * 0.16 + sd * 3.0) + 0.25 * vn(q.0 * 0.9, q.1 * 0.9));
            let (is_f, is_w) = (h6 < flow, h7 < mix);
            let is_c = !is_f && h6 < flow + clover;
            if !(h3 < ud * (0.55 + 0.7 * clump) * (1.0 - 0.7 * worn)) { continue; }
            let mut bh = uh * (0.45 + 1.1 * clump) * (1.0 + (h1 - 0.5) * 2.0 * var);
            if is_c { bh *= 0.45; }
            if is_f { bh *= 1.25; }
            if worn > 0.5 { bh *= 0.6; }
            for b in 0..per {
                let ang = h4 * TAU + b as f64 * 2.0944;
                let (ca, sa) = (ang.cos(), ang.sin());
                let fdir = (-sa, ca);
                let lean = (0.12 + 0.55 * h2) * bh;
                let base = m.sway.len() as u32;
                // BLADE_MAIN's per-blade colour as a factor of the patch tint (hue, wide, clover, dark base, flowers, dry tips).
                let k0 = mixc((0.88, 1.02, 0.86), (1.06, 0.99, 0.9), h1 as f32);
                let mut k = (k0.0 / 0.97, k0.1 / 1.005, k0.2 / 0.88);
                if is_w { k = (k.0 * 0.86, k.1 * 0.95, k.2 * 0.9); }
                if is_c { k = (k.0 * 0.75, k.1 * 0.95, k.2 * 0.8); }
                // The mockup's colours are linear (its C() decodes the hex): relative to the base's linear value.
                let lin3 = |c: (f32, f32, f32)| (c.0.powf(2.2), c.1.powf(2.2), c.2.powf(2.2));
                let rb = lin3(srgb(0x56703a));
                let rel = |c: (f32, f32, f32)| (c.0 / rb.0, c.1 / rb.1, c.2 / rb.2);
                let fc = rel(if h2 < 0.5 { lin3(srgb(0xf4f1ea)) } else if h2 < 0.75 { (0.95, 0.78, 0.15) } else { (0.55, 0.42, 0.85) });
                let dry = rel(lin3(srgb(0x8c8a5c)));
                let mut col = vec![];
                let mut vert = |x: f64, y: f64| {
                    let mut c = mixc((k.0 * 0.12, k.1 * 0.12, k.2 * 0.12), k, smooth(0.0, 0.75, y) as f32);
                    if is_f { c = mixc(c, fc, smooth(0.78, 0.86, y) as f32); }
                    c = mixc(c, dry, (smooth(0.6, 1.0, y) * if h4 >= 0.8 { 0.5 } else { 0.0 } * if sp <= 0.1 { 1.0 } else { 0.0 }) as f32);
                    // A factor of the instance's tint (the patch colour, decoded from sRGB by the host).
                    col.extend([c.0.max(0.0), c.1.max(0.0), c.2.max(0.0)]);
                    let w = if is_f { width * (0.6 + smooth(0.75, 0.9, y) * 6.0) * (1.0 - smooth(0.92, 1.0, y)) }
                        else { width * (1.0 - y * y * 0.92) * (0.7 + 0.6 * h2) * if is_w { 1.9 } else { 1.0 } * if is_c { 4.5 } else { 1.0 } };
                    let (px, py) = (p.0 + x * w * ca + fdir.0 * y * y * lean, p.1 + x * w * sa + fdir.1 * y * y * lean);
                    m.pos.extend([px as f32, py as f32, (y * bh - y * y * lean * 0.35).max(0.0) as f32]);
                    m.nrm.extend([(fdir.0 * 0.35) as f32, (fdir.1 * 0.35) as f32, 1.0]);
                    m.uv.extend([(x + 0.5) as f32, y as f32]);
                    m.sway.push((y * y) as f32);
                };
                for k in 0..5 { let y = k as f64 / 5.0; vert(-0.5, y); vert(0.5, y); }
                vert(0.0, 1.0);
                m.col.extend(col);
                for k in 0..4 { let a = base + k * 2; m.idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]); }
                let a = base + 8;
                m.idx.extend([a, a + 1, a + 2]);
            }
        }
    }
    m
}

fn srgb(c: u32) -> (f32, f32, f32) { (((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0) }
fn mixc(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) { let t = t.clamp(0.0, 1.0); (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t) }

/// Lawn colour by northern month (the mockup's seasonState grass colour, mid-month day).
pub fn lawn_colour(month: u8) -> (f32, f32, f32) {
    let d = (month.clamp(1, 12) as f32 - 1.0) * 30.42 + 15.0;
    let (summer, spring, autumn, winter) = (srgb(0x56703a), srgb(0x64803e), srgb(0x6e7240), srgb(0x76724e));
    if !(75.0..=335.0).contains(&d) { winter }
    else if d < 160.0 { mixc(spring, summer, (d - 75.0) / 85.0) }
    else if d < 255.0 { summer }
    else { mixc(summer, autumn, (d - 255.0) / 80.0) }
}

/// Patch tint: the blade shader's hue drift and worn dry spots, sampled at the patch position.
pub fn patch_tint(base: (f32, f32, f32), p: (f64, f64)) -> (f32, f32, f32) {
    let hue = (vn(p.0 * 0.21, p.1 * 0.21) * 0.6 + h21(p.0, p.1) * 0.4) as f32;
    let k = mixc((0.88, 1.02, 0.86), (1.06, 0.99, 0.9), hue);
    let col = (base.0 * 1.05 * k.0, base.1 * 1.05 * k.1, base.2 * 1.05 * k.2);
    let worn = smooth(MEADOW.6, MEADOW.6 - 0.12, vn(p.0 * 0.16, p.1 * 0.16) + 0.25 * vn(p.0 * 0.9, p.1 * 0.9)) as f32;
    let dry = srgb(0x8c8a5c);
    mixc(col, (dry.0 * 1.1, dry.1 * 1.1, dry.2 * 1.1), worn * 0.7)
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
/// Whether `p` is on one of `covers` or within `margin` of its edge.
pub fn covered(p: (f64, f64), covers: &[Vec<(f64, f64)>], margin: f64) -> bool {
    covers.iter().any(|c| {
        inside(p, c)
            || (0..c.len()).any(|i| {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                let d = (b.0 - a.0, b.1 - a.1);
                let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-12)).clamp(0.0, 1.0);
                (p.0 - a.0 - d.0 * t).hypot(p.1 - a.1 - d.1 * t) < margin
            })
    })
}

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
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
    for &(x, y) in poly { m.pos.extend([x as f32, y as f32, 0.0]); m.nrm.extend([0.0, 0.0, 1.0]); m.uv.extend([x as f32, y as f32]); m.sway.push(0.0); }
    for i in 1..poly.len().saturating_sub(1) as u32 { m.idx.extend([0, i, i + 1]); }
    m
}

/// Fallen leaves under a crown of radius `rc`: small flat cards, denser near the trunk.
pub fn litter_mesh(rc: f64, count: u32, seed: u32) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
    let mut s = seed.wrapping_mul(2246822519) | 1;
    let mut r = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f64 / u32::MAX as f64 };
    for _ in 0..count {
        let (d, a, b) = (rc * r().sqrt() * 1.1, r() * std::f64::consts::TAU, r() * std::f64::consts::TAU);
        let (x, y, l) = (d * a.cos(), d * a.sin(), 0.03 + 0.03 * r());
        let z = 0.004 + 0.004 * r();
        let k = m.sway.len() as u32;
        for (u, v) in [(-1.0, -0.4), (1.0, -0.4), (1.0, 0.4), (-1.0, 0.4)] {
            m.pos.extend([(x + l * (u * b.cos() - v * b.sin())) as f32, (y + l * (u * b.sin() + v * b.cos())) as f32, z as f32]);
            m.nrm.extend([0.0, 0.0, 1.0]); m.uv.extend([(v as f32 + 0.4) / 0.8 * 0.5, 0.5 + (u as f32 + 1.0) / 4.0]); m.sway.push(0.0);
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
        // Blade triangles per square metre fall with LOD.
        let per_m2 = |m: &crate::shape::Mesh, l: u8| m.idx.len() as f64 / 3.0 * density(l);
        assert!(t0.idx.len() / 3 > 100 && per_m2(&t1, 1) < per_m2(&t0, 0));
        assert!(t0.pos.chunks(3).all(|p| p[2] >= 0.0 && p[2] < 0.6));
    }
}
