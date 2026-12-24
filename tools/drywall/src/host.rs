// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drawing of a drywall wall over the wall's own (kind `host:wall`): studs and tracks as
//! boxes in 3D, stud symbols in the plan cut (C at fine, rectangles at medium), the frame and
//! the outer board joints of side A in sections and elevations (wall plane: along, up).

use crate::geom::{self, Stud, StudKind, WallShape};
use crate::system::{DrywallSpec, FrameKind, Side};
use serde_json::Value;

/// Stud flange width along the wall (m).
pub const FLANGE: f64 = 0.05;
/// Steel thickness drawn (m).
pub const STEEL: f64 = 0.0006;
/// Height of the plan cut above the base (m).
pub const CUT: f64 = 1.2;

/// Where the wall stands: axis start, direction, the exterior normal, half width, base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub a: [f64; 2],
    pub dir: [f64; 2],
    pub ext: [f64; 2],
    pub half: f64,
    pub z0: f64,
}

impl Frame {
    /// From the host's shape JSON (`axis`, `half`, `ext`, `z0`).
    pub fn of(v: &Value) -> Option<Frame> {
        let p = |q: &Value| Some([q[0].as_f64()?, q[1].as_f64()?]);
        let (a, b) = (p(&v["axis"][0])?, p(&v["axis"][1])?);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        let dir = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        let s = v["ext"].as_f64().unwrap_or(1.0);
        Some(Frame { a, dir, ext: [-dir[1] * s, dir[0] * s], half: v["half"].as_f64()?, z0: v["z0"].as_f64().unwrap_or(0.0) })
    }
    /// Plan point `x` along the axis, `y` in from the exterior face.
    pub fn plan(&self, x: f64, y: f64) -> [f64; 2] {
        let o = self.half - y;
        [self.a[0] + self.dir[0] * x + self.ext[0] * o, self.a[1] + self.dir[1] * x + self.ext[1] * o]
    }
}

/// The across band (from the exterior face, m) of each frame's studs.
pub fn bands(spec: &DrywallSpec) -> Vec<(f64, f64)> {
    let a = geom::side_t(spec, Side::A) / 1000.0;
    let p = spec.prof / 1000.0;
    match spec.frame {
        FrameKind::Staggered => vec![(a, a + p), (a + 0.025, a + 0.025 + p)],
        _ => (0..spec.frame.count()).map(|i| {
            let mid = if spec.frame == FrameKind::Triple && i == 2 { 0.0125 } else { 0.0 };
            let y = a + i as f64 * (p + spec.gap / 1000.0) + mid;
            (y, y + p)
        }).collect(),
    }
}

/// An axis-aligned box in the wall's frame: along `x0..x1`, across `y0..y1`, up `z0..z1`, as a
/// 12-float transform of the unit cube.
pub fn box_xf(f: &Frame, x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> Vec<f32> {
    let o = f.plan(x.0, y.0);
    let (sx, sy, sz) = (x.1 - x.0, y.1 - y.0, z.1 - z.0);
    // Columns: along (dir), across inward (-ext), up.
    let ax = [f.dir[0] * sx, f.dir[1] * sx, 0.0];
    let ay = [-f.ext[0] * sy, -f.ext[1] * sy, 0.0];
    [ax[0], ay[0], 0.0, o[0], ax[1], ay[1], 0.0, o[1], 0.0, 0.0, sz, f.z0 + z.0].iter().map(|v| *v as f32).collect()
}

fn studs_at(spec: &DrywallSpec, w: &WallShape) -> Vec<(usize, Stud)> {
    geom::frames(spec, w, &[]).into_iter().enumerate().flat_map(|(i, f)| f.into_iter().map(move |s| (i, s))).collect()
}

/// The stud and track boxes (transforms of the unit cube).
pub fn boxes(spec: &DrywallSpec, w: &WallShape, f: &Frame) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
    let bands = bands(spec);
    let studs = studs_at(spec, w)
        .into_iter()
        .map(|(i, s)| box_xf(f, (s.x - FLANGE / 2.0, s.x + FLANGE / 2.0), bands[i], (s.y0, s.y1)))
        .collect();
    let mut tracks = Vec::new();
    for b in &bands {
        for t in geom::tracks(w) {
            if (t.a[1] - t.b[1]).abs() > 1e-6 {
                continue;
            }
            let (x0, x1) = (t.a[0].min(t.b[0]), t.a[0].max(t.b[0]));
            let y = t.a[1];
            let z = if y < 0.01 { (0.0, 0.01) } else { (y - 0.01, y) };
            tracks.push(box_xf(f, (x0, x1), *b, z));
        }
    }
    (studs, tracks)
}

