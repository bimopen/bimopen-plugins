// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The frame and the board pieces of a drywall wall in its own plane (x along the wall from its
//! start, y up from its base, m), ported from the approved mockup: studs trimmed to the outline
//! and split at holes and doors, a track on every non-vertical edge, board strips cut to the
//! outline, guillotine packing into full boards.

use crate::system::{DrywallSpec, FrameKind, Justify, Side};

/// A point in the wall's plane.
pub type P = [f64; 2];

/// A door: an opening standing on the base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    /// Start along the wall, width and height (m).
    pub x: f64,
    /// Width (m).
    pub w: f64,
    /// Height (m).
    pub h: f64,
}

/// The wall's outline in its plane: length, height, outer loop, holes and doors.
#[derive(Clone, Debug, PartialEq)]
pub struct WallShape {
    /// Length along the axis (m).
    pub l: f64,
    /// Height of the unedited wall (m).
    pub h: f64,
    /// The edited outline (none: the rectangle `l × h`).
    pub outer: Option<Vec<P>>,
    /// Holes (the profile's and the openings above the base).
    pub holes: Vec<Vec<P>>,
    /// Doors.
    pub doors: Vec<Door>,
    /// Walls meeting it (JS `S.junc`): distance along it and `true` at an end (L), else a T.
    pub joins: Vec<(f64, bool)>,
    /// Grid lines (studs) added by the curtain-grid commands (m along).
    pub added: Vec<f64>,
    /// Pattern studs removed by them (mm along, as JS `S.removed`).
    pub removed: Vec<i64>,
    /// Stud segments cut away (`curtainsegment`): the stud's position and a point on the piece (m).
    pub cuts: Vec<(f64, f64)>,
    /// Stud lines given another profile (`mullion` with a type name, JS `CMD.stud`).
    pub profiles: Vec<(f64, String)>,
}

impl WallShape {
    /// A plain wall `l × h`.
    pub fn rect(l: f64, h: f64) -> Self {
        WallShape { l, h, outer: None, holes: Vec::new(), doors: Vec::new(), joins: Vec::new(), added: Vec::new(), removed: Vec::new(), cuts: Vec::new(), profiles: Vec::new() }
    }
}

/// What a stud is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StudKind {
    /// A pattern stud.
    Stud,
    /// An end stud (wall end or vertical outline edge).
    End,
    /// A short stud above a door.
    Cripple,
    /// A door jamb.
    Jamb,
}

/// A stud: its line and extent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stud {
    /// Position along the wall (m).
    pub x: f64,
    /// Bottom (m).
    pub y0: f64,
    /// Top (m).
    pub y1: f64,
    /// What it is.
    pub kind: StudKind,
}

/// What a track runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    /// Along the base.
    Floor,
    /// Along the top.
    Ceiling,
    /// Above a door.
    Header,
    /// Around a hole.
    Hole,
}

/// A track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// Start.
    pub a: P,
    /// End.
    pub b: P,
    /// What it runs along.
    pub kind: TrackKind,
}

impl Track {
    /// Its length (m).
    pub fn len(&self) -> f64 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }
}

/// A board piece: its strip, bounding size and net area.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Strip start (m).
    pub x: f64,
    /// Bottom of its bounds (m).
    pub y: f64,
    /// Strip width (m).
    pub w: f64,
    /// Height of its bounds (m).
    pub h: f64,
    /// Its outline.
    pub pts: Vec<P>,
    /// Net area, holes cut out (m²).
    pub area: f64,
}

/// Signed area.
pub fn area_of(p: &[P]) -> f64 {
    (0..p.len()).map(|i| {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        q[0] * r[1] - r[0] * q[1]
    }).sum::<f64>()
        / 2.0
}
fn ccw(p: Vec<P>) -> Vec<P> {
    if area_of(&p) < 0.0 { p.into_iter().rev().collect() } else { p }
}
fn cw(p: &[P]) -> Vec<P> {
    if area_of(p) > 0.0 { p.iter().rev().copied().collect() } else { p.to_vec() }
}
fn bbox(p: &[P]) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for q in p {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    (x0, y0, x1 - x0, y1 - y0)
}
fn edges(p: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()]))
}

