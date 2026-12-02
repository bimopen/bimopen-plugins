// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kinds drawn along a line (hedge, road, path, roadside parking) and parking areas.

use crate::shape::Mesh;

/// A band of the cross-section: offsets from the axis (left negative), top height, material.
pub struct Band { pub a: f64, pub b: f64, pub h: f64, pub mat: &'static str }

/// Default cross-section of a linear kind, from its type parameters.
pub fn section(kind: &str, ty: &serde_json::Value) -> Vec<Band> {
    let f = |k: &str, d: f64| ty[k].as_f64().unwrap_or(d);
    match kind {
        "hedge" => { let w = f("width", 0.6) * 0.7; vec![Band { a: -w / 2.0, b: w / 2.0, h: f("height", 1.5) * 0.9, mat: "hedge" }] }
        // Carriageway | verge | kerb | sidewalk, on both sides.
        // Carriageway | verge | parking bay | kerb | sidewalk, on both sides.
        // A path: the same bands, only those with a width.
        "road" | "path" => {
            let road = kind == "road";
            let (w, v, k, s) = if road { (f("width", 6.0) / 2.0, f("verge", 1.0), f("kerb", 0.15), f("sidewalk", 1.5)) } else { (f("width", 1.2) / 2.0, f("verge", 0.0), f("kerb", 0.0), f("sidewalk", 0.0)) };
            let bay = f("parking_bay", 0.0);
            // "Kerb": raised 15 cm over the sidewalk, a low edging, or none (the sidewalk runs on).
            let (kh, kmat) = match ty["kerb_type"].as_str() { Some("None") => (0.15, "sidewalk"), Some("Edging") => (0.06, "kerb"), _ => (0.18, "kerb") };
            let mut out = vec![if road { Band { a: -w, b: w, h: 0.02, mat: "asphalt" } } else { Band { a: -w, b: w, h: 0.03, mat: "gravel" } }];
            for sg in [-1.0, 1.0] {
                let span = |a: f64, b: f64| if sg > 0.0 { (a, b) } else { (-b, -a) };
                if road || v > 0.0 { let (a, b) = span(w, w + v); out.push(Band { a, b, h: 0.05, mat: "verge" }); }
                if bay > 0.0 { let (a, b) = span(w + v, w + v + bay); out.push(Band { a, b, h: 0.02, mat: "bay" }); }
                let w = w + bay;
                if road || k > 0.0 { let (a, b) = span(w + v, w + v + k); out.push(Band { a, b, h: kh, mat: kmat }); }
                if road || s > 0.0 { let (a, b) = span(w + v + k, w + v + k + s); out.push(Band { a, b, h: 0.15, mat: "sidewalk" }); }
            }
            out
        }
        "parking" => { let d = f("depth", 5.0); vec![Band { a: 0.0, b: d, h: 0.02, mat: "asphalt" }] }
        _ => vec![],
    }
}

fn push_quad(m: &mut Mesh, p: [[f64; 3]; 4], n: [f32; 3]) {
    let b = m.sway.len() as u32;
    // Tops in plan metres; sides along the band and up (metres), so their images do not smear.
    let side = n[2].abs() < 0.5;
    for q in p { m.pos.extend([q[0] as f32, q[1] as f32, q[2] as f32]); m.nrm.extend(n); m.uv.extend(if side { [(q[0] + q[1]) as f32, q[2] as f32] } else { [q[0] as f32, q[1] as f32] }); m.sway.push(0.0); }
    m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
}

/// The band swept along `line` as a box per segment (top and both sides), terrain heights `z` per point.
pub fn sweep(line: &[(f64, f64)], z: &[f64], band: &Band) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
    for i in 0..line.len().saturating_sub(1) {
        let (p, q) = (line[i], line[i + 1]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-9 { continue }
        let (nx, ny) = (-dy / l, dx / l);
        let at = |o: (f64, f64), off: f64, zz: f64| [o.0 + nx * off, o.1 + ny * off, zz];
        let (z0, z1) = (z.get(i).copied().unwrap_or(0.0), z.get(i + 1).copied().unwrap_or(0.0));
        push_quad(&mut m, [at(p, band.a, z0 + band.h), at(q, band.a, z1 + band.h), at(q, band.b, z1 + band.h), at(p, band.b, z0 + band.h)], [0.0, 0.0, 1.0]);
        push_quad(&mut m, [at(p, band.a, z0), at(q, band.a, z1), at(q, band.a, z1 + band.h), at(p, band.a, z0 + band.h)], [-nx as f32, -ny as f32, 0.0]);
        push_quad(&mut m, [at(p, band.b, z0), at(p, band.b, z0 + band.h), at(q, band.b, z1 + band.h), at(q, band.b, z1)], [nx as f32, ny as f32, 0.0]);
    }
    m
}

/// The offset of the sidewalk's middle from the axis (lamps and trees stand there).
pub fn sidewalk_mid(ty: &serde_json::Value) -> f64 {
    let f = |k: &str, d: f64| ty[k].as_f64().unwrap_or(d);
    kerb_outer(ty) + f("sidewalk", 1.5) / 2.0
}

/// The kerb's outer edge from the axis (a path's edge): lamps and trees are set off from it.
pub fn kerb_outer(ty: &serde_json::Value) -> f64 {
    carriage(ty) + ty["verge"].as_f64().unwrap_or(1.0) + ty["parking_bay"].as_f64().unwrap_or(0.0) + ty["kerb"].as_f64().unwrap_or(0.15)
}

#[cfg(test)]
mod path_tests {
    #[test]
    fn path_edge_is_its_half_width() {
        let ty = serde_json::json!({"width": 1.2, "verge": 0.0, "kerb": 0.0});
        assert!((super::kerb_outer(&ty) - 0.6).abs() < 1e-9);
    }
}

/// The tree pit's outline about its centre (Square or Round, `tree_pit_size` across).
pub fn pit(ty: &serde_json::Value) -> Vec<(f64, f64)> {
    let r = ty["tree_pit_size"].as_f64().unwrap_or(1.2) / 2.0;
    if ty["tree_pit"].as_str() == Some("Round") {
        (0..24).map(|k| { let a = k as f64 / 24.0 * std::f64::consts::TAU; (r * a.cos(), r * a.sin()) }).collect()
    } else { vec![(-r, -r), (r, -r), (r, r), (-r, r)] }
}

/// Half the carriageway.
pub fn carriage(ty: &serde_json::Value) -> f64 {
    ty["width"].as_f64().unwrap_or(6.0) / 2.0
}

/// A side band (verge, kerb, sidewalk): cut by junctions.
pub fn is_side(b: &Band) -> bool { matches!(b.mat, "verge" | "bay" | "kerb" | "sidewalk") }

/// Length along `line` of each vertex.
pub fn stations(line: &[(f64, f64)]) -> Vec<f64> {
    let mut s = vec![0.0];
    for i in 1..line.len() { let d = d2(line[i - 1], line[i]).sqrt(); s.push(s[i - 1] + d); }
    s
}

/// The part of `line` between lengths `a` and `b`.
pub fn sub(line: &[(f64, f64)], a: f64, b: f64) -> Vec<(f64, f64)> {
    let st = stations(line);
    let at = |x: f64| {
        let i = st.iter().position(|&v| v >= x).unwrap_or(st.len() - 1).max(1);
        let t = ((x - st[i - 1]) / (st[i] - st[i - 1]).max(1e-9)).clamp(0.0, 1.0);
        (line[i - 1].0 + (line[i].0 - line[i - 1].0) * t, line[i - 1].1 + (line[i].1 - line[i - 1].1) * t)
    };
    let mut out = vec![at(a)];
    out.extend(line.iter().zip(&st).filter(|(_, s)| **s > a && **s < b).map(|(p, _)| *p));
    out.push(at(b));
    out
}

/// A junction on this road: where another road's axis meets it, its length along this line and
/// on which side (+1 left, -1 right, 0 both: a crossing).
pub struct Junction { pub s: f64, pub side: f64 }

/// Junctions of `line` with `others`: crossings, and other roads ending on this one (T).
pub fn junctions(line: &[(f64, f64)], others: &[Vec<(f64, f64)>], half: f64) -> Vec<Junction> {
    let st = stations(line);
    let mut out = vec![];
    for o in others {
        if o.as_slice() == line { continue }
        for i in 0..line.len().saturating_sub(1) {
            let (p, q) = (line[i], line[i + 1]);
            let l = d2(p, q).sqrt().max(1e-9);
            let (dx, dy) = ((q.0 - p.0) / l, (q.1 - p.1) / l);
            for j in 0..o.len().saturating_sub(1) {
                if let Some(x) = seg_hit(p, q, o[j], o[j + 1]) {
                    out.push(Junction { s: st[i] + d2(p, x).sqrt(), side: 0.0 });
                }
            }
            // An end of the other road within the carriageway: a T on its side.
            for e in [o[0], o[o.len() - 1]] {
                let (ex, ey) = (e.0 - p.0, e.1 - p.1);
                let along = ex * dx + ey * dy;
                let off = -ex * dy + ey * dx;
                if (0.0..=l).contains(&along) && off.abs() <= half + 0.01 {
                    let far = if e == o[0] { o[1] } else { o[o.len() - 2] };
                    let side = if -(far.0 - p.0) * dy + (far.1 - p.1) * dx > 0.0 { 1.0 } else { -1.0 };
                    out.push(Junction { s: st[i] + along, side });
                }
            }
        }
    }
    out.sort_by(|a, b| a.s.total_cmp(&b.s));
    out
}

fn seg_hit(p: (f64, f64), q: (f64, f64), a: (f64, f64), b: (f64, f64)) -> Option<(f64, f64)> {
    let den = (q.0 - p.0) * (b.1 - a.1) - (q.1 - p.1) * (b.0 - a.0);
    if den.abs() < 1e-12 { return None }
    let t = ((a.0 - p.0) * (b.1 - a.1) - (a.1 - p.1) * (b.0 - a.0)) / den;
    let u = ((a.0 - p.0) * (q.1 - p.1) - (a.1 - p.1) * (q.0 - p.0)) / den;
    (t > 1e-6 && t < 1.0 - 1e-6 && u > 1e-6 && u < 1.0 - 1e-6).then(|| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t))
}

