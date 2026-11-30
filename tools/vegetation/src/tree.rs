// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Procedural trees: branching skeleton per habit, pipe-model bark tubes, crossed leaf cards.

use crate::season::Species;
use crate::shape::Mesh;
use std::f64::consts::{PI, TAU};

type V = [f64; 3];
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub(a: V, b: V) -> V { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn mul(a: V, k: f64) -> V { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: V) -> V { let l = dot(a, a).sqrt().max(1e-12); mul(a, 1.0 / l) }
fn lerp(a: V, b: V, t: f64) -> V { add(a, mul(sub(b, a), t)) }
fn d2(a: V, b: V) -> f64 { let d = sub(a, b); dot(d, d) }

/// Seeded mulberry32 in [0,1) (the mockup's `rng`).
struct Rng(u32);
impl Rng {
    fn new(seed: u32) -> Self { Rng(seed) }
    fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
    fn c(&mut self) -> f64 { self.f() - 0.5 }
}

/// A leaf card: centre, optional long axis (None = random crossed cluster), length, width.
struct Card { p: V, dir: Option<V>, len: f64, wid: f64 }

struct Build { bark: Mesh, cards: Vec<Card>, sides: [u32; 3], r_tip: f64, r_root: f64, ph: f64 }

fn empty() -> Mesh { Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] } }

impl Build {
    /// Sway from radius: 0 at the trunk, 1 at the thinnest twigs.
    fn sway(&self, r: f64) -> f32 {
        let (a, b) = (self.r_tip.max(1e-4), self.r_root.max(self.r_tip * 1.01));
        (1.0 - ((r.max(a) / a).ln() / (b / a).ln())).clamp(0.0, 1.0) as f32
    }
    /// Swept tube along polyline `p` with radii `r`, parallel-transport frames.
    fn tube(&mut self, p: &[V], r: &[f64]) {
        if p.len() < 2 { return; }
        let n = if r[0] > 0.12 { self.sides[0] } else if r[0] > 0.04 { self.sides[1] } else { self.sides[2] };
        let base = self.bark.sway.len() as u32;
        let t0 = norm(sub(p[1], p[0]));
        let mut u = norm(cross(t0, if t0[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
        let mut len = 0.0;
        for k in 0..p.len() {
            let t = if k == 0 { t0 } else if k + 1 == p.len() { norm(sub(p[k], p[k - 1])) } else { norm(sub(p[k + 1], p[k - 1])) };
            if k > 0 { len += d2(p[k], p[k - 1]).sqrt(); }
            u = norm(sub(u, mul(t, dot(u, t))));
            let v = cross(t, u);
            let sw = self.sway(r[k]);
            for i in 0..=n {
                let a = TAU * i as f64 / n as f64;
                let rr = r[k] * (1.0 + 0.06 * (3.0 * a + self.ph).sin() + 0.035 * (5.0 * a + 2.0 * self.ph).sin());
                let d = add(mul(u, a.cos()), mul(v, a.sin()));
                let q = add(p[k], mul(d, rr));
                self.bark.pos.extend(q.map(|x| x as f32));
                self.bark.nrm.extend(d.map(|x| x as f32));
                self.bark.uv.extend([i as f32 / n as f32 * (r[k] * 8.0).round().max(1.0) as f32, (len / 1.2) as f32]);
                self.bark.sway.push(sw);
            }
        }
        for k in 0..p.len() as u32 - 1 {
            for i in 0..n {
                let a0 = base + k * (n + 1) + i;
                let a1 = a0 + n + 1;
                self.bark.idx.extend([a0, a0 + 1, a1, a0 + 1, a1 + 1, a1]);
            }
        }
    }
}

/// Crown envelope of a broadleaf species (the mockup's ENV table, by name).
fn envelope(s: &Species) -> &'static str {
    let n = s.name.to_lowercase();
    const T: [(&str, &str); 25] = [
        ("oak", "dome"), ("plane", "dome"), ("walnut", "dome"), ("chestnut", "dome"), ("carob", "dome"),
        ("beech", "ovoid"), ("lime", "ovoid"), ("hornbeam", "ovoid"), ("maple", "ovoid"), ("ash", "ovoid"), ("persimmon", "ovoid"),
        ("magnolia", "ovoid"), ("orange", "ovoid"), ("mandarin", "ovoid"), ("lemon", "ovoid"), ("strawberry", "ovoid"),
        ("birch", "cone"), ("pear", "cone"), ("ginkgo", "cone"), ("poplar", "column"), ("willow", "weeping"),
        ("jacaranda", "umbrella"), ("olive", "irregular"), ("fig", "irregular"), ("pomegranate", "irregular"),
    ];
    for k in ["cherry", "apple", "peach", "apricot", "plum"] { if n.contains(k) { return "vase"; } }
    if let Some((_, e)) = T.iter().find(|(k, _)| n.contains(k)) { return e; }
    match s.habit.as_str() { "umbrella" => "umbrella", "columnar" => "column", "weeping" => "weeping", _ => "ovoid" }
}

/// Single leaf length in metres (the mockup's LEAFLEN, by name).
fn leaf_len(s: &Species) -> f64 {
    let n = s.name.to_lowercase();
    const T: [(&str, f64); 39] = [
        ("cherry laurel", 0.15), ("privet", 0.05), ("box hedge", 0.02), ("holm oak", 0.05), ("cork oak", 0.05), ("oak", 0.10),
        ("beech", 0.08), ("birch", 0.05), ("lime", 0.06), ("plane", 0.18), ("red maple", 0.09), ("maple", 0.07), ("chestnut", 0.20),
        ("ash", 0.30), ("poplar", 0.07), ("willow", 0.10), ("cherry", 0.10), ("ginkgo", 0.06), ("walnut", 0.35), ("fig", 0.20),
        ("hornbeam", 0.08), ("jacaranda", 0.30), ("orange", 0.10), ("mandarin", 0.07), ("apple", 0.08), ("pear", 0.07), ("plum", 0.07),
        ("apricot", 0.08), ("peach", 0.12), ("persimmon", 0.14), ("pomegranate", 0.06), ("olive", 0.06), ("carob", 0.15),
        ("lemon", 0.10), ("magnolia", 0.20), ("strawberry", 0.08), ("larch", 0.03), ("cedar", 0.03), ("yew", 0.025),
    ];
    T.iter().find(|(k, _)| n.contains(k)).map_or(0.08, |t| t.1)
}

/// The mockup's leaf-texture shape for a species leaf description.
fn js_shape(leaf: &str) -> &'static str {
    match leaf.split(' ').next().unwrap_or("") {
        "lobed" => "lobed", "cordate" => "heart", "palmate" => "palmate", "lanceolate" => "narrow", "fan" => "fan",
        "orbicular" => "round", "compound" => "compound", "needle" => "needle", "scale" => "scale", "linear" => "blade",
        "pinnate" => "frond", "broad" => "broad", "succulent" => "thick", _ => "oval",
    }
}

/// Card side / leaf length (the mockup's cardRatio).
fn card_ratio(shape: &str) -> f64 { match shape { "palmate" => 0.234, "compound" => 0.29, _ => 0.18 } }

type P2 = [f64; 2];
fn quad(out: &mut Vec<P2>, p0: P2, c: P2, p1: P2) {
    for i in 1..=12 { let t = i as f64 / 12.0; let u = 1.0 - t; out.push([u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p1[0], u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p1[1]]); }
}
fn cubic(out: &mut Vec<P2>, p0: P2, a: P2, b: P2, p1: P2) {
    for i in 1..=12 {
        let t = i as f64 / 12.0; let u = 1.0 - t;
        let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        out.push([k[0] * p0[0] + k[1] * a[0] + k[2] * b[0] + k[3] * p1[0], k[0] * p0[1] + k[1] * a[1] + k[2] * b[1] + k[3] * p1[1]]);
    }
}
fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64, n: usize, serr: f64) -> Vec<P2> {
    (0..n).map(|a| { let t = a as f64 / n as f64 * TAU; let rr = 1.0 + serr * if a % 2 == 1 { 1.0 } else { -1.0 }; [cx + t.cos() * rx * rr, cy + t.sin() * ry * rr] }).collect()
}