/// The plan cut's stud outlines: a C at fine, a rectangle at medium, none at coarse.
pub fn plan_lines(spec: &DrywallSpec, w: &WallShape, f: &Frame, fine: bool) -> Vec<Vec<[f64; 2]>> {
    let bands = bands(spec);
    let mut out = Vec::new();
    for (i, s) in studs_at(spec, w).into_iter().filter(|(_, s)| s.y0 <= CUT && CUT <= s.y1) {
        let (y0, y1) = bands[i];
        let (x0, x1) = (s.x - FLANGE / 2.0, s.x + FLANGE / 2.0);
        let open = if s.kind == StudKind::Jamb { 1.0 } else { -1.0 };
        let pts: Vec<[f64; 2]> = if fine {
            // A C open towards the door at a jamb, else towards the wall's end.
            let (xa, xb) = if open > 0.0 { (x1, x0) } else { (x0, x1) };
            let t = 0.004 * if xb > xa { 1.0 } else { -1.0 };
            vec![[xa, y0], [xb, y0], [xb, y1], [xa, y1], [xa, y1 - 0.004], [xb - t, y1 - 0.004], [xb - t, y0 + 0.004], [xa, y0 + 0.004]]
        } else {
            vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
        };
        out.push(pts.into_iter().map(|q| f.plan(q[0], q[1])).collect());
    }
    out
}

/// Board colours (JS `BOARD_COL`), linear 0..1.
pub fn board_col(board: &str) -> (f32, f32, f32) {
    let h = match board {
        "GKI" => 0x9cc9a8,
        "GKF" => 0xe6a0a0,
        "GKFI" => 0xd9a6c9,
        "Acoustic" => 0x9fb6e0,
        "High hardness" => 0xc7b28f,
        _ => 0xd9d4c7,
    };
    (((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0)
}

/// The wool cells between the first frame's studs (JS `renderElev` wool cells).
pub fn wool_cells(spec: &DrywallSpec, w: &WallShape) -> Vec<Vec<[f64; 2]>> {
    let f0 = geom::frames(spec, w, &[]).into_iter().next().unwrap_or_default();
    let o = w.outer_pts();
    let mut out = Vec::new();
    for p in f0.windows(2) {
        let (a, b) = (p[0], p[1]);
        if b.x - a.x < 0.05 {
            continue;
        }
        let door = w.doors.iter().find(|d| a.x >= d.x - 0.01 && b.x <= d.x + d.w + 0.01);
        let y0 = door.map_or(0.0, |d| d.h);
        let c = geom::clip_slab(&o, a.x + 0.02, b.x - 0.02, y0 + 0.02);
        if c.len() > 2 {
            out.push(c);
        }
    }
    out
}

/// The wool hatch of a cell: waves across it every 0.1 m (a `wool` pattern).
fn wool_hatch(c: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    let (x0, x1) = c.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[0]), m.1.max(q[0])));
    let (y0, y1) = c.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[1]), m.1.max(q[1])));
    let mut out = Vec::new();
    let mut y = y0 + 0.05;
    while y < y1 - 0.03 {
        let n = ((x1 - x0) / 0.025).ceil().max(2.0) as usize;
        let line: Vec<[f64; 2]> = (0..=n).map(|i| {
            let x = x0 + (x1 - x0) * i as f64 / n as f64;
            [x, y + 0.02 * ((x - x0) / 0.05 * std::f64::consts::PI).sin()]
        }).collect();
        if geom::v_int(x0 + 1e-3, &[c.to_vec()]).iter().any(|(a, b)| y >= *a && y <= *b) && geom::v_int(x1 - 1e-3, &[c.to_vec()]).iter().any(|(a, b)| y >= *a && y <= *b) {
            out.push(line);
        }
        y += 0.1;
    }
    out
}