/// The intervals of length where a side band on `side` (+1/-1) stays, `gap` cut each side of every junction.
pub fn kept(total: f64, js: &[Junction], side: f64, gap: f64, start: f64, end: f64) -> Vec<(f64, f64)> {
    let mut out = vec![];
    let mut a = start;
    for j in js.iter().filter(|j| j.side == 0.0 || j.side == side) {
        if j.s - gap > a { out.push((a, j.s - gap)); }
        a = a.max(j.s + gap);
    }
    if total - end > a { out.push((a, total - end)); }
    out
}

/// A quarter-turn kerb at a corner: the arc of radius `r` about `c` from direction `u` to `v`.
pub fn corner(c: (f64, f64), u: (f64, f64), v: (f64, f64), r: f64) -> Vec<(f64, f64)> {
    (0..=8).map(|k| {
        let t = k as f64 / 8.0 * std::f64::consts::FRAC_PI_2;
        let (cs, sn) = (t.cos(), t.sin());
        (c.0 + (u.0 * cs + v.0 * sn) * r, c.1 + (u.1 * cs + v.1 * sn) * r)
    }).collect()
}

/// `line` cut where it first enters one of `regions` (an access road ends at the parking boundary).
pub fn clip_at(line: &[(f64, f64)], regions: &[Vec<(f64, f64)>]) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for i in 0..line.len() {
        if regions.iter().any(|r| crate::lawn::inside(line[i], r)) {
            if let Some(&p) = out.last() {
                if let Some(x) = regions.iter().filter_map(|r| first_hit(p, line[i], r)).min_by(|a, b| d2(p, *a).total_cmp(&d2(p, *b))) { out.push(x); }
            }
            return out;
        }
        out.push(line[i]);
    }
    out
}

