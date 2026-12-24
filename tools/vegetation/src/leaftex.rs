// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Leaf-card textures of vegetation (alpha-cut by the host): each shape's 2 × 2 sprigs, the
//! colour bled beyond the outline so mip levels keep the leaf's colour at the cut.

use std::f32::consts::PI;

type P = [f32; 2];

/// The sequence of random numbers of the leaf painter (mulberry32).
struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64 / 4_294_967_296.0) as f32
    }
}

/// A 2D affine map (canvas order: a b c d e f).
#[derive(Clone, Copy)]
struct Tf([f32; 6]);
impl Tf {
    const ID: Tf = Tf([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    fn ap(&self, p: P) -> P {
        let m = &self.0;
        [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
    }
    fn mul(&self, o: [f32; 6]) -> Tf {
        let a = &self.0;
        Tf([
            a[0] * o[0] + a[2] * o[1],
            a[1] * o[0] + a[3] * o[1],
            a[0] * o[2] + a[2] * o[3],
            a[1] * o[2] + a[3] * o[3],
            a[0] * o[4] + a[2] * o[5] + a[4],
            a[1] * o[4] + a[3] * o[5] + a[5],
        ])
    }
    fn tr(&self, x: f32, y: f32) -> Tf {
        self.mul([1.0, 0.0, 0.0, 1.0, x, y])
    }
    fn rot(&self, a: f32) -> Tf {
        let (c, s) = (a.cos(), a.sin());
        self.mul([c, s, -s, c, 0.0, 0.0])
    }
    fn sc(&self, x: f32, y: f32) -> Tf {
        self.mul([x, 0.0, 0.0, y, 0.0, 0.0])
    }
}

/// A path of closed subpaths, in canvas coordinates once mapped by its `tf`.
struct Path {
    tf: Tf,
    subs: Vec<Vec<P>>,
}
impl Path {
    fn new(tf: Tf) -> Path {
        Path { tf, subs: Vec::new() }
    }
    fn at(&self) -> P {
        self.subs.last().and_then(|s| s.last()).copied().unwrap_or([0.0, 0.0])
    }
    fn move_to(&mut self, x: f32, y: f32) {
        self.subs.push(vec![self.tf.ap([x, y])]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.tf.ap([x, y]);
        match self.subs.last_mut() {
            Some(s) => s.push(p),
            None => self.subs.push(vec![p]),
        }
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (p0, c, p1) = (self.at(), self.tf.ap([cx, cy]), self.tf.ap([x, y]));
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            let u = 1.0 - t;
            let q = [u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p1[0], u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p1[1]];
            self.subs.last_mut().expect("a subpath").push(q);
        }
    }
    fn cubic_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (p0, a, b, p1) = (self.at(), self.tf.ap([ax, ay]), self.tf.ap([bx, by]), self.tf.ap([x, y]));
        for i in 1..=16 {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let q = [k[0] * p0[0] + k[1] * a[0] + k[2] * b[0] + k[3] * p1[0], k[0] * p0[1] + k[1] * a[1] + k[2] * b[1] + k[3] * p1[1]];
            self.subs.last_mut().expect("a subpath").push(q);
        }
    }
    /// A whole ellipse as its own subpath, turned by `rot`.
    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32) {
        let (c, s) = (rot.cos(), rot.sin());
        self.subs.push(
            (0..32)
                .map(|i| {
                    let t = i as f32 / 32.0 * 2.0 * PI;
                    let (ex, ey) = (t.cos() * rx, t.sin() * ry);
                    self.tf.ap([cx + ex * c - ey * s, cy + ex * s + ey * c])
                })
                .collect(),
        );
    }
}

/// How a fill is coloured: one colour, or a linear gradient between canvas points (straight rgba).
enum Paint {
    Solid([f32; 4]),
    Lin(P, P, Vec<(f32, [f32; 4])>),
}
impl Paint {
    fn at(&self, x: f32, y: f32) -> [f32; 4] {
        match self {
            Paint::Solid(c) => *c,
            Paint::Lin(a, b, stops) => {
                let d = [b[0] - a[0], b[1] - a[1]];
                let t = (((x - a[0]) * d[0] + (y - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0.0, 1.0);
                let k = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len() - 1).max(1);
                let (s0, s1) = (stops[k - 1], stops[k]);
                let w = ((t - s0.0) / (s1.0 - s0.0).max(1e-9)).clamp(0.0, 1.0);
                [0, 1, 2, 3].map(|c| s0.1[c] + (s1.1[c] - s0.1[c]) * w)
            }
        }
    }
}

fn rgb(r: f32, g: f32, b: f32) -> [f32; 4] {
    [r / 255.0, g / 255.0, b / 255.0, 1.0]
}
fn rgba(r: f32, g: f32, b: f32, a: f32) -> [f32; 4] {
    [r / 255.0, g / 255.0, b / 255.0, a]
}

/// A square canvas of premultiplied rgba, filled with 4 rows of samples a pixel (exact coverage
/// across), clipped to `clip` (x0, y0, x1, y1).
struct Canvas {
    n: usize,
    px: Vec<[f32; 4]>,
    clip: [f32; 4],
}
impl Canvas {
    fn fill(&mut self, subs: &[Vec<P>], paint: &Paint, erase: bool) {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in subs.iter().flatten() {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        let x0 = lo[0].max(self.clip[0]).floor().max(0.0) as usize;
        let x1 = (hi[0].min(self.clip[2]).ceil() as usize).min(self.n);
        let y0 = lo[1].max(self.clip[1]).floor().max(0.0) as usize;
        let y1 = (hi[1].min(self.clip[3]).ceil() as usize).min(self.n);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let mut acc = vec![0.0f32; x1 - x0];
        let mut xs: Vec<(f32, i32)> = Vec::new();
        for y in y0..y1 {
            acc.iter_mut().for_each(|a| *a = 0.0);
            for sub in 0..4 {
                let sy = y as f32 + (sub as f32 + 0.5) / 4.0;
                xs.clear();
                for s in subs.iter().filter(|s| s.len() > 2) {
                    for i in 0..s.len() {
                        let (a, b) = (s[i], s[(i + 1) % s.len()]);
                        if (a[1] <= sy) != (b[1] <= sy) {
                            let x = a[0] + (sy - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                            xs.push((x, if b[1] > a[1] { 1 } else { -1 }));
                        }
                    }
                }
                xs.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut w = 0;
                for k in 0..xs.len() {
                    w += xs[k].1;
                    if w == 0 || k + 1 == xs.len() {
                        continue;
                    }
                    let (xa, xb) = (xs[k].0.max(self.clip[0]).max(x0 as f32), xs[k + 1].0.min(self.clip[2]).min(x1 as f32));
                    if xb <= xa {
                        continue;
                    }
                    for ix in (xa.floor() as usize)..(xb.ceil() as usize).min(x1) {
                        let o = xb.min(ix as f32 + 1.0) - xa.max(ix as f32);
                        if o > 0.0 {
                            acc[ix - x0] += o * 0.25;
                        }
                    }
                }
            }
            for (i, a) in acc.iter().enumerate() {
                if *a <= 0.0 {
                    continue;
                }
                let x = x0 + i;
                let c = paint.at(x as f32 + 0.5, y as f32 + 0.5);
                let al = a.min(1.0) * c[3];
                let d = &mut self.px[y * self.n + x];
                if erase {
                    *d = d.map(|v| v * (1.0 - al));
                } else {
                    *d = [c[0] * al + d[0] * (1.0 - al), c[1] * al + d[1] * (1.0 - al), c[2] * al + d[2] * (1.0 - al), al + d[3] * (1.0 - al)];
                }
            }
        }
    }
    /// A straight stroke of width `w` (butt ends, lengthened by half the width as round caps would).
    fn line(&mut self, a: P, b: P, w: f32, c: [f32; 4]) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-6);
        let (ux, uy) = (dx / l * w * 0.5, dy / l * w * 0.5);
        let (nx, ny) = (-uy, ux);
        let q = vec![[a[0] - ux + nx, a[1] - uy + ny], [a[0] - ux - nx, a[1] - uy - ny], [b[0] + ux - nx, b[1] + uy - ny], [b[0] + ux + nx, b[1] + uy + ny]];
        self.fill(&[q], &Paint::Solid(c), false);
    }
    /// The open polyline of a path's subpaths stroked segment by segment.
    fn stroke(&mut self, p: &Path, w: f32, c: [f32; 4]) {
        for s in &p.subs {
            for k in 1..s.len() {
                self.line(s[k - 1], s[k], w, c);
            }
        }
    }
}

/// The outline of one leaf pointing up from (0,0), length `l` (`leafPath`).
fn leaf_path(p: &mut Path, shape: &str, l: f32) {
    match shape {
        "lobed" => {
            p.ellipse(0.0, -l * 0.5, l * 0.16, l * 0.5, 0.0);
            for (t, r) in [(0.3, 0.13), (0.5, 0.15), (0.7, 0.13), (0.86, 0.09)] {
                p.ellipse(l * 0.12, -l * t, r * l, r * l, 0.0);
                p.ellipse(-l * 0.12, -l * t, r * l, r * l, 0.0);
            }
        }
        "palmate" => {
            let tf = p.tf;
            for i in -2..=2 {
                p.tf = tf.rot(i as f32 * 0.55);
                let tip = -l * (1.0 - (i as f32).abs() * 0.15);
                p.move_to(0.0, 0.0);
                p.quad_to(l * 0.2, -l * 0.45, 0.0, tip);
                p.quad_to(-l * 0.2, -l * 0.45, 0.0, 0.0);
            }
            p.tf = tf;
        }
        "heart" => {
            p.move_to(0.0, -l);
            p.cubic_to(l * 0.55, -l * 0.7, l * 0.55, -l * 0.05, 0.0, -l * 0.12);
            p.cubic_to(-l * 0.55, -l * 0.05, -l * 0.55, -l * 0.7, 0.0, -l);
        }
        "compound" => {
            for k in 0..7 {
                let t = if k < 6 { 0.18 + (k / 2) as f32 * 0.28 } else { 0.96 };
                let sd = if k < 6 { if k % 2 == 1 { 1.0 } else { -1.0 } } else { 0.0 };
                let (cx, cy) = (sd * l * 0.2, -l * t);
                let ring: Vec<P> = (0..=24)
                    .map(|a| {
                        let th = a as f32 / 24.0 * PI * 2.0;
                        let rr = 1.0 + 0.12 * if a % 2 == 1 { 1.0 } else { -1.0 };
                        p.tf.ap([cx + th.cos() * l * 0.11 * rr, cy + th.sin() * l * 0.16 * rr])
                    })
                    .collect();
                p.subs.push(ring);
            }
        }
        "round" => p.ellipse(0.0, -l * 0.45, l * 0.36, l * 0.45, 0.0),
        "narrow" => {
            p.move_to(0.0, 0.0);
            p.quad_to(l * 0.13, -l * 0.5, 0.0, -l);
            p.quad_to(-l * 0.13, -l * 0.5, 0.0, 0.0);
        }
        "fanleaf" => {
            p.move_to(0.0, 0.0);
            p.line_to(l * 0.5, -l * 0.8);
            p.quad_to(0.0, -l * 1.05, -l * 0.5, -l * 0.8);
        }
        _ => {
            p.move_to(0.0, 0.0);
            p.quad_to(l * 0.32, -l * 0.45, 0.0, -l);
            p.quad_to(-l * 0.32, -l * 0.45, 0.0, 0.0);
        }
    }
}

/// One leaf at (x, y), turned by `ang`, with its gradient, midrib and side veins.
/// `at` is the leaf's x, y and angle.
fn draw_leaf(cv: &mut Canvas, r: &mut Rng, base: Tf, at: [f32; 3], l: f32, sh: &str, k: f32) {
    let [x, y, ang] = at;
    let tf = base.tr(x, y).rot(ang);
    let mut p = Path::new(tf);
    leaf_path(&mut p, sh, l);
    let v = 150.0 + r.f() * 80.0;
    let g = Paint::Lin(tf.ap([0.0, 0.0]), tf.ap([0.0, -l]), vec![(0.0, rgb(v * 0.82, v * 0.9, v * 0.72)), (1.0, rgb(v, v * 1.02, v * 0.88))]);
    cv.fill(&p.subs, &g, false);
    cv.line(tf.ap([0.0, 0.0]), tf.ap([0.0, -l * 0.92]), 0.9 * k, rgba(40.0, 50.0, 20.0, 0.22));
    for j in 1..5 {
        let t = j as f32 / 5.0;
        for sd in [1.0, -1.0] {
            cv.line(tf.ap([0.0, -l * t * 0.85]), tf.ap([sd * l * 0.18, -l * (t * 0.85 + 0.1)]), 0.5 * k, rgba(40.0, 50.0, 20.0, 0.12));
        }
    }
}

/// One quadrant (`s` texels) of the texture of `shape`, at `base`.
fn quadrant(cv: &mut Canvas, shape: &str, q: u32, base: Tf, s: f32) {
    let k = s / 256.0;
    let mut r = Rng(shape.len() as u32 * 97 + 3 + q * 131);
    let at = |x: f32, y: f32| base.ap([x, y]);
    let single = ["frond", "fan", "broad", "blade", "thick", "plume", "petal", "leaflet"].contains(&shape);
    if shape == "leaflet" {
        let mut p = Path::new(base.tr(s / 2.0, s * 0.99));
        leaf_path(&mut p, "narrow", s * 0.95);
        cv.fill(&p.subs, &Paint::Solid(rgb(190.0, 200.0, 160.0)), false);
    }
    if !single && shape != "needle" && shape != "scale" {
        // A thin curved shoot, leaves alternating along it.
        let bend = (r.f() - 0.5) * 0.5;
        let pts: Vec<P> = (0..=12)
            .map(|j| {
                let u = j as f32 / 12.0;
                [s * 0.5 + (u * 1.6).sin() * s * 0.18 * bend * 2.0 + u * u * s * 0.08 * if bend > 0.0 { 1.0 } else { -1.0 }, s * 0.98 - u * s * 0.9]
            })
            .collect();
        for j in 0..12 {
            cv.line(at(pts[j][0], pts[j][1]), at(pts[j + 1][0], pts[j + 1][1]), (1.6 * (1.0 - j as f32 / 13.0) + 0.3) * k, rgba(78.0, 62.0, 44.0, 0.85));
        }
        let nl = if matches!(shape, "palmate" | "compound") { 7 } else { 13 };
        let mul = match shape {
            "palmate" => 1.3,
            "compound" => 1.6,
            _ => 1.0,
        };
        for j in 0..nl {
            let u = 0.12 + j as f32 / nl as f32 * 0.86;
            let i = ((u * 12.0) as usize).min(11);
            let (pa, pb) = (pts[i], pts[i + 1]);
            let dir = (pb[1] - pa[1]).atan2(pb[0] - pa[0]);
            let side = if j % 2 == 1 { 1.0 } else { -1.0 };
            let ang = dir + PI / 2.0 + side * (0.55 + r.f() * 0.45);
            let l = s * (0.15 + r.f() * 0.06) * (1.0 - u * 0.25) * mul;
            draw_leaf(cv, &mut r, base, [pa[0], pa[1], ang], l, shape, k);
        }
        return;
    }
    match shape {
        "needle" | "scale" => {
            for t in 0..5 {
                let a = -PI / 2.0 + (t as f32 - 2.0) * 0.35;
                let (x0, y0) = (s / 2.0, s);
                let (x1, y1) = (x0 + a.cos() * s * 0.6, y0 + a.sin() * s * 0.95);
                cv.line(at(x0, y0), at(x1, y1), 1.4 * k, rgba(90.0, 70.0, 50.0, 0.9));
                for j in 0..(if shape == "needle" { 44 } else { 26 }) {
                    let u = j as f32 / 44.0;
                    let (x, y) = (x0 + (x1 - x0) * u, y0 + (y1 - y0) * u);
                    let v = 140.0 + r.f() * 90.0;
                    if shape == "needle" {
                        let aa = a + if j % 2 == 1 { 1.0 } else { -1.0 } * (0.5 + r.f() * 0.4);
                        cv.line(at(x, y), at(x + aa.cos() * s * 0.11, y + aa.sin() * s * 0.11), 1.1 * k, rgb(v * 0.8, v * 0.92, v * 0.8));
                    } else {
                        let mut p = Path::new(base);
                        p.ellipse(x + (r.f() - 0.5) * 14.0 * k, y, 9.0 * k, 14.0 * k, a);
                        cv.fill(&p.subs, &Paint::Solid(rgb(v * 0.8, v * 0.9, v * 0.78)), false);
                    }
                }
            }
        }
        "frond" => {
            cv.line(at(s / 2.0, s), at(s / 2.0, 0.0), 3.0 * k, rgb(150.0, 140.0, 100.0));
            for j in 0..26 {
                let y = s - j as f32 * s / 26.0;
                let len = s * 0.45 * (0.6 + 0.4 * (j as f32 / 26.0 * PI).sin());
                for sd in [-1.0, 1.0] {
                    let v = 150.0 + r.f() * 70.0;
                    let mut p = Path::new(base);
                    p.move_to(s / 2.0, y);
                    p.quad_to(s / 2.0 + sd * len * 0.5, y - 10.0 * k, s / 2.0 + sd * len, y + (12.0 + r.f() * 8.0) * k);
                    cv.stroke(&p, 4.0 * k, rgb(v * 0.82, v * 0.92, v * 0.74));
                }
            }
        }
        "fan" => {
            for j in 0..34 {
                let a = -PI * 0.95 + j as f32 / 33.0 * PI * 0.9;
                let v = 150.0 + r.f() * 70.0;
                cv.line(at(s / 2.0, s * 0.95), at(s / 2.0 + a.cos() * s * 0.48, s * 0.95 + a.sin() * s * 0.9), 6.0 * k, rgb(v * 0.82, v * 0.92, v * 0.74));
            }
        }
        "broad" => {
            let mut p = Path::new(base.tr(s / 2.0, s).sc(3.2, 1.0));
            leaf_path(&mut p, "narrow", s);
            cv.fill(&p.subs, &Paint::Solid(rgb(180.0 * 0.85, 180.0 * 0.95, 180.0 * 0.7)), false);
            cv.line(at(s / 2.0, s), at(s / 2.0, 0.0), 3.0 * k, rgba(255.0, 255.0, 220.0, 0.3));
            for j in 0..20 {
                let y = s - j as f32 * 12.0 * k;
                cv.line(at(s / 2.0, y), at(s * 0.08 + (j % 2) as f32 * s * 0.84, y - 30.0 * k), k, rgba(0.0, 0.0, 0.0, 0.18));
            }
            // Splits in the blade, cut out.
            for j in 0..5 {
                let y = (40.0 + r.f() * 170.0) * k;
                let e = if j % 2 == 1 { s } else { 0.0 };
                let m = s / 2.0 + if j % 2 == 1 { 6.0 } else { -6.0 } * k;
                let tri = vec![at(e, y), at(m, y + 4.0 * k), at(e, y + 4.0 * k)];
                let mut grown = tri.clone();
                let c = [(tri[0][0] + tri[1][0] + tri[2][0]) / 3.0, (tri[0][1] + tri[1][1] + tri[2][1]) / 3.0];
                for g in &mut grown {
                    let (dx, dy) = (g[0] - c[0], g[1] - c[1]);
                    let l = dx.hypot(dy).max(1e-6);
                    *g = [g[0] + dx / l * k, g[1] + dy / l * k];
                }
                cv.fill(&[grown], &Paint::Solid([0.0, 0.0, 0.0, 1.0]), true);
            }
        }
        "blade" => {
            for j in 0..5 {
                let v = 150.0 + r.f() * 80.0;
                let x = s * (0.3 + j as f32 * 0.1);
                let mut p = Path::new(base);
                p.move_to(x - 6.0 * k, s);
                let (c1, e1) = (x + (r.f() - 0.5) * 40.0 * k, x + (r.f() - 0.5) * 60.0 * k);
                p.quad_to(c1, s * 0.4, e1, 0.0);
                let c2 = x + (r.f() - 0.5) * 20.0 * k;
                p.quad_to(c2, s * 0.4, x + 6.0 * k, s);
                cv.fill(&p.subs, &Paint::Solid(rgb(v * 0.82, v * 0.92, v * 0.72)), false);
            }
        }
        "thick" => {
            let g = Paint::Lin(
                at(s * 0.3, 0.0),
                at(s * 0.7, 0.0),
                vec![(0.0, rgb(150.0, 160.0, 150.0)), (0.5, rgb(225.0, 232.0, 222.0)), (1.0, rgb(140.0, 150.0, 140.0))],
            );
            let mut p = Path::new(base);
            p.move_to(s * 0.28, s);
            p.quad_to(s * 0.3, s * 0.3, s / 2.0, 0.0);
            p.quad_to(s * 0.7, s * 0.3, s * 0.72, s);
            cv.fill(&p.subs, &g, false);
            for j in 0..12 {
                let y = s * 0.15 + j as f32 * s * 0.07;
                let w = s * 0.2 * (y / s) + 2.0 * k;
                let c = rgb(90.0, 70.0, 50.0);
                cv.line(at(s / 2.0 - w - 2.0 * k, y), at(s / 2.0 - w - 6.0 * k, y - 4.0 * k), 2.0 * k, c);
                cv.line(at(s / 2.0 + w + 2.0 * k, y), at(s / 2.0 + w + 6.0 * k, y - 4.0 * k), 2.0 * k, c);
            }
        }
        "plume" => {
            for _ in 0..160 {
                let y = r.f() * s * 0.8;
                let x = s / 2.0 + (r.f() - 0.5) * s * 0.3 * (1.0 - y / s * 0.2);
                let a = 0.4 + r.f() * 0.5;
                cv.line(at(s / 2.0, y + 20.0 * k), at(x, y), k, rgba(240.0, 236.0, 224.0, a));
            }
        }
        "petal" => {
            for _ in 0..22 {
                let x = (20.0 + r.f() * (256.0 - 40.0)) * k;
                let y = (20.0 + r.f() * (256.0 - 40.0)) * k;
                let rr = (8.0 + r.f() * 10.0) * k;
                for pi in 0..5 {
                    let a = pi as f32 / 5.0 * PI * 2.0;
                    let c = rgb(235.0 + r.f() * 20.0, 235.0 + r.f() * 20.0, 235.0 + r.f() * 20.0);
                    let mut p = Path::new(base);
                    p.ellipse(x + a.cos() * rr * 0.6, y + a.sin() * rr * 0.6, rr * 0.55, rr * 0.38, a);
                    cv.fill(&p.subs, &Paint::Solid(c), false);
                }
                let mut p = Path::new(base);
                p.ellipse(x, y, rr * 0.22, rr * 0.22, 0.0);
                cv.fill(&p.subs, &Paint::Solid(rgb(220.0, 200.0, 120.0)), false);
            }
        }
        _ => {}
    }
}

/// Three box blurs of radius `r` along rows then columns (about a gaussian), premultiplied.
fn blur(src: &[[f32; 4]], n: usize, sigma: f32) -> Vec<[f32; 4]> {
    let r = ((((4.0 * sigma * sigma + 1.0).sqrt()) - 1.0) / 2.0).round().max(1.0) as isize;
    let mut a = src.to_vec();
    let mut b = vec![[0.0f32; 4]; n * n];
    let w = (2 * r + 1) as f32;
    for _ in 0..3 {
        for pass in 0..2 {
            for line in 0..n {
                let idx = |i: usize| if pass == 0 { line * n + i } else { i * n + line };
                let mut sum = [0.0f32; 4];
                for i in -r..=r {
                    let c = a[idx(i.clamp(0, n as isize - 1) as usize)];
                    (0..4).for_each(|k| sum[k] += c[k]);
                }
                for i in 0..n {
                    b[idx(i)] = sum.map(|v| v / w);
                    let out = a[idx((i as isize - r).clamp(0, n as isize - 1) as usize)];
                    let inn = a[idx((i as isize + r + 1).clamp(0, n as isize - 1) as usize)];
                    (0..4).for_each(|k| sum[k] += inn[k] - out[k]);
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
    }
    a
}

/// The texture of `shape` (the leaf shapes): `side` texels square, sRGB rgba,
/// its 2 × 2 quadrants the four card variants, the first row the top.
pub fn leaf_texture(shape: &str, side: u32) -> Vec<u8> {
    thread_local! { static CACHE: std::cell::RefCell<std::collections::HashMap<(String, u32), Vec<u8>>> = Default::default(); }
    if let Some(t) = CACHE.with(|c| c.borrow().get(&(shape.to_owned(), side)).cloned()) {
        return t;
    }
    let t = paint(shape, side);
    CACHE.with(|c| c.borrow_mut().insert((shape.to_owned(), side), t.clone()));
    t
}

/// The leaves of `shape` painted on a transparent canvas, before the colour is bled outwards.
fn leaf_canvas(shape: &str, side: u32) -> Canvas {
    let n = side as usize;
    let s = side as f32 / 2.0;
    let mut cv = Canvas { n, px: vec![[0.0; 4]; n * n], clip: [0.0; 4] };
    for q in 0..4u32 {
        let (ox, oy) = ((q % 2) as f32 * s, (q / 2) as f32 * s);
        cv.clip = [ox, oy, ox + s, oy + s];
        quadrant(&mut cv, shape, q, Tf::ID.tr(ox, oy), s);
    }
    cv
}

/// `normalFrom`: a tangent-space normal map (rgba, +y up the image) of a canvas
/// read as heights (its red channel as an image stores it, 0 where transparent), wrapping at the
/// edges, the slopes times `str`.
fn normal_from(red: &[f32], w: usize, h: usize, str: f32) -> Vec<u8> {
    let l = |x: isize, y: isize| red[y.rem_euclid(h as isize) as usize * w + x.rem_euclid(w as isize) as usize];
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h as isize {
        for x in 0..w as isize {
            let (dx, dy) = ((l(x + 1, y) - l(x - 1, y)) * str, (l(x, y + 1) - l(x, y - 1)) * str);
            let n = (dx * dx + dy * dy + 1.0).sqrt();
            let e = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
            out.extend_from_slice(&[e(-dx / n), e(dy / n), e(1.0 / n), 255]);
        }
    }
    out
}

/// A canvas's red channel as `getImageData` gives it: straight, in steps of 1/255.
fn red_of(px: &[[f32; 4]]) -> Vec<f32> {
    px.iter().map(|p| if p[3] * 255.0 < 0.5 { 0.0 } else { ((p[0] / p[3]).clamp(0.0, 1.0) * 255.0).round() / 255.0 }).collect()
}

/// The normal map of `shape`'s card texture (`leaf_texture`'s quadrants, strength 2.5), its
/// heights 0 where `cut` (the texture with its margin cut) is transparent.
pub fn leaf_normal(shape: &str, side: u32, cut: Option<&[u8]>) -> Vec<u8> {
    thread_local! { static CACHE: std::cell::RefCell<std::collections::HashMap<(String, u32, bool), Vec<u8>>> = Default::default(); }
    let k = (shape.to_owned(), side, cut.is_some());
    if let Some(t) = CACHE.with(|c| c.borrow().get(&k).cloned()) {
        return t;
    }
    let t = leaf_normal_paint(shape, side, cut);
    CACHE.with(|c| c.borrow_mut().insert(k, t.clone()));
    t
}

fn leaf_normal_paint(shape: &str, side: u32, cut: Option<&[u8]>) -> Vec<u8> {
    let cv = leaf_canvas(shape, side);
    let mut red = red_of(&cv.px);
    if let Some(c) = cut {
        red.iter_mut().zip(c.as_chunks::<4>().0).filter(|(_, p)| p[3] == 0).for_each(|(r, _)| *r = 0.0);
    }
    normal_from(&red, cv.n, cv.n, 2.5)
}

/// The procedural bark of `kind` (`barkTextures`, 128 × 256): its normal map
/// (strength 3), rgba, the first row the top.
pub fn bark_normal(kind: &str) -> Vec<u8> {
    thread_local! { static CACHE: std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>> = Default::default(); }
    if let Some(t) = CACHE.with(|c| c.borrow().get(kind).cloned()) {
        return t;
    }
    let t = bark_both(kind);
    let t = t[t.len() / 2..].to_vec();
    CACHE.with(|c| c.borrow_mut().insert(kind.to_owned(), t.clone()));
    t
}

/// The bark canvas and its relief, one after the other (both 128 x 256 RGBA).
fn bark_both(kind: &str) -> Vec<u8> {
    thread_local! { static BOTH: std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>> = Default::default(); }
    if let Some(t) = BOTH.with(|c| c.borrow().get(kind).cloned()) {
        return t;
    }
    let t = bark_normal_paint(kind);
    BOTH.with(|c| c.borrow_mut().insert(kind.to_owned(), t.clone()));
    t
}

fn bark_normal_paint(kind: &str) -> Vec<u8> {
    let (w, h) = (128usize, 256usize);
    let mut cv = Canvas { n: h, px: vec![[0.0; 4]; h * h], clip: [0.0, 0.0, w as f32, h as f32] };
    let mut r = Rng((kind.len() * 31) as u32);
    let base = match kind {
        "brown" => 0x5a4a3c,
        "grey" => 0x77736a,
        "white" => 0xd8d4ca,
        "plane" => 0x8a8670,
        "cherry" => 0x5a3e36,
        "olive" => 0x7a7466,
        "cork" => 0x7a5c44,
        "pine" => 0x7a5038,
        "palm" => 0x7a6a54,
        "green" => 0x5a6a3a,
        _ => 0x5a4a3c,
    };
    let hex = |c: u32| rgb((c >> 16) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32);
    let rect = |cv: &mut Canvas, x: f32, y: f32, rw: f32, rh: f32, c: [f32; 4]| cv.fill(&[vec![[x, y], [x + rw, y], [x + rw, y + rh], [x, y + rh]]], &Paint::Solid(c), false);
    // noiseFill(g, w, h, base, 0.25, 1600, 4, R)
    rect(&mut cv, 0.0, 0.0, w as f32, h as f32, hex(base));
    for _ in 0..1600 {
        let v = (r.f() - 0.5) * 0.25;
        let c = if v > 0.0 { rgba(255.0, 255.0, 255.0, v) } else { rgba(0.0, 0.0, 0.0, -v) };
        let sz = 4.0 * (0.3 + r.f());
        let (x, y) = (r.f() * w as f32, r.f() * h as f32);
        rect(&mut cv, x, y, sz, sz, c);
    }
    if matches!(kind, "brown" | "pine" | "cork" | "olive") {
        for _ in 0..40 {
            let c = rgba(0.0, 0.0, 0.0, 0.25 + r.f() * 0.35);
            let lw = 1.0 + r.f() * 3.0;
            let mut p = Path::new(Tf::ID);
            let mut x = r.f() * w as f32;
            p.move_to(x, 0.0);
            let mut y = 0;
            while y <= h {
                x += (r.f() - 0.5) * 8.0;
                p.line_to(x, y as f32);
                y += 16;
            }
            cv.stroke(&p, lw, c);
        }
    }
    if kind == "white" {
        for _ in 0..70 {
            let c = rgba(20.0, 20.0, 20.0, 0.4 + r.f() * 0.5);
            let (x, y, rw, rh) = (r.f() * w as f32, r.f() * h as f32, 6.0 + r.f() * 24.0, 1.0 + r.f() * 3.0);
            rect(&mut cv, x, y, rw, rh, c);
        }
    }
    if kind == "plane" {
        let cols = [rgba(180.0, 170.0, 120.0, 0.6), rgba(110.0, 110.0, 90.0, 0.5), rgba(200.0, 195.0, 170.0, 0.5)];
        for i in 0..40 {
            let mut p = Path::new(Tf::ID);
            let (x, y, rx, ry, a) = (r.f() * w as f32, r.f() * h as f32, 6.0 + r.f() * 16.0, 8.0 + r.f() * 20.0, r.f() * 3.0);
            p.ellipse(x, y, rx, ry, a);
            cv.fill(&p.subs, &Paint::Solid(cols[i % 3]), false);
        }
    }
    if kind == "cherry" {
        for _ in 0..50 {
            let (x, y, rw) = (r.f() * w as f32, r.f() * h as f32, 10.0 + r.f() * 16.0);
            rect(&mut cv, x, y, rw, 1.5, rgba(30.0, 20.0, 18.0, 0.6));
        }
    }
    if kind == "palm" {
        let mut y = 0;
        while y < h {
            let (a, b) = (y as f32 + (r.f() - 0.5) * 3.0, y as f32 + (r.f() - 0.5) * 3.0);
            cv.line([0.0, a], [w as f32, b], 2.0, rgba(30.0, 20.0, 10.0, 0.55));
            y += 10;
        }
    }
    let red = red_of(&cv.px);
    let crop: Vec<f32> = (0..h).flat_map(|y| red[y * h..y * h + w].to_vec()).collect();
    let mut albedo = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for p in &cv.px[y * h..y * h + w] {
            albedo.extend(p[..3].iter().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            albedo.push(255);
        }
    }
    let mut out = albedo;
    out.extend(normal_from(&crop, w, h, 3.0));
    out
}

/// The bark canvas of a bark `kind` (128 x 256 texels, opaque sRGB): the image its
/// relief is made from, as `barkTextures(kind).map`.
pub fn bark_texture(kind: &str) -> Vec<u8> {
    let t = bark_both(kind);
    t[..t.len() / 2].to_vec()
}

fn paint(shape: &str, side: u32) -> Vec<u8> {
    let n = side as usize;
    let s = side as f32 / 2.0;
    let cv = leaf_canvas(shape, side);
    // The colour behind the outline: the leaves' mean, then their colour blurred outwards.
    let (mut sum, mut cnt) = ([0.0f32; 3], 0.0f32);
    for p in cv.px.iter().step_by(4).filter(|p| p[3] > 200.0 / 255.0) {
        (0..3).for_each(|k| sum[k] += p[k] / p[3]);
        cnt += 1.0;
    }
    let mean = sum.map(|v| v / cnt.max(1.0));
    let mut bg: Vec<[f32; 3]> = vec![mean; n * n];
    for b in [24.0, 12.0, 6.0, 3.0] {
        let bl = blur(&cv.px, n, b * s / 256.0);
        for _ in 0..2 {
            for (g, c) in bg.iter_mut().zip(&bl) {
                *g = [0, 1, 2].map(|k| c[k] + g[k] * (1.0 - c[3]));
            }
        }
    }
    let mut out = Vec::with_capacity(n * n * 4);
    for (p, g) in cv.px.iter().zip(&bg) {
        let c = [0, 1, 2].map(|k| p[k] + g[k] * (1.0 - p[3]));
        out.extend(c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
        out.push((p[3] * 255.0).round().clamp(0.0, 255.0) as u8);
    }
    out
}

/// `groundTexture('lawn')`: 512 texels of short strokes on a grey green, times
/// `tint` (linear), written as sRGB, opaque.
pub fn lawn_texture(tint: [f32; 3]) -> Vec<u8> {
    let n = 512usize;
    let mut cv = Canvas { n, px: vec![[0x8a as f32 / 255.0, 0x9a as f32 / 255.0, 0x70 as f32 / 255.0, 1.0]; n * n], clip: [0.0, 0.0, n as f32, n as f32] };
    let mut r = Rng(5);
    for _ in 0..26000 {
        let v = 110.0 + r.f() * 120.0;
        let (x, y, a) = (r.f() * n as f32, r.f() * n as f32, r.f() * PI);
        cv.line([x, y], [x + a.cos() * 5.0, y + a.sin() * 5.0], 1.0, rgba(v * 0.85, v, v * 0.7, 0.5));
    }
    // The canvas read as linear (as a colour map) times the linear tint, written as sRGB.
    let enc = |v: f32| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    cv.px.iter().flat_map(|p| [enc(p[0] * tint[0]), enc(p[1] * tint[1]), enc(p[2] * tint[2]), 255]).collect()
}

/// A paving finish's height map (256 texels; red = height): the reference's own texture
/// for `soil`, `mulch` and `pitgrass`, read as its bump map.
pub fn pave_height(kind: &str) -> Vec<u8> {
    const S: usize = 256;
    let hex = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    let mut px = vec![[0u8; 3]; S * S];
    let mut r = Rng((kind.len() * 31 + 5) as u32);
    let rect = |px: &mut Vec<[u8; 3]>, x: f32, y: f32, w: f32, h: f32, c: [u8; 3]| {
        for yy in y.floor() as isize..(y + h).ceil() as isize {
            for xx in x.floor() as isize..(x + w).ceil() as isize {
                if xx >= 0 && yy >= 0 && (xx as usize) < S && (yy as usize) < S { px[yy as usize * S + xx as usize] = c; }
            }
        }
    };
    let (base, cols, n, sz): (u32, &[u32], usize, f32) = match kind {
        "mulch" => (0x3e2c1e, &[], 0, 0.0),
        "pitgrass" => (0x3e5228, &[0x4a6230, 0x33461f, 0x56703a, 0x2e3f1c], 6000, 1.8),
        _ => (0x6a5440, &[0x5a4634, 0x7a624a, 0x4e3c2c, 0x866c52], 6000, 2.0),
    };
    px.fill(hex(base));
    if kind == "mulch" {
        // Chips: rotated 5-10 x 1.5-3 px bars.
        for _ in 0..1400 {
            let v = 0.45 + r.f() * 0.55;
            let (cx, cy, a) = (r.f() * S as f32, r.f() * S as f32, r.f() * (314.0 / 100.0));
            let (w, h) = (5.0 + r.f() * 5.0, 1.5 + r.f() * 1.5);
            let c = [(96.0 * v) as u8, (66.0 * v) as u8, (42.0 * v) as u8];
            let (ca, sa) = (a.cos(), a.sin());
            let rad = (w + 3.0).max(h) as isize + 1;
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let (fx, fy) = (dx as f32 + 0.5, dy as f32 + 0.5);
                    let (u, t) = (fx * ca + fy * sa, -fx * sa + fy * ca);
                    if u >= -3.0 && u < w - 3.0 && t >= -1.0 && t < h - 1.0 {
                        let (xx, yy) = ((cx as isize + dx).rem_euclid(S as isize) as usize, (cy as isize + dy).rem_euclid(S as isize) as usize);
                        px[yy * S + xx] = c;
                    }
                }
            }
        }
    } else {
        for _ in 0..n {
            let c = hex(cols[(r.f() * cols.len() as f32) as usize % cols.len()]);
            let (x, y) = (r.f() * S as f32, r.f() * S as f32);
            let (w, h) = (sz * (0.5 + r.f()), sz * (0.5 + r.f()));
            rect(&mut px, x, y, w, h, c);
        }
    }
    px.iter().flat_map(|c| [c[0], c[0], c[0], 255]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pave_heights_have_relief() {
        for k in ["soil", "mulch", "pitgrass"] {
            let t = pave_height(k);
            assert_eq!(t.len(), 256 * 256 * 4);
            let (lo, hi) = t.chunks(4).fold((255, 0), |(a, b), p| (a.min(p[0]), b.max(p[0])));
            assert!(hi - lo > 10, "{k}");
        }
    }

    #[test]
    fn every_shape_has_leaves_and_gaps() {
        for shape in ["oval", "lobed", "heart", "palmate", "narrow", "fan", "round", "compound", "needle", "scale", "blade", "frond", "broad", "thick", "leaflet", "plume", "petal"] {
            let t = leaf_texture(shape, 128);
            let solid = t.chunks(4).filter(|p| p[3] > 128).count();
            assert!(solid > 128 && solid < 128 * 128 * 9 / 10, "{shape}: {solid}");
        }
    }

    #[test]
    fn normal_maps_lean_where_the_canvas_changes() {
        let n = leaf_normal("oval", 128, None);
        assert_eq!(n.len(), 128 * 128 * 4);
        assert!(n.chunks(4).any(|p| p[0].abs_diff(128) > 30), "edges lean");
        assert!(n.chunks(4).filter(|p| p[0].abs_diff(127) <= 1 && p[1].abs_diff(127) <= 1).count() > 128 * 128 / 4, "flat inside and outside");
        for k in ["brown", "white", "plane", "cherry", "palm", "green"] {
            let b = bark_normal(k);
            assert_eq!(b.len(), 128 * 256 * 4);
            assert!(b.chunks(4).any(|p| p[0].abs_diff(128) > 10 || p[1].abs_diff(128) > 10), "{k}: relief");
        }
    }
}