/// Outline polygons of one leaf as `leafPath` draws it (canvas axes: base at 0, tip at (0,-1)), plus the ray centre.
fn leaf_path(shape: &str) -> (Vec<Vec<P2>>, P2) {
    let lanceo = |k: f64| { let mut v = vec![[0.0, 0.0]]; quad(&mut v, [0.0, 0.0], [k, -0.45], [0.0, -1.0]); quad(&mut v, [0.0, -1.0], [-k, -0.45], [0.0, 0.0]); v };
    match shape {
        "lobed" => {
            let mut v = vec![ellipse(0.0, -0.5, 0.16, 0.5, 24, 0.0)];
            for (t, r) in [(0.3, 0.13), (0.5, 0.15), (0.7, 0.13), (0.86, 0.09)] { for sd in [-1.0, 1.0] { v.push(ellipse(sd * 0.12, -t, r, r, 16, 0.0)); } }
            (v, [0.0, -0.5])
        }
        "palmate" => {
            let v = (-2..=2).map(|i| {
                let (c, s) = ((i as f64 * 0.55).cos(), (i as f64 * 0.55).sin());
                let tip = -(1.0 - (i as f64).abs() * 0.15);
                let mut p = vec![[0.0, 0.0]];
                quad(&mut p, [0.0, 0.0], [0.2, -0.45], [0.0, tip]); quad(&mut p, [0.0, tip], [-0.2, -0.45], [0.0, 0.0]);
                p.into_iter().map(|q| [q[0] * c - q[1] * s, q[0] * s + q[1] * c]).collect()
            }).collect();
            (v, [0.0, -0.08])
        }
        "heart" => {
            let mut v = vec![[0.0, -1.0]];
            cubic(&mut v, [0.0, -1.0], [0.55, -0.7], [0.55, -0.05], [0.0, -0.12]); cubic(&mut v, [0.0, -0.12], [-0.55, -0.05], [-0.55, -0.7], [0.0, -1.0]);
            (vec![v], [0.0, -0.45])
        }
        "round" => (vec![ellipse(0.0, -0.45, 0.36, 0.45, 24, 0.0)], [0.0, -0.45]),
        "narrow" => (vec![lanceo(0.13)], [0.0, -0.5]),
        "fanleaf" => { let mut v = vec![[0.0, 0.0], [0.5, -0.8]]; quad(&mut v, [0.5, -0.8], [0.0, -1.05], [-0.5, -0.8]); (vec![v], [0.0, -0.55]) }
        _ => (vec![lanceo(0.32)], [0.0, -0.45]),
    }
}

/// Star outline of the union of polygons seen from `c`: `n` rays, farthest edge hit on each.
fn star(polys: &[Vec<P2>], c: P2, n: usize) -> Vec<P2> {
    (0..n).map(|i| {
        let a = i as f64 / n as f64 * TAU - PI / 2.0;
        let d = [a.cos(), a.sin()];
        let mut best = 0.0f64;
        for p in polys {
            for k in 0..p.len() {
                let (e0, e1) = (p[k], p[(k + 1) % p.len()]);
                let e = [e1[0] - e0[0], e1[1] - e0[1]];
                let den = d[0] * e[1] - d[1] * e[0];
                if den.abs() < 1e-12 { continue; }
                let w = [e0[0] - c[0], e0[1] - c[1]];
                let t = (w[0] * e[1] - w[1] * e[0]) / den;
                let u = (w[0] * d[1] - w[1] * d[0]) / den;
                if t > 0.0 && (0.0..=1.0).contains(&u) { best = best.max(t); }
            }
        }
        [c[0] + d[0] * best, c[1] + d[1] * best]
    }).collect()
}