fn d2(a: (f64, f64), b: (f64, f64)) -> f64 { (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) }

fn first_hit(p: (f64, f64), q: (f64, f64), r: &[(f64, f64)]) -> Option<(f64, f64)> {
    let mut best: Option<f64> = None;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let den = (q.0 - p.0) * (b.1 - a.1) - (q.1 - p.1) * (b.0 - a.0);
        if den.abs() < 1e-12 { continue }
        let t = ((a.0 - p.0) * (b.1 - a.1) - (a.1 - p.1) * (b.0 - a.0)) / den;
        let u = ((a.0 - p.0) * (q.1 - p.1) - (a.1 - p.1) * (q.0 - p.0)) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { best = Some(best.map_or(t, |b: f64| b.min(t))); }
    }
    best.map(|t| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t))
}

/// Points every `step` along `line` with the line's normal there.
pub fn every(line: &[(f64, f64)], step: f64) -> Vec<((f64, f64), (f64, f64))> {
    let mut out = vec![];
    let mut carry = step / 2.0;
    for i in 0..line.len().saturating_sub(1) {
        let (p, q) = (line[i], line[i + 1]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-9 { continue }
        let mut s = carry;
        while s <= l { out.push(((p.0 + dx * s / l, p.1 + dy * s / l), (-dy / l, dx / l))); s += step; }
        carry = s - l;
    }
    out
}

/// Plan lines of a linear kind: band edges as offset polylines, stall lines for parking.
pub fn plan(kind: &str, ty: &serde_json::Value, line: &[(f64, f64)]) -> Vec<(Vec<(f64, f64)>, bool)> {
    let mut offs: Vec<f64> = section(kind, ty).iter().flat_map(|b| [b.a, b.b]).collect();
    offs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut out: Vec<_> = offs.iter().map(|&o| (offset(line, o), false)).collect();
    if kind == "parking" { out.extend(stall_lines(ty, line).into_iter().map(|l| (l, false))); }
    out
}

/// A roadside parking strip's stall lines.
pub fn stall_lines(ty: &serde_json::Value, line: &[(f64, f64)]) -> Vec<Vec<(f64, f64)>> {
    let mut out = vec![];
    {
        let (w, d) = (ty["stall"].as_f64().unwrap_or(2.5), ty["depth"].as_f64().unwrap_or(5.0));
        // "Angle": 0 square to the road, else the stall lines lean by it, spaced w / sin.
        let a = ty["angle"].as_f64().unwrap_or(0.0).clamp(0.0, 89.0).to_radians();
        let (step, lean) = if a > 0.0 { (w / a.sin(), d / a.tan()) } else { (w, 0.0) };
        // "Herringbone": every other stall leans the other way.
        let herring = ty["herringbone"].as_bool().unwrap_or(false);
        for (k, (p, n)) in every(line, step).into_iter().enumerate() {
            let lean = if herring && k % 2 == 1 { -lean } else { lean };
            let t = (n.1, -n.0);
            let (ox, oy) = (p.0 - n.1 * step / 2.0, p.1 + n.0 * step / 2.0);
            out.push(vec![(ox, oy), (ox + n.0 * d + t.0 * lean, oy + n.1 * d + t.1 * lean)]);
        }
    }
    out
}

/// What a linear element covers of the ground: the outline of all its bands (carriageway,
/// verges, parking bays, kerbs, sidewalks; a parking strip's depth), none without bands.
pub fn cover_outline(kind: &str, ty: &serde_json::Value, line: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let b = section(kind, ty);
    if b.is_empty() || line.len() < 2 { return vec![]; }
    let (lo, hi) = b.iter().fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(x.a), h.max(x.b)));
    let mut p = offset(line, lo);
    p.extend(offset(line, hi).into_iter().rev());
    p
}

