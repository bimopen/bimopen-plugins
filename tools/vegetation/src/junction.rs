// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Junctions: lanes per arm and five options (roundabout, islands, left-turn lane, exit/entry
//! lanes, crossings); the rest derived from urban defaults.

use serde_json::Value;

/// One arm: direction away from the centre, whether on the major road.
#[derive(Clone, Copy, Debug)]
pub struct Arm { pub dx: f64, pub dy: f64, pub major: bool }

/// The junction's inputs.
#[derive(Clone, Debug)]
pub struct Spec {
    pub centre: (f64, f64),
    pub arms: Vec<Arm>,
    pub lanes_major: u32,
    pub lanes_minor: u32,
    pub roundabout: bool,
    pub islands: bool,
    pub left_turn: bool,
    pub exit_entry: bool,
    pub crossings: bool,
}

impl Spec {
    pub fn from_json(v: &Value) -> Spec {
        let b = |k: &str| v[k].as_bool().unwrap_or(false);
        let c = &v["centre"];
        Spec {
            centre: (c[0].as_f64().unwrap_or(0.0), c[1].as_f64().unwrap_or(0.0)),
            arms: v["arms"].as_array().into_iter().flatten().filter_map(|a| Some(Arm { dx: a[0].as_f64()?, dy: a[1].as_f64()?, major: a[2].as_bool().unwrap_or(true) })).collect(),
            lanes_major: v["lanes_major"].as_u64().unwrap_or(1) as u32,
            lanes_minor: v["lanes_minor"].as_u64().unwrap_or(1) as u32,
            roundabout: b("roundabout"), islands: b("islands"), left_turn: b("left_turn"), exit_entry: b("exit_entry"), crossings: b("crossings"),
        }
    }
}

/// Values derived from the inputs (shown read-only in the dialog).
#[derive(Clone, Debug, PartialEq)]
pub struct Derived {
    /// Roundabout outer diameter, ring width, central island radius (m).
    pub diameter: f64,
    pub ring: f64,
    pub island_r: f64,
    /// Lane width, special lane width, taper and storage lengths (m).
    pub lane: f64,
    pub special: f64,
    pub taper: f64,
    pub storage: f64,
    /// Kerb return radius at a plain junction (m).
    pub corner: f64,
    /// Crossing width and set-back (m).
    pub crossing: f64,
    pub setback: f64,
}

pub fn derive(s: &Spec) -> Derived {
    let multi = s.lanes_major.max(s.lanes_minor) >= 2;
    let diameter = if multi { 45.0 } else if s.arms.len() <= 3 { 26.0 } else { 32.0 };
    let ring = if multi { 9.0 } else if diameter >= 40.0 { 6.0 } else { 7.0 };
    Derived { diameter, ring, island_r: diameter / 2.0 - ring, lane: 3.5, special: 3.0, taper: 20.0, storage: 20.0, corner: 6.0, crossing: 4.0, setback: 2.0 }
}

