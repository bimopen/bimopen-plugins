// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Procedural surface detail of vegetation (tileable): a relief per kind, made into a colour
//! image (a material's colour times the relief's light and shade), a normal map, a height map
//! and a roughness map (green), so no surface reads as smooth plastic.

/// Texels of each side of a detail image.
pub const SIDE: usize = 256;

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Value noise of period `p` cells across `SIDE` (wraps at the image's edges).
fn noise(x: f32, y: f32, px: i32, py: i32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: i32, b: i32| hash(a.rem_euclid(px), b.rem_euclid(py), s);
    let (a, b, c, d) = (h(xi, yi), h(xi + 1, yi), h(xi, yi + 1), h(xi + 1, yi + 1));
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

/// Octaves of noise starting at `px` × `py` cells.
fn fbm(u: f32, v: f32, px: i32, py: i32, oct: u32, s: u32) -> f32 {
    let (mut sum, mut amp, mut tot) = (0.0, 1.0, 0.0);
    for o in 0..oct {
        let k = 1 << o;
        sum += amp * noise(u * (px * k) as f32, v * (py * k) as f32, px * k, py * k, s + o);
        tot += amp;
        amp *= 0.5;
    }
    sum / tot
}

/// Distance to the nearest of a jittered `n` × `n` grid of points (wrapping), in cells.
fn cells(u: f32, v: f32, n: i32, s: u32) -> f32 {
    let (x, y) = (u * n as f32, v * n as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let mut d = f32::MAX;
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (xi + i, yi + j);
            let (ox, oy) = (hash(cx.rem_euclid(n), cy.rem_euclid(n), s), hash(cx.rem_euclid(n), cy.rem_euclid(n), s + 7));
            let (dx, dy) = (cx as f32 + ox - x, cy as f32 + oy - y);
            d = d.min((dx * dx + dy * dy).sqrt());
        }
    }
    d
}

/// The relief of `kind` (0..1, `SIDE`², the first row the top of the image).
pub fn height(kind: &str) -> Vec<f32> {
    thread_local! { static CACHE: std::cell::RefCell<std::collections::HashMap<String, Vec<f32>>> = Default::default(); }
    if let Some(h) = CACHE.with(|c| c.borrow().get(kind).cloned()) {
        return h;
    }
    let h = paint(kind);
    CACHE.with(|c| c.borrow_mut().insert(kind.to_owned(), h.clone()));
    h
}

fn paint(kind: &str) -> Vec<f32> {
    let n = SIDE as f32;
    (0..SIDE * SIDE)
        .map(|i| {
            let (u, v) = ((i % SIDE) as f32 / n, (i / SIDE) as f32 / n);
            let h = match kind {
                // Skin: fine pores and a soft unevenness.
                "fruit" => 0.75 * fbm(u, v, 6, 6, 3, 11) + 0.25 * (1.0 - (cells(u, v, 48, 3) * 2.2).min(1.0)),
                // A blade: veins along it (u across, v up), a little unevenness.
                "grass" => 0.6 * (0.5 + 0.5 * (u * std::f32::consts::TAU * 6.0 + 2.0 * fbm(u, v, 4, 2, 2, 5)).sin()) + 0.4 * fbm(u, v, 16, 2, 2, 9),
                // Turf: matted short strokes and clumps.
                "lawn" => {
                    0.5 * fbm(u, v, 8, 8, 4, 21)
                        + 0.5 * (0.5 + 0.5 * ((u * 64.0 + 3.0 * fbm(u, v, 8, 8, 2, 4)) * std::f32::consts::TAU).sin()) * fbm(u, v, 32, 32, 2, 8)
                }
                // Clipped foliage: leaf clumps with dark gaps between them.
                "hedge" => 0.7 * (1.0 - (cells(u, v, 14, 31) * 1.4).min(1.0)) + 0.3 * fbm(u, v, 16, 16, 3, 17),
                // Leaves, petals, bark, cups, litter: a fine grain.
                _ => fbm(u, v, 16, 16, 3, kind.len() as u32 * 13),
            };
            h.clamp(0.0, 1.0)
        })
        .collect()
}

fn enc(v: f32) -> u8 {
    (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8
}

/// The colour image: linear colour `c` times the relief's shade (0.72..1), as sRGB, opaque.
pub fn texture(h: &[f32], c: (f32, f32, f32)) -> Vec<u8> {
    h.iter()
        .flat_map(|&v| {
            let k = 0.72 + 0.28 * v;
            [enc(c.0 * k), enc(c.1 * k), enc(c.2 * k), 255]
        })
        .collect()
}

/// The height map (red = height).
pub fn bump(h: &[f32]) -> Vec<u8> {
    h.iter()
        .flat_map(|&v| {
            let b = (v * 255.0).round() as u8;
            [b, b, b, 255]
        })
        .collect()
}

/// The roughness map (green, times the material's roughness): hollows rougher, never glossy.
pub fn roughness(h: &[f32]) -> Vec<u8> {
    h.iter().flat_map(|&v| [255, (255.0 * (1.0 - 0.15 * v)).round() as u8, 0, 255]).collect()
}

/// The tangent-space normal map of the relief, of slope `str` per 1/16 of the image.
pub fn normal(h: &[f32], str: f32) -> Vec<u8> {
    let l = |x: isize, y: isize| h[y.rem_euclid(SIDE as isize) as usize * SIDE + x.rem_euclid(SIDE as isize) as usize];
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE as isize {
        for x in 0..SIDE as isize {
            let k = str * SIDE as f32 / 32.0;
            let (dx, dy) = ((l(x + 1, y) - l(x - 1, y)) * k, (l(x, y + 1) - l(x, y - 1)) * k);
            let n = (dx * dx + dy * dy + 1.0).sqrt();
            let e = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
            out.extend_from_slice(&[e(-dx / n), e(dy / n), e(1.0 / n), 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_relief_and_tiles() {
        for k in ["fruit", "grass", "lawn", "hedge", "leaf"] {
            let h = height(k);
            assert_eq!(h.len(), SIDE * SIDE);
            let (lo, hi) = h.iter().fold((1.0f32, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
            assert!(hi - lo > 0.2, "{k}: flat relief");
            // Wraps: across the edge no bigger a step than inside.
            let seam: f32 = (0..SIDE).map(|y| (h[y * SIDE] - h[y * SIDE + SIDE - 1]).abs()).sum::<f32>() / SIDE as f32;
            let step: f32 = (0..SIDE).map(|y| (h[y * SIDE + 1] - h[y * SIDE]).abs()).sum::<f32>() / SIDE as f32;
            assert!(seam < step * 1.5 + 0.01, "{k}: seam {seam} over steps of {step}");
            assert_eq!(texture(&h, (0.5, 0.5, 0.5)).len(), SIDE * SIDE * 4);
            assert_eq!(normal(&h, 4.0).len(), SIDE * SIDE * 4);
        }
    }

    #[test]
    fn roughness_never_glossy() {
        let r = roughness(&height("fruit"));
        assert!(r.as_chunks::<4>().0.iter().all(|p| p[1] >= 216));
    }
}