/// The board pieces of layer key `show` ("A1", "B2"; else the outermost of A), with their board (JS `layerList`).
pub fn shown_boards(spec: &DrywallSpec, w: &WallShape, show: &str) -> (String, Vec<geom::Piece>) {
    let (side, i) = match show.as_bytes() {
        [b'B', d] => (Side::B, (d - b'1') as usize),
        [b'A', d] => (Side::A, (d - b'1') as usize),
        _ => (Side::A, usize::MAX),
    };
    let on: Vec<_> = spec.layers.iter().filter(|l| l.side == side).collect();
    let i = i.min(on.len().saturating_sub(1));
    on.get(i).map_or((String::new(), Vec::new()), |l| (l.board.clone(), geom::boards(spec, l, i, w)))
}

/// A drawn line: its points, whether it is closed, and its fill colour.
pub type Fill2 = (Vec<[f64; 2]>, bool, Option<(f32, f32, f32)>);
/// A section line in 3D: points, closed, fill colour and line weight.
pub type Fill3 = (Vec<[f64; 3]>, bool, Option<(f32, f32, f32)>, u8);

/// The elevation (wall plane, along and up, JS `renderElev`): studs and tracks; at fine the wool
/// hatch in the cells, or with a board layout chosen that layer's pieces filled with its colour.
pub fn elevation_lines(spec: &DrywallSpec, w: &WallShape, fine: bool) -> Vec<Fill2> {
    let mut out: Vec<Fill2> = Vec::new();
    if fine && !spec.show.is_empty() {
        let (board, pcs) = shown_boards(spec, w, &spec.show);
        for p in pcs {
            out.push((p.pts.clone(), true, Some(board_col(&board))));
        }
    } else if fine && spec.wool > 0.0 {
        for c in wool_cells(spec, w) {
            out.extend(wool_hatch(&c).into_iter().map(|l| (l, false, None)));
        }
    }
    out.extend(studs_at(spec, w).into_iter().filter(|(i, _)| *i == 0).map(|(_, s)| {
        let fill = match s.kind {
            StudKind::Jamb => Some((0.88, 0.63, 0.25)),
            StudKind::Cripple => Some((0.56, 0.70, 0.85)),
            _ => None,
        };
        (vec![[s.x - FLANGE / 2.0, s.y0], [s.x + FLANGE / 2.0, s.y0], [s.x + FLANGE / 2.0, s.y1], [s.x - FLANGE / 2.0, s.y1]], true, fill)
    }));
    for t in geom::tracks(w) {
        out.push((vec![t.a, t.b], false, None));
    }
    out
}

