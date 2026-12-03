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

/// The elevation (wall plane, along and up): studs and tracks, and at fine the joints of the
/// outermost board layer of side A.
pub fn elevation_lines(spec: &DrywallSpec, w: &WallShape, fine: bool) -> Vec<(Vec<[f64; 2]>, bool)> {
    let mut out: Vec<(Vec<[f64; 2]>, bool)> = studs_at(spec, w)
        .into_iter()
        .filter(|(i, _)| *i == 0)
        .map(|(_, s)| (vec![[s.x - FLANGE / 2.0, s.y0], [s.x + FLANGE / 2.0, s.y0], [s.x + FLANGE / 2.0, s.y1], [s.x - FLANGE / 2.0, s.y1]], true))
        .collect();
    for t in geom::tracks(w) {
        out.push((vec![t.a, t.b], false));
    }
    if fine {
        let a: Vec<_> = spec.layers.iter().filter(|l| l.side == Side::A).collect();
        if let Some(l) = a.last() {
            for p in geom::boards(spec, l, a.len() - 1, w) {
                out.push((p.pts.clone(), true));
            }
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

/// Section lines in world space (JS `renderSec`): each layer boundary as a vertical sheet the
/// length of the wall, which a cut across the wall shows as a line.
pub fn section_lines(spec: &DrywallSpec, w: &WallShape, f: &Frame) -> Vec<Vec<[f64; 3]>> {
    let top = w.outer_pts().iter().map(|q| q[1]).fold(0.0, f64::max);
    band_edges(spec)
        .into_iter()
        .map(|y| {
            let p = |x: f64, z: f64| {
                let q = f.plan(x, y);
                [q[0], q[1], f.z0 + z]
            };
            vec![p(0.0, 0.0), p(w.l, 0.0), p(w.l, top), p(0.0, top)]
        })
        .collect()
}