/// A flat leaf-card template: vertices in card space (x right, y up, both in -0.5..0.5) and triangles.
#[derive(Default)]
struct Tpl { v: Vec<P2>, i: Vec<u32> }
impl Tpl {
    /// Canvas point (0..1, y down) to card space.
    fn push(&mut self, p: P2) -> u32 { self.v.push([p[0] - 0.5, 0.5 - p[1]]); self.v.len() as u32 - 1 }
    fn fan(&mut self, c: P2, ring: &[P2]) {
        let o = self.push(c);
        let b = self.v.len() as u32;
        for &p in ring { self.push(p); }
        let n = ring.len() as u32;
        for k in 0..n { self.i.extend([o, b + k, b + (k + 1) % n]); }
    }
    fn tri(&mut self, a: P2, b: P2, c: P2) { let x = self.push(a); let y = self.push(b); let z = self.push(c); self.i.extend([x, y, z]); }
    /// Stroke a segment of width `w` as a quad.
    fn line(&mut self, a: P2, b: P2, w: f64) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-9);
        let (nx, ny) = (-dy / l * w * 0.5, dx / l * w * 0.5);
        let k = self.push([a[0] + nx, a[1] + ny]); self.push([a[0] - nx, a[1] - ny]); self.push([b[0] - nx, b[1] - ny]); self.push([b[0] + nx, b[1] + ny]);
        self.i.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    /// One leaf at canvas (x,y), turned by `ang`, length `l`, outline cut with `rays` rays.
    fn leaf(&mut self, x: f64, y: f64, ang: f64, l: f64, sh: &str, rays: usize) {
        let (c, s) = (ang.cos(), ang.sin());
        let tf = |q: P2| [x + (q[0] * c - q[1] * s) * l, y + (q[0] * s + q[1] * c) * l];
        if sh == "compound" {
            self.line(tf([0.0, 0.0]), tf([0.0, -1.0]), 1.2 / 256.0);
            for k in 0..7 {
                let (t, sd) = if k < 6 { (0.18 + (k / 2) as f64 * 0.28, if k % 2 == 1 { 1.0 } else { -1.0 }) } else { (0.96, 0.0) };
                let ring: Vec<P2> = ellipse(sd * 0.2, -t, 0.11, 0.16, rays.max(6) & !1, 0.12).into_iter().map(tf).collect();
                self.fan(tf([sd * 0.2, -t]), &ring);
            }
            return;
        }
        let (polys, cen) = leaf_path(sh);
        let ring: Vec<P2> = star(&polys, cen, rays).into_iter().map(tf).collect();
        self.fan(tf(cen), &ring);
    }
}

/// The leaf card as `leafTexture` paints quadrant `q`, cut into geometry. `lod` thins outlines and strokes.
fn card_tpl(shape: &str, q: u32, lod: u8) -> Tpl {
    let mut r = Rng::new(shape.len() as u32 * 97 + 3 + q * 131);
    let mut g = Tpl::default();
    let rays = [12, 8, 5][lod as usize];
    let px = 1.0 / 256.0;
    if lod == 2 && !matches!(shape, "frond" | "fan" | "needle" | "scale" | "blade") {
        // Coarsest: one leaf filling the card.
        let sh = if shape == "broad" { "narrow" } else { shape };
        g.leaf(0.5, 0.99, 0.0, 0.95, sh, rays);
        return g;
    }
    match shape {
        "needle" | "scale" => {
            let per = if shape == "needle" { 44 } else { 26 };
            let step = [1, 2, 4][lod as usize];
            for t in 0..5 {
                let a = -PI / 2.0 + (t as f64 - 2.0) * 0.35;
                let (x0, y0) = (0.5, 1.0);
                let (x1, y1) = (x0 + a.cos() * 0.6, y0 + a.sin() * 0.95);
                g.line([x0, y0], [x1, y1], 1.4 * px * step as f64);
                for k in 0..per {
                    let u = k as f64 / 44.0;
                    let (x, y) = (x0 + (x1 - x0) * u, y0 + (y1 - y0) * u);
                    r.f();
                    if shape == "needle" {
                        let aa = a + if k % 2 == 1 { 1.0 } else { -1.0 } * (0.5 + r.f() * 0.4);
                        if k % step == 0 { g.line([x, y], [x + aa.cos() * 0.11, y + aa.sin() * 0.11], 1.1 * px * step as f64); }
                    } else {
                        let ox = r.c() * 14.0 * px;
                        if k % step == 0 {
                            let (ca, sa) = (a.cos(), a.sin());
                            let (rx, ry) = (9.0 * px, 14.0 * px);
                            let e: Vec<P2> = (0..4).map(|j| { let th = j as f64 * PI / 2.0; let (ex, ey) = (th.cos() * rx, th.sin() * ry); [x + ox + ex * ca - ey * sa, y + ex * sa + ey * ca] }).collect();
                            g.fan([x + ox, y], &e);
                        }
                    }
                }
            }
        }
        "frond" => {
            g.line([0.5, 1.0], [0.5, 0.0], 3.0 * px);
            let step = [1, 2, 3][lod as usize];
            for k in 0..26 {
                let y = 1.0 - k as f64 / 26.0;
                let len = 0.45 * (0.6 + 0.4 * (k as f64 / 26.0 * PI).sin());
                for sd in [-1.0, 1.0] {
                    r.f();
                    let tip = [0.5 + sd * len, y + (12.0 + r.f() * 8.0) * px];
                    if k % step == 0 { g.tri([0.5, y - 2.0 * px], [0.5, y + 2.0 * px], tip); }
                }
            }
        }
        "fan" => {
            let step = [1, 2, 3][lod as usize];
            for k in 0..34 {
                let a = -PI * 0.95 + k as f64 / 33.0 * PI * 0.9;
                r.f();
                if k % step != 0 { continue; }
                let (b, e) = ([0.5, 0.95], [0.5 + a.cos() * 0.48, 0.95 + a.sin() * 0.9]);
                let w = 6.0 * px * step as f64;
                let (nx, ny) = (-a.sin() * w * 0.5, a.cos() * w * 0.5);
                g.tri(b, [e[0] + nx, e[1] + ny], [e[0] - nx, e[1] - ny]);
            }
        }
        "broad" => {
            // The narrow outline widened 3.2x, rooted at the card's bottom centre.
            let (polys, cen) = leaf_path("narrow");
            let ring: Vec<P2> = star(&polys, cen, rays * 2).into_iter().map(|p| [0.5 + p[0] * 3.2, 1.0 + p[1]]).collect();
            g.fan([0.5, 1.0 + cen[1]], &ring);
        }
        "blade" => {
            let n = [6, 3, 2][lod as usize];
            for k in 0..5 {
                r.f();
                let x = 0.3 + k as f64 * 0.1;
                let (c1, tip, c2) = (x + r.c() * 40.0 * px, x + r.c() * 60.0 * px, x + r.c() * 20.0 * px);
                let mut left = vec![]; quad(&mut left, [x - 6.0 * px, 1.0], [c1, 0.4], [tip, 0.0]);
                let mut right = vec![]; quad(&mut right, [tip, 0.0], [c2, 0.4], [x + 6.0 * px, 1.0]);
                let (l, rr): (Vec<P2>, Vec<P2>) = (left.into_iter().step_by(12 / n).collect(), right.into_iter().step_by(12 / n).collect());
                // Strip between the two sides, base to tip.
                let b0 = g.push([x - 6.0 * px, 1.0]); g.push([x + 6.0 * px, 1.0]);
                let m = l.len().min(rr.len());
                let mut prev = (b0, b0 + 1);
                for j in 0..m {
                    let a = g.push(l[j]); let c = g.push(rr[m - 1 - j]);
                    g.i.extend([prev.0, prev.1, c, prev.0, c, a]);
                    prev = (a, c);
                }
            }
        }
        "thick" => {
            let mut v = vec![[0.28, 1.0]];
            quad(&mut v, [0.28, 1.0], [0.3, 0.3], [0.5, 0.0]); quad(&mut v, [0.5, 0.0], [0.7, 0.3], [0.72, 1.0]);
            let v: Vec<P2> = v.into_iter().step_by([1, 2, 4][lod as usize]).collect();
            g.fan([0.5, 0.6], &v);
        }
        _ => {
            // A thin curved shoot, leaves alternating along it.
            let sh = shape;
            let bend = r.c() * 0.5;
            let pts: Vec<P2> = (0..=12).map(|k| { let u = k as f64 / 12.0; [0.5 + (u * 1.6).sin() * 0.18 * bend * 2.0 + u * u * 0.08 * bend.signum(), 0.98 - u * 0.9] }).collect();
            for k in 0..12 { g.line(pts[k], pts[k + 1], (1.6 * (1.0 - k as f64 / 13.0) + 0.3) * px); }
            let nl = if matches!(shape, "palmate" | "compound") { 7 } else { 13 };
            let mul = match shape { "palmate" => 1.3, "compound" => 1.6, _ => 1.0 };
            for k in 0..nl {
                let u = 0.12 + k as f64 / nl as f64 * 0.86;
                let i = ((u * 12.0) as usize).min(11);
                let (pa, pb) = (pts[i], pts[i + 1]);
                let dir = (pb[1] - pa[1]).atan2(pb[0] - pa[0]);
                let side = if k % 2 == 1 { 1.0 } else { -1.0 };
                let ang = dir + PI / 2.0 + side * (0.55 + r.f() * 0.45);
                let l = (0.15 + r.f() * 0.06) * (1.0 - u * 0.25) * mul;
                g.leaf(pa[0], pa[1], ang, l, sh, rays);
            }
        }
    }
    g
}