/// `line` offset by `o` (left positive), for plan lines.
pub fn plan_offset(line: &[(f64, f64)], o: f64) -> Vec<(f64, f64)> { offset(line, o) }

fn offset(line: &[(f64, f64)], o: f64) -> Vec<(f64, f64)> {
    (0..line.len()).map(|i| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        (line[i].0 - dy / l * o, line[i].1 + dx / l * o)
    }).collect()
}

/// Stall lines across a parking area's bounding box, clipped to stall centres inside it.
pub fn area_stalls(poly: &[(f64, f64)], w: f64, d: f64) -> Vec<Vec<(f64, f64)>> { area_stalls_aisle(poly, w, d, 6.0, 90.0) }

/// Stall lines in rows `aisle` apart, leaning at `angle` degrees to the row (90 square).
pub fn area_stalls_aisle(poly: &[(f64, f64)], w: f64, d: f64, aisle: f64, angle: f64) -> Vec<Vec<(f64, f64)>> {
    let a = angle.clamp(15.0, 90.0).to_radians();
    let (w, d) = ((w / a.sin()).max(0.5), d.max(0.5));
    let lean = d / a.tan();
    let (x0, x1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let mut out = vec![];
    let mut y = y0;
    while y + d <= y1 + 1e-9 {
        let mut x = x0;
        while x + w <= x1 + 1e-9 {
            if crate::lawn::inside((x + w / 2.0, y + d / 2.0), poly) { out.push(vec![(x, y), (x + lean, y + d)]); }
            x += w;
        }
        y += d + aisle.max(0.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn road_has_sidewalks_and_lights() {
        let ty = serde_json::json!({});
        assert_eq!(section("road", &ty).len(), 7);
        let bays = section("road", &serde_json::json!({"parking_bay": 2.5}));
        assert_eq!(bays.len(), 9);
        assert_eq!([bays[1].mat, bays[2].mat, bays[3].mat, bays[4].mat], ["verge", "bay", "kerb", "sidewalk"]);
        assert_eq!(pit(&serde_json::json!({"tree_pit": "Round"})).len(), 24);
        let ring: Vec<(f64, f64)> = (0..48).map(|k| { let a = k as f64 / 48.0 * std::f64::consts::TAU; (50.0 + 13.0 * a.cos(), 13.0 * a.sin()) }).collect();
        let g = inside_gaps(&[(0.0, 0.0), (100.0, 0.0)], &[ring]);
        assert!(g.len() == 1 && (g[0].0 - 37.0).abs() < 0.3 && (g[0].1 - 63.0).abs() < 0.3, "{g:?}");
        assert_eq!(minus(vec![(0.0, 100.0)], &g).len(), 2);
        assert_eq!((sides("Alternating", 0), sides("Alternating", 1), sides("Symmetric", 3).len()), (&[1.0][..], &[-1.0][..], 2));
        assert_eq!(pit(&serde_json::json!({"tree_pit_size": 1.0}))[2], (0.5, 0.5));
        // A T junction: the side road ends on the main road's axis, on its left.
        let js = junctions(&[(0.0, 0.0), (100.0, 0.0)], &[vec![(50.0, 0.0), (50.0, 40.0)]], 3.0);
        assert_eq!((js.len(), js[0].s, js[0].side), (1, 50.0, 1.0));
        assert_eq!(kept(100.0, &js, 1.0, 5.0, 0.0, 0.0), vec![(0.0, 45.0), (55.0, 100.0)]);
        assert_eq!(kept(100.0, &js, -1.0, 5.0, 0.0, 0.0), vec![(0.0, 100.0)]);
        let park = vec![(20.0, -10.0), (40.0, -10.0), (40.0, 10.0), (20.0, 10.0)];
        assert_eq!(clip_at(&[(0.0, 0.0), (30.0, 0.0)], &[park]), vec![(0.0, 0.0), (20.0, 0.0)]);
        assert_eq!(every(&[(0.0, 0.0), (100.0, 0.0)], 25.0).len(), 4);
        let m = sweep(&[(0.0, 0.0), (10.0, 0.0)], &[0.0, 1.0], &section("hedge", &ty)[0]);
        assert_eq!(m.idx.len(), 18);
    }
    #[test]
    fn covers_every_band() {
        let line = [(0.0, 0.0), (10.0, 0.0)];
        let ys = |k: &str, ty: serde_json::Value| { let p = cover_outline(k, &ty, &line); p.iter().fold((f64::MAX, f64::MIN), |(l, h), q| (l.min(q.1), h.max(q.1))) };
        // Road: carriageway 3 + verge 1 + bay 2 + kerb 0.15 + sidewalk 1.5 each side.
        let (l, h) = ys("road", serde_json::json!({"parking_bay": 2.0}));
        assert!((h - 7.65).abs() < 1e-9 && (l + 7.65).abs() < 1e-9, "road {l} {h}");
        let (l, h) = ys("path", serde_json::json!({}));
        assert!((h - 0.6).abs() < 1e-9 && (l + 0.6).abs() < 1e-9, "path {l} {h}");
        let (l, h) = ys("parking", serde_json::json!({}));
        assert!(h - l >= 4.99, "parking strip {l} {h}");
        assert!(cover_outline("hedge", &serde_json::json!({}), &line).len() == 4);
    }
    #[test]
    fn parking_stalls() {
        let ty = serde_json::json!({});
        assert_eq!(plan("parking", &ty, &[(0.0, 0.0), (25.0, 0.0)]).len(), 2 + 10);
        let sq = [(0.0, 0.0), (25.0, 0.0), (25.0, 16.0), (0.0, 16.0)];
        assert_eq!(area_stalls(&sq, 2.5, 5.0).len(), 20);
    }
}

/// The sides (+1 left, -1 right) a lamp or tree stands on, by its `arrangement` and its count `k` along the road.
pub fn sides(arrangement: &str, k: usize) -> &'static [f64] {
    match arrangement {
        "Alternating" => if k % 2 == 0 { &[1.0] } else { &[-1.0] },
        "Left only" => &[1.0],
        "Right only" => &[-1.0],
        _ => &[-1.0, 1.0],
    }
}

/// The stretches of `line` (by length) inside any of `regions`: a road passing through a roundabout.
pub fn inside_gaps(line: &[(f64, f64)], regions: &[Vec<(f64, f64)>]) -> Vec<(f64, f64)> {
    let st = stations(line);
    let total = st.last().copied().unwrap_or(0.0);
    let n = (total / 0.25).ceil().max(1.0) as usize;
    let mut out: Vec<(f64, f64)> = vec![];
    let mut start: Option<f64> = None;
    for k in 0..=n {
        let s = total * k as f64 / n as f64;
        let p = sub(line, s, s)[0];
        let ins = regions.iter().any(|r| crate::lawn::inside(p, r));
        match (ins, start) {
            (true, None) => start = Some(s),
            (false, Some(a)) => { out.push((a, s)); start = None; }
            _ => {}
        }
    }
    if let Some(a) = start { out.push((a, total)); }
    out
}

/// `intervals` less `gaps`.
pub fn minus(intervals: Vec<(f64, f64)>, gaps: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = intervals;
    for &(g0, g1) in gaps {
        out = out.into_iter().flat_map(|(a, b)| {
            let mut v = vec![];
            if g0 > a { v.push((a, b.min(g0))); }
            if g1 < b { v.push((a.max(g1), b)); }
            v.into_iter().filter(|(x, y)| y - x > 1e-6).collect::<Vec<_>>()
        }).collect();
    }
    out
}

/// The outline of the band `w` either side of `line`: its left side, then its right side back.
pub fn band_outline(line: &[(f64, f64)], w: f64) -> Vec<(f64, f64)> {
    if line.len() < 2 {
        return vec![];
    }
    let n = line.len();
    let side: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(n - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy).max(1e-9);
            (-dy / l, dx / l)
        })
        .collect();
    let mut out: Vec<(f64, f64)> = (0..n).map(|i| (line[i].0 + side[i].0 * w, line[i].1 + side[i].1 * w)).collect();
    out.extend((0..n).rev().map(|i| (line[i].0 - side[i].0 * w, line[i].1 - side[i].1 * w)));
    out
}