/// The board and wool boxes in 3D at fine (JS `renderIso`): side B's first layer whole, side A's
/// first layer only on the wall's last third (cut away to show the frame), wool in the cavity.
pub fn board_boxes(spec: &DrywallSpec, w: &WallShape, f: &Frame) -> Vec<(String, Vec<f32>)> {
    let mut out = Vec::new();
    let ta = geom::side_t(spec, Side::A) / 1000.0;
    let total = geom::thickness(spec) / 1000.0;
    for side in [Side::A, Side::B] {
        let Some(l) = spec.layers.iter().find(|l| l.side == side) else { continue };
        let t = l.t / 1000.0;
        let y = if side == Side::A { (ta - t, ta) } else { (total - geom::side_t(spec, Side::B) / 1000.0, total - geom::side_t(spec, Side::B) / 1000.0 + t) };
        for p in geom::boards(spec, l, 0, w) {
            if side == Side::A && p.x < w.l * 0.66 - 0.01 {
                continue;
            }
            out.push((l.board.clone(), box_xf(f, (p.x, p.x + p.w), y, (p.y, p.y + p.h))));
        }
    }
    if spec.wool > 0.0 {
        let b = bands(spec)[0];
        let mid = (b.0 + b.1) / 2.0;
        let half = (spec.wool / 2000.0).min((b.1 - b.0) / 2.0);
        for c in wool_cells(spec, w) {
            let (x0, x1) = c.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[0]), m.1.max(q[0])));
            let (y0, y1) = c.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[1]), m.1.max(q[1])));
            out.push(("wool".into(), box_xf(f, (x0, x1), (mid - half, mid + half), (y0, y1))));
        }
    }
    out
}

/// The across boundaries (m from the exterior face) of the layers, A outer first (JS `bands`).
pub fn band_edges(spec: &DrywallSpec) -> Vec<f64> {
    let mut t: Vec<f64> = spec.layers.iter().filter(|l| l.side == Side::A).rev().map(|l| l.t).collect();
    let n = spec.frame.count();
    if spec.frame == FrameKind::Staggered {
        t.push(spec.prof + 25.0);
    } else {
        for i in 0..n {
            t.push(spec.prof);
            if i + 1 < n {
                if spec.frame == FrameKind::Triple && i == 0 {
                    t.push(12.5);
                }
                t.push(spec.gap);
            }
        }
    }
    t.extend(spec.layers.iter().filter(|l| l.side == Side::B).map(|l| l.t));
    let mut y = 0.0;
    let mut out = vec![0.0];
    for v in t {
        y += v / 1000.0;
        out.push(y);
    }
    out
}


/// The board pieces' numbers on a board layout (JS `renderElev`: key-number and size), each in the
/// widest free bay of its piece between studs, the size on a second line.
pub fn board_labels(spec: &DrywallSpec, w: &WallShape) -> Vec<([f64; 2], String)> {
    if spec.show.is_empty() {
        return Vec::new();
    }
    let (_, pcs) = shown_boards(spec, w, &spec.show);
    let studs: Vec<f64> = studs_at(spec, w).into_iter().filter(|(i, _)| *i == 0).map(|(_, s)| s.x).collect();
    let mut out = Vec::new();
    for (n, p) in pcs.iter().enumerate() {
        let (a, b) = (p.x, p.x + p.w);
        let mut xs: Vec<f64> = studs.iter().copied().filter(|x| *x > a && *x < b).collect();
        xs.insert(0, a);
        xs.push(b);
        let (l, r) = xs.windows(2).map(|q| (q[0], q[1])).max_by(|u, v| (u.1 - u.0).total_cmp(&(v.1 - v.0))).unwrap_or((a, b));
        let x = (l + r) / 2.0;
        let y = p.y + p.h.min(2.0) / 2.0;
        out.push(([x, y + 0.08], format!("{}-{}", spec.show, n + 1)));
        if p.w >= 0.45 {
            out.push(([x, y - 0.08], format!("{}×{}", (p.w * 1000.0).round(), (p.h * 1000.0).round())));
        }
    }
    out
}


