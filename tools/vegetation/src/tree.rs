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

/// Seeded xorshift32 in [0,1).
struct Rng(u32);
impl Rng {
    fn new(seed: u32) -> Self { Rng(seed.wrapping_mul(2654435761).wrapping_add(0x9E3779B9).max(1)) }
    fn f(&mut self) -> f64 { let mut x = self.0; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0 = x; x as f64 / 4294967296.0 }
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

/// Card length and width/length ratio by leaf shape (cluster cards).
fn leaf_card(leaf: &str) -> (f64, f64) {
    let l = leaf.split(' ').next().unwrap_or("");
    match l {
        "needle" => (0.30, 0.35), "scale" => (0.28, 0.5), "lanceolate" => (0.45, 0.45),
        "palmate" | "fan" => (0.6, 1.0), "cordate" | "lobed" => (0.5, 0.8), "orbicular" => (0.45, 0.95),
        "linear" => (0.5, 0.15), "pinnate" | "compound" => (0.5, 0.35), "broad" => (1.2, 0.5),
        _ => (0.45, 0.65),
    }
}

struct Node { p: V, par: i32, kids: Vec<usize>, r: f64 }

/// Broadleaf: space colonisation in the crown envelope, pipe-model radii, leaf clusters on twigs.
fn broadleaf(b: &mut Build, s: &Species, rng: &mut Rng, h: f64, w: f64, lod: u8, ls: f64) {
    let sh = match s.habit.as_str() {
        "spreading" => "dome", "columnar" => "column", "weeping" => "weeping", "umbrella" => "umbrella", _ => "ovoid",
    };
    let cbk = match sh { "dome" => 0.28, "column" => 0.08, "umbrella" => 0.55, _ => 0.3 };
    let cb = h * cbk * (0.9 + rng.f() * 0.2);
    let in_env = |x: f64, y: f64, z: f64| -> bool {
        let yn = (z - cb) / (h - cb);
        let r = x.hypot(y) / w;
        if !(0.0..=1.0).contains(&yn) { return false; }
        match sh {
            "dome" => r * r + ((yn - 0.42) / 0.6).powi(2) < 1.0 && yn > 0.05,
            "column" => r < 0.9 * (PI * (yn * 1.05).min(1.0)).sin() * 0.85 + 0.05,
            "weeping" => r * r + ((yn - 0.5) / 0.55).powi(2) < 1.0 && !(r < 0.35 && yn < 0.5),
            "umbrella" => r * r + ((yn - 0.5) / 0.5).powi(2) < 1.0 && yn > 0.25,
            _ => (r / 0.95).powi(2) + ((yn - 0.45) / 0.55).powi(2) < 1.0,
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
    let lean = norm([rng.c() * 0.12, rng.c() * 0.12, 1.0]);
    let mut nodes = vec![Node { p: [0.0; 3], par: -1, kids: vec![], r: 0.0 }];
    let push = |nodes: &mut Vec<Node>, p: V, par: usize| { nodes.push(Node { p, par: par as i32, kids: vec![], r: 0.0 }); let i = nodes.len() - 1; nodes[par].kids.push(i); i };
    let scaf: Option<(usize, f64)> = match sh { "dome" => Some((4, 1.15)), "ovoid" => Some((3, 0.6)), "umbrella" => Some((4, 0.9)), "weeping" => Some((3, 0.7)), _ => None };
    let stop = if scaf.is_some() { cb * 0.8 } else { cb };
    let mut q = [0.0; 3];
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
    let trop = [0.0, 0.0, match sh { "weeping" => -0.35, "column" => 0.35, "umbrella" => 0.05, _ => 0.08 }];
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
            if nodes[ks[0]].r <= rmin { break; }
            i = ks[0];
        }
        b.tube(&p, &r);
    }
    // leaf clusters at twigs, hanging strands for weeping
    let lc = if sh == "weeping" { 8 } else { 16 };
    let lr = if sh == "column" { 7.0 } else { 2.2 };
    for n in &nodes {
        if n.r > r_tip * lr || n.p[2] < cb * 0.9 { continue; }
        let tip = n.kids.is_empty();
        let m = if tip { lc } else { (lc as f64 * 0.4).ceil() as usize };
        for _ in 0..m {
            let o = mul([rng.c(), rng.c(), rng.c() * 0.8], dd * 2.2);
            b.cards.push(Card { p: add(n.p, o), dir: None, len: ls * (0.85 + rng.f() * 0.3), wid: 0.0 });
        }
        if tip && sh == "weeping" {
            let mut wp = n.p;
            for _ in 0..5 + (rng.f() * 6.0) as usize {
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
    let (cl, ratio) = leaf_card(&s.leaf);
    let ls = cl.min(h * 0.15).max(0.05);
    let sides = [[14, 9, 6], [8, 5, 4], [5, 4, 3]][lod as usize];
    let mut b = Build { bark: empty(), cards: vec![], sides, r_tip: 0.006, r_root: 0.3, ph: (seed % 97) as f64 / 97.0 * TAU };
    let tree_habit = ["spreading", "round", "columnar", "weeping", "umbrella"].contains(&s.habit.as_str());
    match s.category.as_str() {
        "palm" => palm(&mut b, s, &mut rng, h, ra),
        "conifer" if !tree_habit || s.habit == "umbrella" => conifer(&mut b, s, &mut rng, h, ra, ls),
        "tree" | "conifer" if tree_habit => broadleaf(&mut b, s, &mut rng, h, ra, lod, ls),
        _ => shrub(&mut b, s, &mut rng, h, ls),
    }
    // budget: leaves fill what the bark leaves; fewer cards grow to keep coverage
    let budget = [60_000usize, 15_000, 3_000][lod as usize];
    let bark_tris = b.bark.idx.len() / 3;
    // Leaves per card (each an ovate outline of 4 triangles), crossed cards at fine LOD.
    let nl: usize = match lod { 0 => 5, 1 => 3, _ => 1 };
    let per = nl * 4 * if lod == 2 { 1 } else { 2 };
    let room = budget.saturating_sub(bark_tris).max(budget / 5);
    let mut cards = std::mem::take(&mut b.cards);
    let want = if lod == 2 { (room / per).min(48) } else { room / per };
    if cards.len() > want && want > 0 {
        let k = (cards.len() as f64 / want as f64).sqrt();
        let step = cards.len() as f64 / want as f64;
        cards = (0..want).map(|i| { let mut c = std::mem::replace(&mut cards[(i as f64 * step) as usize], Card { p: [0.0; 3], dir: None, len: 0.0, wid: 0.0 }); c.len *= k; c.wid *= k; c }).collect();
    }
    let mut leaves = empty();
    for c in &cards {
        let (u, axes): (V, Vec<V>) = match c.dir {
            Some(d) => { let d = norm(d); let side = norm(cross(d, if d[2].abs() < 0.95 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] })); (d, vec![side]) }
            None => {
                let a = rng.f() * TAU;
                let tilt = rng.c() * 0.8;
                let d = norm([a.cos() * tilt.cos(), a.sin() * tilt.cos(), tilt.sin() + 0.2]);
                let s1 = norm(cross(d, [0.0, 0.0, 1.0]));
                let s2 = norm(cross(d, s1));
                (d, if lod < 2 { vec![s1, s2] } else { vec![s1] })
            }
        };
        let wid = if c.wid > 0.0 { c.wid } else { c.len * ratio.max(0.6) };
        for side in axes {
            let n = norm(cross(u, side));
            // A sprig: `nl` ovate leaves spread over the card, each tip outward.
            for k in 0..nl {
                let (cu, cv, sc) = if nl == 1 { (0.0, 0.0, 1.0) } else {
                    let a = k as f64 / nl as f64 * TAU + rng.f() * 0.6;
                    (0.28 * a.cos(), 0.28 * a.sin(), 0.55)
                };
                let ang = if nl == 1 { 0.0 } else { (cv).atan2(cu) - std::f64::consts::FRAC_PI_2 };
                let (ca, sa) = (ang.cos(), ang.sin());
                let base = leaves.sway.len() as u32;
                for (su, sv) in [(0.0, -0.5), (0.32, -0.2), (0.3, 0.2), (0.0, 0.5), (-0.3, 0.2), (-0.32, -0.2)] {
                    let (ru, rv) = (su * ca - sv * sa, su * sa + sv * ca);
                    let q = add(add(c.p, mul(u, (cv + rv * sc) * c.len)), mul(side, (cu + ru * sc * wid / c.len.max(1e-6)) * c.len));
                    leaves.pos.extend(q.map(|x| x as f32));
                    leaves.nrm.extend(n.map(|x| x as f32));
                    leaves.uv.extend([(su + 0.5) as f32, (sv + 0.5) as f32]);
                    leaves.sway.push(1.0);
                }
                leaves.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 3, base + 4, base, base + 4, base + 5]);
            }
        }
    }
    // fit to the species height and crown, base on the ground
    let (mut mz, mut mr) = (0.01f64, 0.01f64);
    for m in [&b.bark, &leaves] {
        for v in m.pos.chunks(3) { mz = mz.max(v[2] as f64); mr = mr.max((v[0] as f64).hypot(v[1] as f64)); }
    }
    let (kz, kr) = ((h / mz).clamp(0.5, 2.0) as f32, (ra / mr).clamp(0.5, 2.0) as f32);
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
                let base = b.sway[0];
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