impl WallShape {
    /// The outer loop, counter-clockwise.
    pub fn outer_pts(&self) -> Vec<P> {
        ccw(self.outer.clone().unwrap_or_else(|| vec![[0.0, 0.0], [self.l, 0.0], [self.l, self.h], [0.0, self.h]]))
    }
    /// The holes, clockwise.
    pub fn holes_of(&self) -> Vec<Vec<P>> {
        self.holes.iter().map(|h| cw(h)).collect()
    }
    pub fn x_min(&self) -> f64 {
        bbox(&self.outer_pts()).0
    }
    pub fn x_max(&self) -> f64 {
        let b = bbox(&self.outer_pts());
        b.0 + b.2
    }
    /// The top of the outline at `x`.
    pub fn top_at(&self, x: f64) -> f64 {
        let iv = v_int(x.max(self.x_min() + 1e-4).min(self.x_max() - 1e-4), &[self.outer_pts()]);
        iv.last().map_or(self.h, |i| i.1)
    }
    /// Gross area of the outline (m²).
    pub fn gross_area(&self) -> f64 {
        area_of(&self.outer_pts()).abs()
    }
    /// Net area: doors and holes taken away (m²).
    pub fn net_area(&self) -> f64 {
        self.gross_area() - self.doors.iter().map(|d| d.w * d.h).sum::<f64>() - self.holes_of().iter().map(|h| area_of(h).abs()).sum::<f64>()
    }
}

fn door_poly(d: &Door) -> Vec<P> {
    vec![[d.x, -0.001], [d.x + d.w, -0.001], [d.x + d.w, d.h], [d.x, d.h]]
}

/// Inside intervals of the vertical line `x` across the polygons (even-odd).
pub fn v_int(x: f64, polys: &[Vec<P>]) -> Vec<(f64, f64)> {
    let mut ys = Vec::new();
    for p in polys {
        for (a, b) in edges(p) {
            if (a[0] <= x) != (b[0] <= x) {
                ys.push(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]));
            }
        }
    }
    ys.sort_by(f64::total_cmp);
    ys.chunks_exact(2).filter(|c| c[1] - c[0] > 0.02).map(|c| (c[0], c[1])).collect()
}

fn pattern_start(spec: &DrywallSpec, l: f64) -> f64 {
    let s = spec.spacing / 1000.0;
    match spec.just {
        Justify::Start => 0.0,
        Justify::End => l % s,
        Justify::Centre => (l % s) / 2.0,
    }
}

/// The studs of one frame shifted by `off` (m), sorted by position.
pub fn studs(spec: &DrywallSpec, w: &WallShape, off: f64, removed: &[i64]) -> Vec<Stud> {
    let (o, hs) = (w.outer_pts(), w.holes_of());
    let mut polys = vec![o.clone()];
    polys.extend(hs.iter().cloned());
    let mut out = Vec::new();
    let put = |out: &mut Vec<Stud>, x: f64, kind: Option<StudKind>, polys: &[Vec<P>]| {
        for (a, b) in v_int(x, polys) {
            let kind = kind.unwrap_or_else(|| if w.doors.iter().any(|d| x > d.x && x < d.x + d.w && a >= d.h - 0.01) { StudKind::Cripple } else { StudKind::Stud });
            out.push(Stud { x, y0: a + 0.01, y1: b - 0.01, kind });
        }
    };
    let (a, b) = (w.x_min(), w.x_max());
    put(&mut out, a + 0.025, Some(StudKind::End), &polys);
    put(&mut out, b - 0.025, Some(StudKind::End), &polys);
    for (p, q) in edges(&o) {
        if (p[0] - q[0]).abs() < 1e-6 && p[0] > a + 0.05 && p[0] < b - 0.05 {
            put(&mut out, p[0] + if q[1] > p[1] { -0.025 } else { 0.025 }, Some(StudKind::End), &polys);
        }
    }
    let s = spec.spacing / 1000.0;
    let start = pattern_start(spec, w.l);
    let mut with_doors = polys.clone();
    with_doors.extend(w.doors.iter().map(door_poly));
    let mut x = start + off + ((a - start - off) / s).ceil() * s;
    while x < b - 0.02 {
        let near_door = w.doors.iter().any(|d| (x > d.x - 0.06 && x < d.x + 0.05) || (x > d.x + d.w - 0.05 && x < d.x + d.w + 0.06));
        let mm = (x * 1000.0).round() as i64;
        if !(x < a + 0.02 || near_door || removed.contains(&mm) || w.removed.contains(&mm)) {
            put(&mut out, x, None, &with_doors);
        }
        x += s;
    }
    for &x in &w.added {
        put(&mut out, x, None, &with_doors);
    }
    // JS `renderPlan` junction: a corner stud beside the end stud at an L, an attachment stud at a T.
    for &(s, end) in &w.joins {
        let x = if !end { s } else if s < w.l / 2.0 { a + 0.075 } else { b - 0.075 };
        put(&mut out, x, Some(StudKind::End), &polys);
    }
    for d in &w.doors {
        put(&mut out, d.x, Some(StudKind::Jamb), &polys);
        put(&mut out, d.x + d.w, Some(StudKind::Jamb), &polys);
    }
    // JS `CMD.seg`: a stud piece cut away where a segment was removed.
    out.retain(|st| !w.cuts.iter().any(|&(at, along)| (st.x - at).abs() < 0.01 && along >= st.y0 - 0.01 && along <= st.y1 + 0.01));
    out.sort_by(|p, q| p.x.total_cmp(&q.x).then(p.y0.total_cmp(&q.y0)));
    out
}