/// Clipped hedge: upright stems, leaves mostly on the outer shell and the top (x along, y across).
fn hedge(b: &mut Build, rng: &mut Rng, h: f64, lh: f64, ls: f64) {
    b.r_tip = 0.015;
    b.r_root = 0.03;
    let wd = (0.25 + h * 0.15).min(0.6);
    for i in 0..(lh * 3.0).ceil() as usize {
        let x = -lh + i as f64 / 3.0 * 2.0;
        let top = [x + rng.c() * 0.2, rng.c() * 0.2, h * 0.7];
        b.tube(&[[x, 0.0, 0.0], top], &[0.03, 0.015]);
    }
    let lsj = ls / 2.1;
    let n = (lh * 2.0 * h * wd * 260.0 * (0.18 / lsj).powf(1.6)).ceil();
    let card = |b: &mut Build, p: V, r: &mut Rng| b.cards.push(Card { p, dir: None, len: ls * (0.85 + r.f() * 0.3), wid: 0.0 });
    for _ in 0..(n as usize).min(4500) {
        let (x, z, y) = (rng.c() * 2.0 * lh, 0.1 + rng.f() * (h - 0.1), rng.c() * 2.0 * wd);
        let shell = rng.f() < 0.75;
        let yy = if shell { y.signum() * wd * (0.85 + rng.f() * 0.25) } else { y };
        card(b, [if shell { x } else { x * 0.9 }, yy, z], rng);
    }
    for _ in 0..(1500.0f64.min(n * 0.3)) as usize {
        let p = [rng.c() * 2.0 * lh, rng.c() * 2.0 * wd, h * (0.95 + rng.f() * 0.08)];
        card(b, p, rng);
    }
}

struct Node { p: V, par: i32, kids: Vec<usize>, r: f64 }

