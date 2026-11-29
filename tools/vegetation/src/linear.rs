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
        "hedge" => { let w = f("width", 0.6); vec![Band { a: -w / 2.0, b: w / 2.0, h: f("height", 1.5), mat: "hedge" }] }
        // Carriageway | verge | kerb | sidewalk, on both sides.
        "road" => {
            let (w, v, k, s) = (f("width", 6.0) / 2.0, f("verge", 1.0), f("kerb", 0.15), f("sidewalk", 1.5));
            let mut out = vec![Band { a: -w, b: w, h: 0.02, mat: "asphalt" }];
            for sg in [-1.0, 1.0] {
                let span = |a: f64, b: f64| if sg > 0.0 { (a, b) } else { (-b, -a) };
                let (a, b) = span(w, w + v); out.push(Band { a, b, h: 0.05, mat: "verge" });
                let (a, b) = span(w + v, w + v + k); out.push(Band { a, b, h: 0.18, mat: "kerb" });
                let (a, b) = span(w + v + k, w + v + k + s); out.push(Band { a, b, h: 0.15, mat: "sidewalk" });
            }
            out
        }
        "path" => { let w = f("width", 1.2) / 2.0; vec![Band { a: -w, b: w, h: 0.03, mat: "gravel" }] }
        "parking" => { let d = f("depth", 5.0); vec![Band { a: 0.0, b: d, h: 0.02, mat: "asphalt" }] }
        _ => vec![],
    }
}

fn push_quad(m: &mut Mesh, p: [[f64; 3]; 4], n: [f32; 3]) {
    let b = m.sway.len() as u32;
    for q in p { m.pos.extend([q[0] as f32, q[1] as f32, q[2] as f32]); m.nrm.extend(n); m.uv.extend([q[0] as f32, q[1] as f32]); m.sway.push(0.0); }
    m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
}

/// The band swept along `line` as a box per segment (top and both sides), terrain heights `z` per point.
pub fn sweep(line: &[(f64, f64)], z: &[f64], band: &Band) -> Mesh {
    let mut m = Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![] };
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
    f("width", 6.0) / 2.0 + f("verge", 1.0) + f("kerb", 0.15) + f("sidewalk", 1.5) / 2.0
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
    if kind == "parking" {
        let (w, d) = (ty["stall"].as_f64().unwrap_or(2.5), ty["depth"].as_f64().unwrap_or(5.0));
        for (p, n) in every(line, w) {
            let (ox, oy) = (p.0 - n.1 * w / 2.0, p.1 + n.0 * w / 2.0);
            out.push((vec![(ox, oy), (ox + n.0 * d, oy + n.1 * d)], false));
        }
    }
    out
}

fn offset(line: &[(f64, f64)], o: f64) -> Vec<(f64, f64)> {
    (0..line.len()).map(|i| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        (line[i].0 - dy / l * o, line[i].1 + dx / l * o)
    }).collect()
}

/// Stall lines across a parking area's bounding box, clipped to stall centres inside it.
pub fn area_stalls(poly: &[(f64, f64)], w: f64, d: f64) -> Vec<Vec<(f64, f64)>> {
    let (x0, x1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let mut out = vec![];
    let mut y = y0;
    while y + d <= y1 + 1e-9 {
        let mut x = x0;
        while x + w <= x1 + 1e-9 {
            if crate::lawn::inside((x + w / 2.0, y + d / 2.0), poly) { out.push(vec![(x, y), (x, y + d)]); }
            x += w;
        }
        y += d + 6.0;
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
        let park = vec![(20.0, -10.0), (40.0, -10.0), (40.0, 10.0), (20.0, 10.0)];
        assert_eq!(clip_at(&[(0.0, 0.0), (30.0, 0.0)], &[park]), vec![(0.0, 0.0), (20.0, 0.0)]);
        assert_eq!(every(&[(0.0, 0.0), (100.0, 0.0)], 25.0).len(), 4);
        let m = sweep(&[(0.0, 0.0), (10.0, 0.0)], &[0.0, 1.0], &section("hedge", &ty)[0]);
        assert_eq!(m.idx.len(), 18);
    }
    #[test]
    fn parking_stalls() {
        let ty = serde_json::json!({});
        assert_eq!(plan("parking", &ty, &[(0.0, 0.0), (25.0, 0.0)]).len(), 2 + 10);
        let sq = [(0.0, 0.0), (25.0, 0.0), (25.0, 16.0), (0.0, 16.0)];
        assert_eq!(area_stalls(&sq, 2.5, 5.0).len(), 20);
    }
}