/// The studs of every frame (a staggered second frame is shifted half a spacing).
pub fn frames(spec: &DrywallSpec, w: &WallShape, removed: &[i64]) -> Vec<Vec<Stud>> {
    (0..spec.frame.count())
        .map(|i| studs(spec, w, if spec.frame == FrameKind::Staggered && i == 1 { spec.spacing / 2000.0 } else { 0.0 }, removed))
        .collect()
}

/// The tracks: a header above each door, one along every non-vertical edge of the outline and
/// of the holes; doors cut the floor track.
pub fn tracks(w: &WallShape) -> Vec<Track> {
    let mut t: Vec<Track> = w.doors.iter().map(|d| Track { a: [d.x - 0.15, d.h], b: [d.x + d.w + 0.15, d.h], kind: TrackKind::Header }).collect();
    let mut add = |p: P, q: P, kind: TrackKind| {
        if (q[0] - p[0]).abs() < 1e-6 {
            return;
        }
        if kind == TrackKind::Floor && p[1].abs() < 1e-6 && q[1].abs() < 1e-6 {
            let (l, r) = (p[0].min(q[0]), p[0].max(q[0]));
            let mut cuts: Vec<(f64, f64)> = w.doors.iter().map(|d| (d.x, d.x + d.w)).collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut u = l;
            for (c0, c1) in cuts {
                let v = r.min(c0);
                if v - u > 1e-6 {
                    t.push(Track { a: [u, 0.0], b: [v, 0.0], kind });
                }
                u = u.max(c1);
            }
            if r - u > 1e-6 {
                t.push(Track { a: [u, 0.0], b: [r, 0.0], kind });
            }
            return;
        }
        t.push(Track { a: p, b: q, kind });
    };
    for (p, q) in edges(&w.outer_pts()) {
        add(p, q, if q[0] > p[0] { TrackKind::Floor } else { TrackKind::Ceiling });
    }
    for h in w.holes_of() {
        for (p, q) in edges(&h) {
            add(p, q, TrackKind::Hole);
        }
    }
    t
}

/// Sutherland–Hodgman against `f(q) >= 0` (`f` linear).
fn clip_half(p: &[P], f: impl Fn(P) -> f64) -> Vec<P> {
    let mut out = Vec::new();
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (fa, fb) = (f(a), f(b));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            let u = fa / (fa - fb);
            out.push([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]);
        }
    }
    out
}
pub fn clip_slab(p: &[P], a: f64, b: f64, y: f64) -> Vec<P> {
    clip_half(&clip_half(&clip_half(p, |q| q[0] - a), |q| b - q[0]), |q| q[1] - y)
}