/// Broadleaf: space colonisation in the crown envelope, pipe-model radii, leaf clusters on twigs.
fn broadleaf(b: &mut Build, s: &Species, rng: &mut Rng, h: f64, w: f64, lod: u8, ls: f64) {
    let sh = envelope(s);
    let ph = b.ph;
    let vn3 = |x: f64, y: f64, z: f64| 0.5 + 0.5 * (x * 1.7 + ph).sin() * (y * 1.3 + ph * 2.0).sin() * (z * 1.9 + ph * 3.0).sin();
    let cbk = match sh { "dome" => 0.28, "cone" => 0.18, "column" => 0.08, "umbrella" => 0.55, "irregular" => 0.25, _ => 0.3 };
    let cb = h * cbk * (0.9 + rng.f() * 0.2);
    let in_env = |x: f64, y: f64, z: f64| -> bool {
        let yn = (z - cb) / (h - cb);
        let r = x.hypot(y) / w;
        if !(0.0..=1.0).contains(&yn) { return false; }
        match sh {
            "dome" => r * r + ((yn - 0.42) / 0.6).powi(2) < 1.0 && yn > 0.05,
            "ovoid" => (r / 0.95).powi(2) + ((yn - 0.45) / 0.55).powi(2) < 1.0,
            "cone" => r < 0.15 + 0.95 * (1.0 - yn).powf(0.9) * (yn * 4.0).min(1.0),
            "column" => r < 0.9 * (PI * (yn * 1.05).min(1.0)).sin() * 0.85 + 0.05,
            "weeping" => r * r + ((yn - 0.5) / 0.55).powi(2) < 1.0 && !(r < 0.35 && yn < 0.5),
            "vase" => r < 0.25 + 0.8 * yn.powf(0.65) && r * r + ((yn - 0.55) / 0.55).powi(2) < 1.15 && yn > 0.08,
            "umbrella" => r * r + ((yn - 0.5) / 0.5).powi(2) < 1.0 && yn > 0.25,
            _ => r * r + ((yn - 0.45) / 0.6).powi(2) < 1.0 && vn3(x * 0.6, z * 0.6, y * 0.6) > 0.38,
        }
    };
    let lodk = [1.0, 0.5, 0.25][lod.min(2) as usize];
    let np = ((240.0 + w * h * 3.0) * lodk).round() as usize;
    let mut pts = vec![];
    let mut guard = 0;
    while pts.len() < np && guard < np * 40 {
        guard += 1;
        let (x, y, z) = (rng.c() * 2.0 * w, rng.c() * 2.0 * w, cb + rng.f() * (h - cb));
        if in_env(x, y, z) { pts.push([x, y, z]); }
    }
    let dd = (h / if sh == "column" { 55.0 } else { 34.0 }).max(0.15) / lodk.sqrt();
    let (di, dk) = (h * 0.55, dd * 1.7);
    let lj = if sh == "irregular" { 0.5 } else { 0.12 };
    let lean = norm([rng.c() * lj, rng.c() * lj, 1.0]);
    let mut nodes = vec![Node { p: [0.0, 0.0, -0.15], par: -1, kids: vec![], r: 0.0 }];
    let push = |nodes: &mut Vec<Node>, p: V, par: usize| { nodes.push(Node { p, par: par as i32, kids: vec![], r: 0.0 }); let i = nodes.len() - 1; nodes[par].kids.push(i); i };
    let scaf: Option<(usize, f64)> = match sh { "dome" => Some((4, 1.15)), "ovoid" => Some((3, 0.6)), "umbrella" => Some((4, 0.9)), "weeping" => Some((3, 0.7)), "vase" => Some((4, 0.5)), "irregular" => Some((3, 0.9)), _ => None };
    let stop = if scaf.is_some() { cb * 0.8 } else { cb };
    let mut q = [0.0, 0.0, -0.15];
    while q[2] < stop { let nq = add(q, mul(lean, dd)); let l = nodes.len() - 1; push(&mut nodes, nq, l); q = nq; }
    if let Some((ns, sp)) = scaf {
        let top = nodes.len() - 1;
        for k in 0..ns {
            let t = k as f64 / ns as f64 * TAU + rng.f() * 0.8;
            let mut d = norm([t.cos() * sp, t.sin() * sp, 1.0]);
            let mut pi = top;
            for _ in 0..4 { d[2] += 0.05; d = norm(d); let np = add(nodes[pi].p, mul(d, dd)); pi = push(&mut nodes, np, pi); }
        }
    }
    let trop = [0.0, 0.0, match sh { "weeping" => -0.35, "column" | "cone" => 0.35, "vase" => 0.25, "umbrella" => 0.05, _ => 0.08 }];
    for _ in 0..90 {
        if pts.is_empty() { break; }
        let mut acc: Vec<(usize, V)> = vec![];
        let mut i = pts.len();
        while i > 0 {
            i -= 1;
            let (mut best, mut bd) = (usize::MAX, di * di);
            for (n, nd) in nodes.iter().enumerate() { let e = d2(nd.p, pts[i]); if e < bd { bd = e; best = n; } }
            if best == usize::MAX { continue; }
            if bd < dk * dk { pts.swap_remove(i); continue; }
            let v = norm(sub(pts[i], nodes[best].p));
            match acc.iter_mut().find(|a| a.0 == best) { Some(a) => a.1 = add(a.1, v), None => acc.push((best, v)) }
        }
        if acc.is_empty() { break; }
        acc.sort_by_key(|a| a.0);
        for (n, v) in acc { let d = norm(add(norm(v), trop)); let np = add(nodes[n].p, mul(d, dd)); push(&mut nodes, np, n); }
    }
    // unreached points: short twig from the nearest node
    for p in pts {
        let (mut best, mut bd) = (0, f64::MAX);
        for (n, nd) in nodes.iter().enumerate() { let e = d2(nd.p, p); if e < bd { bd = e; best = n; } }
        let steps = ((bd.sqrt() / dd).ceil() as usize).clamp(1, 6);
        let (a0, mut pi) = (nodes[best].p, best);
        for k in 1..=steps { pi = push(&mut nodes, lerp(a0, p, k as f64 / steps as f64), pi); }
    }
    // pipe model radii (tips thin), trunk flare
    let r_tip = (h * 0.0011).max(0.006);
    for i in (0..nodes.len()).rev() {
        nodes[i].r = if nodes[i].kids.is_empty() { r_tip } else { nodes[i].kids.iter().map(|&k| nodes[k].r.powf(2.3)).sum::<f64>().powf(1.0 / 2.3) };
    }
    let rs = (h * 0.028).max(0.08) / nodes[0].r.max(0.01);
    for n in nodes.iter_mut() { n.r = (n.r * (rs * 1.3).min(1.0)).max(0.005); }
    nodes[0].r *= 1.35;
    b.r_tip = r_tip;
    b.r_root = nodes[0].r;
    // chains -> tubes; thickest child continues; coarse LODs skip thin twigs
    let rmin = [0.0, r_tip * 1.8, h * 0.004][lod.min(2) as usize];
    let mut stack = vec![0usize];
    while let Some(start) = stack.pop() {
        let (mut p, mut r) = (vec![], vec![]);
        let mut i = start;
        if nodes[i].par >= 0 { p.push(nodes[nodes[i].par as usize].p); r.push(nodes[i].r * 1.05); }
        loop {
            p.push(nodes[i].p); r.push(nodes[i].r);
            if nodes[i].kids.is_empty() { break; }
            let mut ks = nodes[i].kids.clone();
            ks.sort_by(|a, c| nodes[*c].r.total_cmp(&nodes[*a].r));
            for &k in &ks[1..] { if nodes[k].r > rmin { stack.push(k); } }
            if nodes[ks[0]].r <= rmin && p.len() > 1 { break; }
            i = ks[0];
        }
        b.tube(&p, &r);
    }
    // leaf clusters at twigs, hanging strands for weeping
    let lc = if sh == "weeping" { 8 } else { 16 };
    let lr = match sh { "column" => 7.0, "cone" => 4.0, _ => 2.2 };
    for n in &nodes {
        if n.r > r_tip * lr || n.p[2] < cb * 0.9 { continue; }
        let tip = n.kids.is_empty();
        let m = if tip { lc } else { (lc as f64 * 0.4).ceil() as usize };
        for _ in 0..m {
            let o = mul([rng.c(), rng.c(), rng.c() * 0.8], dd * 2.2);
            b.cards.push(Card { p: add(n.p, o), dir: None, len: ls * (0.85 + rng.f() * 0.3), wid: 0.0 });
        }
        if tip && (sh == "weeping" || s.habit == "weeping") {
            let mut wp = n.p;
            let len = if sh == "weeping" { 5 + (rng.f() * 6.0) as usize } else { 4 + (rng.f() * 4.0) as usize };
            for _ in 0..len {
                wp = add(wp, [rng.c() * 0.08, rng.c() * 0.08, -dd * 0.9]);
                for _ in 0..4 { b.cards.push(Card { p: add(wp, mul([rng.c(), rng.c(), rng.c() * 0.5], 0.3)), dir: None, len: ls, wid: 0.0 }); }
            }
        }
    }
}