/// The plan cut's layers at fine (JS `renderPlan`): each board layer filled with its colour and the
/// cavity's wool as a wave, on the wall's runs at the cut height (doors cut them).
pub fn plan_fills(spec: &DrywallSpec, w: &WallShape, f: &Frame) -> Vec<Fill2> {
    let e = band_edges(spec);
    let a: Vec<_> = spec.layers.iter().filter(|l| l.side == Side::A).rev().collect();
    let b: Vec<_> = spec.layers.iter().filter(|l| l.side == Side::B).collect();
    let n = e.len() - 1;
    // Runs along the wall at the cut: inside the outline, out of the doors.
    let mut runs = vec![(w.x_min(), w.x_max())];
    for d in &w.doors {
        runs = runs.into_iter().flat_map(|(p, q)| [(p, q.min(d.x)), (p.max(d.x + d.w), q)]).filter(|(p, q)| q - p > 1e-3).collect();
    }
    let mut out = Vec::new();
    for (x0, x1) in runs {
        let rect = |y0: f64, y1: f64| vec![f.plan(x0, y0), f.plan(x1, y0), f.plan(x1, y1), f.plan(x0, y1)];
        for (i, l) in a.iter().enumerate() {
            out.push((rect(e[i], e[i + 1]), true, Some(board_col(&l.board))));
        }
        for (k, l) in b.iter().enumerate() {
            let i = n - b.len() + k;
            out.push((rect(e[i], e[i + 1]), true, Some(board_col(&l.board))));
        }
        if spec.wool > 0.0 && n > a.len() + b.len() {
            let (y0, y1) = (e[a.len()], e[n - b.len()]);
            let (mid, amp) = ((y0 + y1) / 2.0, (y1 - y0) * 0.3);
            let steps = ((x1 - x0) / 0.025).ceil().max(2.0) as usize;
            let wave = (0..=steps).map(|i| {
                let x = x0 + (x1 - x0) * i as f64 / steps as f64;
                f.plan(x, mid + amp * ((x - x0) / 0.05 * std::f64::consts::PI).sin())
            }).collect();
            out.push((wave, false, None));
        }
    }
    out
}

/// The section's bands (JS `renderSec`): boards filled with their colour, the cavity's wool as a hatch,
/// at fine the U tracks top and bottom and the seal tape under the wall; drawn across the wall at mid length.
pub fn section_fills(spec: &DrywallSpec, w: &WallShape, f: &Frame, fine: bool) -> Vec<Fill3> {
    let top = w.outer_pts().iter().map(|q| q[1]).fold(0.0, f64::max);
    let x = w.l / 2.0;
    let p = |y: f64, z: f64| {
        let q = f.plan(x, y);
        [q[0], q[1], f.z0 + z]
    };
    let e = band_edges(spec);
    let a: Vec<_> = spec.layers.iter().filter(|l| l.side == Side::A).rev().collect();
    let b: Vec<_> = spec.layers.iter().filter(|l| l.side == Side::B).collect();
    let n = e.len() - 1;
    let rect = |y0: f64, y1: f64, z0: f64, z1: f64| vec![p(y0, z0), p(y1, z0), p(y1, z1), p(y0, z1)];
    let mut out = Vec::new();
    for (i, l) in a.iter().enumerate() {
        out.push((rect(e[i], e[i + 1], 0.0, top), true, Some(board_col(&l.board)), 1));
    }
    for (k, l) in b.iter().enumerate() {
        let i = n - b.len() + k;
        out.push((rect(e[i], e[i + 1], 0.0, top), true, Some(board_col(&l.board)), 1));
    }
    let (y0, y1) = (e[a.len()], e[n - b.len()]);
    if spec.wool > 0.0 && y1 > y0 {
        // Wool hatch: diagonals every 50 mm up the cavity.
        let mut z = 0.0;
        while z < top {
            out.push((vec![p(y0, z), p(y1, (z + (y1 - y0)).min(top))], false, None, 1));
            z += 0.05;
        }
    }
    if fine {
        let u = 0.012;
        for i in a.len()..n - b.len() {
            let (c0, c1) = (e[i], e[i + 1]);
            if c1 - c0 < 0.03 {
                continue;
            }
            out.push((vec![p(c0, u), p(c0, 0.0), p(c1, 0.0), p(c1, u)], false, None, 3));
            out.push((vec![p(c0, top - u), p(c0, top), p(c1, top), p(c1, top - u)], false, None, 3));
        }
        out.push((vec![p(e[0] - 0.01, -0.003), p(e[n] + 0.01, -0.003)], false, Some((0.85, 0.3, 0.1)), 3));
    }
    out
}
