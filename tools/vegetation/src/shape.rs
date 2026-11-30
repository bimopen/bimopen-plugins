// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Plant shapes: crown profile by habit, 3D prototype meshes and 2D symbols.

use crate::season::Species;
use std::f64::consts::TAU;

/// Crown radius at relative height `t` (0 bottom of crown .. 1 top), as a share of the crown radius.
pub fn profile(habit: &str, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match habit {
        "conical" => 1.0 - t,
        "columnar" => (1.0 - (2.0 * t - 1.0).powi(4)).max(0.0).sqrt() * 0.9,
        "weeping" => (t * std::f64::consts::PI).sin().powf(0.6),
        "umbrella" => if t < 0.5 { 0.3 + 1.4 * t } else { (1.0 - (2.0 * t - 1.0).powi(2)).sqrt() },
        "spreading" => (1.0 - (2.0 * t - 1.0).powi(2)).sqrt().powf(0.7),
        _ => (1.0 - (2.0 * t - 1.0).powi(2)).sqrt(),
    }
}

/// Share of the height that is clear trunk.
pub fn trunk_share(s: &Species) -> f64 {
    match (s.category.as_str(), s.habit.as_str()) {
        ("conifer", _) => 0.15,
        (_, "weeping") => 0.25,
        ("tree", _) => 0.35,
        _ => 0.05,
    }
}

#[derive(Clone)]
pub struct Mesh { pub pos: Vec<f32>, pub nrm: Vec<f32>, pub uv: Vec<f32>, pub sway: Vec<f32>, pub idx: Vec<u32>, pub col: Vec<f32>, /** Instances of this mesh: 12 floats of map rows + rgb each (empty: drawn once). */ pub inst: Vec<f32> }

/// Surface of revolution of `r(t)` from z0 to z1, `seg` around, `rings` up; sway grows with height.
pub fn lathe(r: &dyn Fn(f64) -> f64, z0: f64, z1: f64, seg: u32, rings: u32, sway: bool) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
    for j in 0..=rings {
        let t = j as f64 / rings as f64;
        let z = z0 + (z1 - z0) * t;
        let rr = r(t);
        for i in 0..=seg {
            let a = TAU * i as f64 / seg as f64;
            let (c, s) = (a.cos(), a.sin());
            m.pos.extend([(rr * c) as f32, (rr * s) as f32, z as f32]);
            m.nrm.extend([c as f32, s as f32, 0.0]);
            m.uv.extend([i as f32 / seg as f32, t as f32]);
            m.sway.push(if sway { t as f32 } else { 0.0 });
        }
    }
    let w = seg + 1;
    for j in 0..rings {
        for i in 0..seg {
            let a = j * w + i;
            m.idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    m
}

/// The root flare: a short sleeve of radius `r` and height `h` swelling into 3–5 buttresses at its foot,
/// blended into the trunk at its top (seeded per species).
pub fn root_flare(r: f64, h: f64, seed: u32, lod: u8) -> Mesh {
    let mut x = seed.wrapping_mul(2654435761).max(1);
    let mut rnd = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as f64 / u32::MAX as f64 };
    let (nb, ph) = (3.0 + (rnd() * 3.0).floor(), rnd() * TAU);
    let (seg, rings) = match lod { 0 => (40, 8), 1 => (20, 4), _ => (10, 2) };
    let mut m = lathe(&|_| r, 0.0, h, seg, rings, false);
    for k in 0..m.sway.len() {
        let (px, py, pz) = (m.pos[3 * k] as f64, m.pos[3 * k + 1] as f64, m.pos[3 * k + 2] as f64);
        let u = 1.0 - pz / h;
        let but = (nb * py.atan2(px) + ph).cos().max(0.0).powi(4);
        let f = 1.0 + (0.9 + 3.2 * but) * u * u * u;
        m.pos[3 * k] = (px * f) as f32;
        m.pos[3 * k + 1] = (py * f) as f32;
    }
    m
}

/// A straight beam of `profile` (width offset, height) from `a` to `b` at height `z`: the pit's bevelled kerb.
pub fn beam(a: (f64, f64), b: (f64, f64), z: f64, profile: &[(f64, f64)]) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
    let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1e-9);
    let n = (-(b.1 - a.1) / l, (b.0 - a.0) / l);
    for k in 0..profile.len() {
        let (p, q) = (profile[k], profile[(k + 1) % profile.len()]);
        let base = m.sway.len() as u32;
        for (e, o) in [(a, p), (b, p), (b, q), (a, q)] {
            m.pos.extend([(e.0 + n.0 * o.0) as f32, (e.1 + n.1 * o.0) as f32, (z + o.1) as f32]);
            m.nrm.extend([0.0, 0.0, 1.0]);
            m.uv.extend([0.0, 0.0]);
            m.sway.push(0.0);
        }
        m.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    m
}

/// The pit kerb's section: 9 cm wide, its top flush with the paving at 0, bevelled 12 mm, down to `-depth`.
pub fn kerb_profile(depth: f64) -> Vec<(f64, f64)> {
    let (w, b) = (0.09, 0.012);
    vec![(0.0, -depth), (w, -depth), (w, -b), (w - b, 0.0), (b, 0.0), (0.0, -b)]
}

/// Segments around per level of detail (0 = finest).
pub fn segments(lod: u8) -> (u32, u32) { match lod { 0 => (24, 16), 1 => (12, 8), _ => (6, 4) } }