/// Conifers: tapered leader and whorls of drooping branches; narrow habit = needle column.
fn conifer(b: &mut Build, s: &Species, rng: &mut Rng, h: f64, ra: f64, ls: f64) {
    let r0 = (h * 0.022).max(0.08);
    b.r_tip = 0.006;
    b.r_root = r0 * 1.6;
    let hb = s.habit.as_str();
    if hb == "narrow" {
        b.tube(&[[0.0; 3], [0.0, 0.0, h * 0.5], [0.0, 0.0, h * 0.97]], &[r0 * 1.4, r0 * 0.7, 0.02]);
        for _ in 0..900 {
            let z = h * (0.05 + 0.93 * rng.f().powf(0.85));
            let t = z / h;
            let prof = ((t * 1.2 + 0.08).min(1.0) * PI * 0.95).sin() * ra * if t < 0.15 { t / 0.15 } else { 1.0 };
            let (a, r) = (rng.f() * TAU, prof * rng.f().sqrt());
            b.cards.push(Card { p: [a.cos() * r, a.sin() * r, z], dir: None, len: ls, wid: 0.0 });
        }
        return;
    }
    let umb = hb == "umbrella";
    let base = if umb { 0.62 } else if hb == "layered" { 0.18 } else { 0.12 };
    let th = h * if umb { 0.85 } else { 0.98 };
    let mut lp = vec![[0.0; 3]];
    let j = if umb { 0.3 } else { 0.05 };
    for k in 1..=5 { lp.push([rng.c() * j, rng.c() * j, th * k as f64 / 5.0]); }
    b.tube(&lp, &[r0 * 1.5, r0 * 1.15, r0 * 0.9, r0 * 0.6, r0 * 0.32, 0.02]);
    let whorls = if umb { 7 } else if hb == "layered" { 9 } else { 22 };
    for w in 0..whorls {
        let tt = w as f64 / whorls as f64;
        let z = h * (base + if umb { 0.28 } else { 0.82 } * tt);
        let l = if umb { ra * (0.55 + 0.45 * (tt * PI).sin()) + 0.5 } else if hb == "layered" { ra * (1.0 - tt * 0.75) * (0.8 + rng.f() * 0.4) } else { ra * (1.0 - tt) * (0.9 + rng.f() * 0.2) + 0.25 };
        let nb = if hb == "layered" { 7 } else { 6 };
        for k in 0..nb {
            let t = k as f64 / nb as f64 * TAU + w as f64 * 0.7 + rng.f() * 0.5;
            let droop = match hb { "conical" => -0.28, "layered" => 0.02, _ => 0.25 };
            let d = norm([t.cos(), t.sin(), droop]);
            let a = [0.0, 0.0, z];
            let e = add(a, mul(d, l));
            let rb = (r0 * 0.22 * (1.0 - tt) + 0.012).min(0.05);
            let m1 = add(lerp(a, e, 0.55), [0.0, 0.0, l * 0.04]);
            let tip = add(e, [0.0, 0.0, match hb { "conical" => -l * 0.12, "layered" => -l * 0.03, _ => 0.0 }]);
            b.tube(&[a, m1, tip], &[rb * 1.15, rb * 0.6, 0.006]);
            let n = (l * match hb { "layered" => 9.0, "umbrella" => 12.0, _ => 6.0 }).ceil() as usize;
            for _ in 0..n {
                let u = 0.2 + rng.f() * 0.8;
                let o = mul([rng.c() * 0.8, rng.c() * 0.8, (rng.f() - 0.3) * if hb == "layered" { 0.25 } else { 0.5 }], (l * 0.35).max(0.4));
                b.cards.push(Card { p: add(lerp(a, e, u), o), dir: None, len: ls, wid: 0.0 });
            }
        }
    }
}