/// The outline inside the strip `a..b` above `y`, holes cut out.
fn piece(w: &WallShape, a: f64, b: f64, y: f64) -> Option<Piece> {
    let pts = clip_slab(&w.outer_pts(), a, b, y);
    if pts.len() < 3 || area_of(&pts).abs() < 1e-4 {
        return None;
    }
    let cuts: f64 = w.holes_of().iter().map(|h| clip_slab(h, a, b, y)).filter(|c| c.len() > 2 && area_of(c).abs() > 1e-5).map(|c| area_of(&c).abs()).sum();
    let bb = bbox(&pts);
    Some(Piece { x: a, y: bb.1, w: b - a, h: bb.3, area: area_of(&pts).abs() - cuts, pts })
}

/// The board pieces of `layer` (its index on its side `idx`): strips of the board width, the
/// joints staggered by layer and by side, cut to the outline, above the doors.
pub fn boards(spec: &DrywallSpec, layer: &crate::system::BoardLayer, idx: usize, w: &WallShape) -> Vec<Piece> {
    let (bw, s) = (layer.w / 1000.0, spec.spacing / 1000.0);
    let (a0, b0) = (w.x_min(), w.x_max());
    let stagger = if (bw / s - (bw / s).round()).abs() < 1e-6 { s } else { bw / 2.0 };
    let off = ((idx + usize::from(layer.side == Side::B)) % 2) as f64 * stagger;
    let mut edges = vec![a0];
    let mut x = a0 + if off > 0.0 { off } else { bw };
    while x < b0 - 0.01 {
        edges.push(x);
        x += bw;
    }
    edges.push(b0);
    let mut pcs = Vec::new();
    for e in edges.windows(2) {
        let (a, b) = (e[0], e[1]);
        // Break the strip at the doors: above a door the piece starts at its head.
        let mut cuts: Vec<f64> = vec![a, b];
        for d in &w.doors {
            for c in [d.x, d.x + d.w] {
                if c > a + 0.001 && c < b - 0.001 {
                    cuts.push(c);
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        for c in cuts.windows(2) {
            let (u, v) = (c[0], c[1]);
            let mid = (u + v) / 2.0;
            let y = w.doors.iter().find(|d| mid > d.x && mid < d.x + d.w).map_or(-1.0, |d| d.h);
            pcs.extend(piece(w, u, v, y));
        }
    }
    pcs
}

/// Guillotine packing: the full boards `bw × bl` the pieces take (offcuts ≥ 0.3 m reused).
pub fn pack(pcs: &[Piece], bw: f64, bl: f64) -> usize {
    let mut sorted: Vec<&Piece> = pcs.iter().collect();
    sorted.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    let mut bins: Vec<Vec<(f64, f64)>> = Vec::new();
    for p in sorted {
        let mut put = false;
        for bin in bins.iter_mut() {
            if let Some(fi) = bin.iter().position(|f| f.0 >= p.w - 1e-6 && f.1 >= p.h - 1e-6) {
                let f = bin.remove(fi);
                if f.0 - p.w >= 0.3 {
                    bin.push((f.0 - p.w, f.1));
                }
                if f.1 - p.h >= 0.3 {
                    bin.push((p.w, f.1 - p.h));
                }
                put = true;
                break;
            }
        }
        if !put {
            let mut bin = Vec::new();
            if bw - p.w >= 0.3 {
                bin.push((bw - p.w, bl));
            }
            if bl - p.h >= 0.3 {
                bin.push((p.w, bl - p.h));
            }
            bins.push(bin);
        }
    }
    bins.len()
}

/// Frame depth (mm).
pub fn depth(spec: &DrywallSpec) -> f64 {
    let n = spec.frame.count() as f64;
    match spec.frame {
        FrameKind::Staggered => spec.prof + 25.0,
        _ => spec.prof * n + spec.gap * (n - 1.0) + if spec.frame == FrameKind::Triple { 12.5 } else { 0.0 },
    }
}

/// Board thickness of one side (mm).
pub fn side_t(spec: &DrywallSpec, side: Side) -> f64 {
    spec.layers.iter().filter(|l| l.side == side).map(|l| l.t).sum()
}

/// Whole thickness (mm).
pub fn thickness(spec: &DrywallSpec) -> f64 {
    depth(spec) + side_t(spec, Side::A) + side_t(spec, Side::B)
}