/// Trunk and crown prototypes of a species at unit scale (height and crown in metres).
pub fn plant_meshes(s: &Species, lod: u8) -> (Mesh, [Mesh; 8]) {
    // Branching skeleton with leaf cards, as the species grows: once per species, size and LOD.
    type Key = (String, u64, u64, u8);
    thread_local! { static CACHE: std::cell::RefCell<std::collections::HashMap<Key, (Mesh, [Mesh; 8])>> = Default::default(); }
    let key = (s.name.clone(), s.height.unwrap_or(-1.0).to_bits(), s.crown.unwrap_or(-1.0).to_bits(), lod);
    if let Some(m) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return m;
    }
    let m = crate::tree::tree_meshes(s, lod, 1);
    CACHE.with(|c| c.borrow_mut().insert(key, m.clone()));
    m
}

/// Lathe trunk and crown (the plain massing shape).
pub fn lathe_meshes(s: &Species, lod: u8) -> (Mesh, Mesh) {
    let h = s.height.unwrap_or(1.0);
    let rc = s.crown.unwrap_or(1.0) / 2.0;
    let zt = h * trunk_share(s);
    let (seg, rings) = segments(lod);
    let rt = (h * 0.018).max(0.02);
    let trunk = lathe(&|t| rt * (1.0 - 0.3 * t), 0.0, zt.max(h * 0.6), seg.min(8), 2, false);
    let habit = s.habit.clone();
    let crown = lathe(&move |t| rc * profile(&habit, t), zt, h, seg, rings, true);
    (trunk, crown)
}

/// Plan symbol: circle (Coarse), circle + trunk cross (Medium), lobed canopy + trunk (Fine).
pub fn plan_symbol(rc: f64, detail: u8) -> Vec<(Vec<(f64, f64)>, bool)> {
    let n = 48;
    let circle = |r: &dyn Fn(f64) -> f64| (0..n).map(|i| { let a = TAU * i as f64 / n as f64; (r(a) * a.cos(), r(a) * a.sin()) }).collect::<Vec<_>>();
    let mut out = vec![];
    match detail {
        0 => out.push((circle(&|_| rc), true)),
        1 => {
            out.push((circle(&|_| rc), true));
            let k = rc * 0.15;
            out.push((vec![(-k, 0.0), (k, 0.0)], false));
            out.push((vec![(0.0, -k), (0.0, k)], false));
        }
        _ => {
            out.push((circle(&|a| rc * (0.9 + 0.1 * (7.0 * a).cos().abs())), true));
            out.push((circle(&|_| rc * 0.06), true));
        }
    }
    out
}

/// Elevation/section silhouette: trunk lines and crown outline in (offset, z).
pub fn side_symbol(s: &Species, detail: u8) -> Vec<(Vec<(f64, f64)>, bool)> {
    let h = s.height.unwrap_or(1.0);
    let rc = s.crown.unwrap_or(1.0) / 2.0;
    let zt = h * trunk_share(s);
    let rt = (h * 0.018).max(0.02);
    let n = match detail { 0 => 8, 1 => 16, _ => 32 };
    let mut crown: Vec<(f64, f64)> = (0..=n).map(|j| { let t = j as f64 / n as f64; (rc * profile(&s.habit, t), zt + (h - zt) * t) }).collect();
    let left: Vec<_> = crown.iter().rev().map(|&(x, z)| (-x, z)).collect();
    crown.extend(left);
    let mut out = vec![(crown, true)];
    if detail > 0 { out.push((vec![(-rt, 0.0), (-rt, zt)], false)); out.push((vec![(rt, 0.0), (rt, zt)], false)); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meshes_have_matching_buffers() {
        for s in crate::season::species() {
            let (t, c) = plant_meshes(&s, 1);
            let c = crate::tree::baked(&c);
            for m in [t, c] {
                assert_eq!(m.pos.len(), m.nrm.len());
                assert_eq!(m.pos.len() / 3, m.sway.len());
                assert!(m.idx.iter().all(|&i| (i as usize) < m.sway.len()), "{}", s.name);
            }
        }
    }
    #[test]
    fn lod_reduces_triangles() {
        let s = &crate::season::species()[0];
        assert!(crate::tree::baked(&plant_meshes(s, 0).1).idx.len() > crate::tree::baked(&plant_meshes(s, 2).1).idx.len());
    }
    #[test]
    fn flare_swells_at_the_foot() {
        let m = root_flare(0.15, 0.5, 7, 1);
        let r = |k: usize| ((m.pos[3 * k] as f64).powi(2) + (m.pos[3 * k + 1] as f64).powi(2)).sqrt();
        let top = (0..m.sway.len()).filter(|&k| m.pos[3 * k + 2] > 0.49).map(r).fold(0.0, f64::max);
        let foot = (0..m.sway.len()).filter(|&k| m.pos[3 * k + 2] < 0.01).map(r).fold(0.0, f64::max);
        assert!((top - 0.15).abs() < 1e-3 && foot > 0.15 * 2.0, "{top} {foot}");
        assert_eq!(beam((0.0, 0.0), (1.0, 0.0), 0.0, &kerb_profile(0.08)).idx.len(), 36);
    }
    #[test]
    fn symbols_per_detail() {
        assert_eq!(plan_symbol(3.0, 0).len(), 1);
        assert_eq!(plan_symbol(3.0, 1).len(), 3);
        assert_eq!(plan_symbol(3.0, 2).len(), 2);
    }
}