/// Palms: bending trunk with a crown of pinnate fronds (rachis + leaflet cards) or fan cards.
fn palm(b: &mut Build, s: &Species, rng: &mut Rng, h: f64, ra: f64) {
    let hb = s.habit.as_str();
    b.r_tip = 0.006;
    b.r_root = 0.45;
    if hb == "banana" {
        for _ in 0..3 {
            let o = [rng.c() * 0.6, rng.c() * 0.6, 0.0];
            let hh = h * (0.45 + rng.f() * 0.2);
            b.tube(&[o, add(o, [0.0, 0.0, hh])], &[0.1, 0.07]);
            for f in 0..6 {
                let a = f as f64 / 6.0 * TAU + rng.f();
                let d = [a.cos() * 0.7, a.sin() * 0.7, 0.6 + rng.f() * 0.3];
                let c = add(add(o, [0.0, 0.0, hh * 0.9]), mul(norm(d), h * 0.25));
                b.cards.push(Card { p: c, dir: Some(d), len: h * 0.5, wid: 0.55 });
            }
        }
        return;
    }
    let clumps = if hb == "fanclump" { 4 } else { 1 };
    for _ in 0..clumps {
        let o = if clumps > 1 { [rng.c() * 0.8, rng.c() * 0.8, 0.0] } else { [0.0; 3] };
        let hh = if clumps > 1 { h * (0.3 + rng.f() * 0.4) } else { h * 0.9 };
        let mut bend = norm([rng.c() * 0.12, rng.c() * 0.12, 1.0]);
        let r0 = if hb == "fan" { 0.32 } else { 0.28 };
        let (mut tp, mut tr, mut q) = (vec![o], vec![r0 * 1.25], o);
        for k in 0..8 { q = add(q, mul(bend, hh / 8.0)); tp.push(q); tr.push(r0 * (1.0 - (k + 1) as f64 * 0.045)); bend[2] += 0.02; bend = norm(bend); }
        b.tube(&tp, &tr);
        let nf = match hb { "pinnate" => 48, "fan" => 30, _ => 14 };
        for f in 0..nf {
            let a = f as f64 * 2.399 + rng.f() * 0.3;
            let el = if hb == "pinnate" { if f < 2 { -0.35 - rng.f() * 0.2 } else { 0.05 + rng.f() * 0.85 } } else { rng.f() * 1.2 - 0.2 };
            let d = [a.cos() * el.cos(), a.sin() * el.cos(), el.sin()];
            if hb == "pinnate" {
                let old = f < 2;
                let l = ra * (0.85 + rng.f() * 0.3) * if old { 0.9 } else { 1.0 };
                let mut dd = d;
                if !old { dd[2] = dd[2].max(0.2); dd = norm(dd); }
                let (mut pts, mut pq) = (vec![add(q, [0.0, 0.0, -0.1])], q);
                for _ in 0..6 { pq = add(pq, mul(dd, l / 6.0)); pts.push(pq); dd[2] -= if old { 0.3 } else { 0.085 }; dd = norm(dd); }
                b.tube(&pts, &[0.07, 0.05, 0.04, 0.03, 0.022, 0.014, 0.006]);
                for k in 2..16 {
                    let u = k as f64 / 16.0;
                    let fi = u * 6.0;
                    let i0 = (fi as usize).min(5);
                    let c = lerp(pts[i0], pts[i0 + 1], fi - i0 as f64);
                    let tg = norm(sub(pts[i0 + 1], pts[i0]));
                    let side = norm(cross(tg, [0.0, 0.0, 1.0]));
                    let ll = (0.35 + 0.55 * (u * PI).sin()) * l * 0.3;
                    for sd in [-1.0, 1.0] {
                        let dir = norm(add(add(mul(tg, 0.35), mul(side, sd)), [0.0, 0.0, 0.45]));
                        b.cards.push(Card { p: add(c, mul(dir, ll * 0.5)), dir: Some(dir), len: ll, wid: ll * 0.5 });
                    }
                }
            } else {
                let l = if hb == "fan" { 1.0 } else { 0.6 } * ra * 0.55;
                let stem = add(q, mul(d, l));
                b.tube(&[add(q, [0.0, 0.0, -0.1]), add(lerp(q, stem, 0.5), [0.0, 0.0, l * 0.08]), stem], &[0.05, 0.035, 0.02]);
                let cd = [d[0], d[1], d[2] + 0.3];
                b.cards.push(Card { p: add(stem, mul(norm(cd), ra * 0.27)), dir: Some(cd), len: ra * 0.55, wid: ra * 0.75 });
            }
        }
    }
}

/// Shrubs and the rest: recursive forking stems with leaf clusters at the tips.
fn shrub(b: &mut Build, s: &Species, rng: &mut Rng, h: f64, ls: f64) {
    b.r_tip = 0.004;
    b.r_root = 0.025;
    let stems = if s.habit == "mound" { 9 } else { 6 };
    fn br(b: &mut Build, rng: &mut Rng, a: V, dir: V, len: f64, r: f64, depth: u32, ls: f64) {
        let e = add(a, mul(dir, len));
        b.tube(&[a, e], &[r, r * 0.7]);
        if depth == 0 {
            for _ in 0..9 { b.cards.push(Card { p: add(lerp(a, e, rng.f()), mul([rng.c(), rng.c(), rng.c()], len * 1.1)), dir: None, len: ls, wid: 0.0 }); }
            return;
        }
        let n = 2 + (rng.f() < 0.5) as u32;
        for _ in 0..n {
            let ax = norm([rng.c(), rng.c(), 0.0]);
            let ang = 0.5 + rng.f() * 0.4;
            // Rodrigues rotation of dir about ax
            let nd = norm(add(add(mul(dir, ang.cos()), mul(cross(ax, dir), ang.sin())), mul(ax, dot(ax, dir) * (1.0 - ang.cos()))));
            br(b, rng, e, nd, len * 0.72, r * 0.66, depth - 1, ls);
        }
    }
    for k in 0..stems {
        let t = k as f64 / stems as f64 * TAU + rng.f();
        br(b, rng, [0.0; 3], norm([t.cos() * 0.5, t.sin() * 0.5, 1.0]), h * 0.4, 0.025, 3, ls);
    }
}