/// A polygon in plan with its height above the ground and its material.
pub struct Part { pub poly: Vec<(f64, f64)>, pub h: f64, pub mat: &'static str }

fn circle(c: (f64, f64), r: f64, n: usize) -> Vec<(f64, f64)> {
    (0..n).map(|k| { let a = k as f64 / n as f64 * std::f64::consts::TAU; (c.0 + r * a.cos(), c.1 + r * a.sin()) }).collect()
}

/// A rectangle along direction (dx, dy) from distance `a` to `b`, offsets `l` to `r` across.
fn band(c: (f64, f64), d: (f64, f64), a: f64, b: f64, l: f64, r: f64) -> Vec<(f64, f64)> {
    let n = (-d.1, d.0);
    let at = |s: f64, o: f64| (c.0 + d.0 * s + n.0 * o, c.1 + d.1 * s + n.1 * o);
    vec![at(a, l), at(b, l), at(b, r), at(a, r)]
}

/// The outline roads stop at (a roundabout's outer circle), none for a plain junction.
pub fn outline(s: &Spec) -> Vec<(f64, f64)> {
    if s.roundabout { circle(s.centre, derive(s).diameter / 2.0, 48) } else { vec![] }
}

/// Every part of the junction.
/// What a junction covers of the ground: its first (outer) paving polygon.
pub fn cover(s: &Spec) -> Vec<(f64, f64)> {
    parts(s).into_iter().next().map(|p| p.poly).unwrap_or_default()
}

pub fn parts(s: &Spec) -> Vec<Part> {
    let d = derive(s);
    let c = s.centre;
    let mut out = vec![];
    let half = |a: &Arm| f64::from(if a.major { s.lanes_major } else { s.lanes_minor }).max(1.0) * d.lane;
    if s.roundabout {
        let r = d.diameter / 2.0;
        out.push(Part { poly: circle(c, r, 48), h: 0.02, mat: "asphalt" });
        out.push(Part { poly: circle(c, d.island_r, 48), h: 0.15, mat: "verge" });
        // A splitter island on every arm, between entry and exit.
        for a in &s.arms {
            let dir = (a.dx, a.dy);
            out.push(Part { poly: vec![
                (c.0 + dir.0 * (r + 1.0) - dir.1 * 0.3, c.1 + dir.1 * (r + 1.0) + dir.0 * 0.3),
                (c.0 + dir.0 * (r + 14.0) - dir.1 * 1.0, c.1 + dir.1 * (r + 14.0) + dir.0 * 1.0),
                (c.0 + dir.0 * (r + 14.0) + dir.1 * 1.0, c.1 + dir.1 * (r + 14.0) - dir.0 * 1.0),
                (c.0 + dir.0 * (r + 1.0) + dir.1 * 0.3, c.1 + dir.1 * (r + 1.0) - dir.0 * 0.3),
            ], h: 0.15, mat: "kerb" });
        }
    } else {
        // The junction's square of carriageway where the arms meet.
        let w = s.arms.iter().map(|a| half(a)).fold(d.lane, f64::max);
        out.push(Part { poly: vec![(c.0 - w, c.1 - w), (c.0 + w, c.1 - w), (c.0 + w, c.1 + w), (c.0 - w, c.1 + w)], h: 0.02, mat: "asphalt" });
        for a in &s.arms {
            let dir = (a.dx, a.dy);
            let hw = half(a);
            // Teardrop island on a minor arm, 0.5 m left of its axis (H = 4 l, B = 2 l, scaled to fit).
            if s.islands && !a.major {
                let l = hw.min(4.0);
                let n = (-dir.1, dir.0);
                let tip = w + 1.0;
                let base = tip + 4.0 * l * 0.6;
                let o = 0.5;
                out.push(Part { poly: vec![
                    (c.0 + dir.0 * tip + n.0 * o, c.1 + dir.1 * tip + n.1 * o),
                    (c.0 + dir.0 * base + n.0 * (o + l * 0.35), c.1 + dir.1 * base + n.1 * (o + l * 0.35)),
                    (c.0 + dir.0 * base + n.0 * (o - l * 0.35), c.1 + dir.1 * base + n.1 * (o - l * 0.35)),
                ], h: 0.15, mat: "kerb" });
            }
            // Left-turn storage lane in the median of a major arm: its marked area.
            if s.left_turn && a.major {
                out.push(Part { poly: band(c, dir, w, w + d.storage + d.taper, -d.special / 2.0, d.special / 2.0), h: 0.021, mat: "marking-area" });
            }
            // Exit/entry lane on the near side of a major arm, then its taper.
            if s.exit_entry && a.major {
                out.push(Part { poly: band(c, dir, w, w + d.storage, -hw - d.special, -hw), h: 0.02, mat: "asphalt" });
                let n = (-dir.1, dir.0);
                let (p0, p1) = (w + d.storage, w + d.storage + d.taper);
                out.push(Part { poly: vec![
                    (c.0 + dir.0 * p0 + n.0 * (-hw - d.special), c.1 + dir.1 * p0 + n.1 * (-hw - d.special)),
                    (c.0 + dir.0 * p1 + n.0 * -hw, c.1 + dir.1 * p1 + n.1 * -hw),
                    (c.0 + dir.0 * p0 + n.0 * -hw, c.1 + dir.1 * p0 + n.1 * -hw),
                ], h: 0.02, mat: "asphalt" });
            }
        }
    }
    // Pedestrian crossings: stripes 0.5 m wide every metre across each arm, set back.
    if s.crossings {
        let r0 = if s.roundabout { d.diameter / 2.0 + d.setback } else { s.arms.iter().map(|a| half(a)).fold(d.lane, f64::max) + d.setback };
        for a in &s.arms {
            let dir = (a.dx, a.dy);
            let hw = half(a) + if s.exit_entry && a.major { d.special } else { 0.0 };
            let mut o = -hw + 0.25;
            while o + 0.5 <= hw {
                out.push(Part { poly: band(c, dir, r0, r0 + d.crossing, o, o + 0.5), h: 0.022, mat: "marking" });
                o += 1.0;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec(round: bool) -> Spec {
        Spec { centre: (0.0, 0.0), arms: vec![Arm { dx: 1.0, dy: 0.0, major: true }, Arm { dx: -1.0, dy: 0.0, major: true }, Arm { dx: 0.0, dy: 1.0, major: false }],
            lanes_major: 1, lanes_minor: 1, roundabout: round, islands: true, left_turn: true, exit_entry: true, crossings: true }
    }
    #[test]
    fn covers_its_paving() {
        for r in [false, true] { assert!(cover(&spec(r)).len() >= 4); }
    }
    #[test]
    fn derived_and_parts() {
        let s = spec(true);
        assert_eq!(derive(&s).diameter, 26.0);
        assert_eq!(outline(&s).len(), 48);
        assert!(parts(&s).iter().filter(|p| p.mat == "kerb").count() == 3);
        let p = spec(false);
        assert!(outline(&p).is_empty());
        let parts = parts(&p);
        assert!(parts.iter().any(|q| q.mat == "marking-area") && parts.iter().filter(|q| q.mat == "marking").count() > 10);
    }
}