/// Bark and leaf meshes of a species (metres, Z up, origin at trunk base). LOD 0 finest .. 2 coarse.
pub fn tree_meshes(s: &Species, lod: u8, seed: u32) -> (Mesh, Mesh) {
    let lod = lod.min(2);
    let mut rng = Rng::new(seed.wrapping_mul(7919).wrapping_add(1));
    let h = s.height.unwrap_or(5.0).max(0.3);
    let ra = s.crown.unwrap_or(h * 0.6).max(0.2) / 2.0;
    let shape = js_shape(&s.leaf);
    // Card side: leaf length over the share of the card one leaf takes (needle/frond cards keep the old sizes).
    let ls = match shape {
        "needle" | "scale" => 0.3, "frond" | "fan" | "broad" | "blade" | "thick" => 0.6,
        _ => leaf_len(s) / card_ratio(shape),
    }.min(h * 0.15).max(0.05);
    let sides = [[14, 9, 6], [8, 5, 4], [5, 4, 3]][lod as usize];
    let mut b = Build { bark: empty(), cards: vec![], sides, r_tip: 0.006, r_root: 0.3, ph: (seed % 97) as f64 / 97.0 * TAU };
    let tree_habit = ["spreading", "round", "columnar", "weeping", "umbrella"].contains(&s.habit.as_str());
    let free = matches!(s.habit.as_str(), "hedge" | "climber");
    match s.category.as_str() {
        _ if s.habit == "hedge" => hedge(&mut b, &mut rng, h, ra, ls),
        "palm" => palm(&mut b, s, &mut rng, h, ra),
        "conifer" if !tree_habit || s.habit == "umbrella" => conifer(&mut b, s, &mut rng, h, ra, ls),
        "tree" | "conifer" if tree_habit => broadleaf(&mut b, s, &mut rng, h, ra, lod, ls),
        _ => shrub(&mut b, s, &mut rng, h, ls),
    }
    // Four card variants, as the texture's four quadrants.
    let tpl: Vec<Tpl> = (0..4).map(|q| card_tpl(shape, q, lod)).collect();
    let per = tpl.iter().map(|t| t.i.len() / 3).max().unwrap_or(1).max(1);
    let budget = [60_000usize, 15_000, 3_000][lod as usize];
    let bark_tris = b.bark.idx.len() / 3;
    let room = budget.saturating_sub(bark_tris).max(budget / 5);
    let mut cards = std::mem::take(&mut b.cards);
    let want = if lod == 2 { (room / per).min(48) } else { room / per };
    if cards.len() > want && want > 0 {
        // Fewer cards grow to keep the crown's coverage.
        let k = (cards.len() as f64 / want as f64).sqrt();
        let step = cards.len() as f64 / want as f64;
        cards = (0..want).map(|i| { let mut c = std::mem::replace(&mut cards[(i as f64 * step) as usize], Card { p: [0.0; 3], dir: None, len: 0.0, wid: 0.0 }); c.len *= k; c.wid *= k; c }).collect();
    }
    let mut leaves = empty();
    for (ci, c) in cards.iter().enumerate() {
        let (u, side) = match c.dir {
            Some(d) => { let d = norm(d); (d, norm(cross(d, if d[2].abs() < 0.95 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }))) }
            None => {
                let a = rng.f() * TAU;
                let tilt = rng.c() * 0.8;
                let d = norm([a.cos() * tilt.cos(), a.sin() * tilt.cos(), tilt.sin() + 0.2]);
                let s1 = norm(cross(d, [0.0, 0.0, 1.0]));
                let r = rng.c() * PI;
                // Card turned about its normal so sprigs do not all point up.
                (norm(add(mul(d, r.cos()), mul(s1, r.sin()))), norm(add(mul(s1, r.cos()), mul(d, -r.sin()))))
            }
        };
        let wid = if c.wid > 0.0 { c.wid } else { c.len };
        let n = norm(cross(side, u));
        let t = &tpl[ci % 4];
        let base = leaves.sway.len() as u32;
        for v in &t.v {
            let q = add(add(c.p, mul(side, v[0] * wid)), mul(u, v[1] * c.len));
            leaves.pos.extend(q.map(|x| x as f32));
            leaves.nrm.extend(n.map(|x| x as f32));
            leaves.uv.extend([(v[0] + 0.5) as f32, (v[1] + 0.5) as f32]);
            leaves.sway.push(1.0);
        }
        leaves.idx.extend(t.i.iter().map(|i| base + i));
    }
    // fit to the species height and crown, base on the ground (hedges and climbers keep their size)
    let (mut mz, mut mr) = (0.01f64, 0.01f64);
    for m in [&b.bark, &leaves] {
        for v in m.pos.chunks(3) { mz = mz.max(v[2] as f64); mr = mr.max((v[0] as f64).hypot(v[1] as f64)); }
    }
    let (kz, kr) = if free { (1.0, 1.0) } else { ((h / mz).clamp(0.5, 2.0) as f32, (ra / mr).clamp(0.5, 2.0) as f32) };
    for m in [&mut b.bark, &mut leaves] {
        for v in m.pos.chunks_mut(3) { v[0] *= kr; v[1] *= kr; v[2] = (v[2] * kz).max(0.0); }
    }
    (b.bark, leaves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::species;

    fn sp(name: &str) -> Species { species().into_iter().find(|s| s.name == name).expect(name) }
    fn ok(m: &Mesh) {
        let n = m.sway.len();
        assert_eq!(m.pos.len(), 3 * n); assert_eq!(m.nrm.len(), 3 * n); assert_eq!(m.uv.len(), 2 * n);
        assert_eq!(m.idx.len() % 3, 0);
        assert!(m.idx.iter().all(|&i| (i as usize) < n));
        assert!(m.pos.iter().all(|x| x.is_finite()) && m.sway.iter().all(|w| (0.0..=1.0).contains(w)));
    }

    #[test]
    fn buffers_budgets_extents() {
        for name in ["English oak", "European beech", "Lombardy poplar", "Norway spruce", "Weeping willow", "Stone pine", "Date palm", "Italian cypress"] {
            let s = sp(name);
            for lod in 0..3u8 {
                let (b, l) = tree_meshes(&s, lod, 7);
                ok(&b); ok(&l);
                let tris = (b.idx.len() + l.idx.len()) / 3;
                assert!(tris <= [60_000, 15_000, 3_000][lod as usize], "{name} lod {lod}: {tris}");
                assert!(!l.idx.is_empty(), "{name} leaves");
                let (mut mz, mut mr) = (0f64, 0f64);
                for m in [&b, &l] { for v in m.pos.chunks(3) { mz = mz.max(v[2] as f64); mr = mr.max((v[0] as f64).hypot(v[1] as f64)); } }
                let (h, r) = (s.height.unwrap(), s.crown.unwrap() / 2.0);
                assert!((mz / h - 1.0).abs() < 0.15, "{name} lod {lod} height {mz} vs {h}");
                assert!((mr / r - 1.0).abs() < 0.15, "{name} lod {lod} crown {mr} vs {r}");
                // trunk base sways least
                let base = *b.sway.first().unwrap_or_else(|| panic!("{name} lod {lod} no bark"));
                assert!(base < 0.2, "{name} base sway {base}");
            }
        }
    }

    #[test]
    fn deterministic() {
        let s = sp("English oak");
        assert_eq!(tree_meshes(&s, 1, 3).0.pos, tree_meshes(&s, 1, 3).0.pos);
    }

    #[test]
    fn counts() {
        for name in ["English oak", "Scots pine"] {
            let c: Vec<usize> = (0..3).map(|l| { let (b, f) = tree_meshes(&sp(name), l, 1); (b.idx.len() + f.idx.len()) / 3 }).collect();
            println!("{name}: {c:?}");
        }
    }
}
