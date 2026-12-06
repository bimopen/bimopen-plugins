// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Vegetation never goes through architecture: plants are refused or made smaller, hedges cut
//! and lowered, against the boxes other elements take up (level coordinates).

/// A box taken up by another element: its lowest and highest corners.
pub type Taken = ([f64; 3], [f64; 3]);

/// How far apart a plant or hedge keeps from what it meets (m).
const GAP: f64 = 0.05;

/// How high over its base what vegetation grows over may be (soil, a planter's rim, a kerb).
const LOW: f64 = 0.3;

/// Whether box `b` stands in the way of what rises from `z` to `z + h`: not what is no higher
/// than [`LOW`] over its base, nor what is wholly above it.
fn in_way(b: &Taken, z: f64, h: f64) -> bool {
    b.1[2] > z + LOW && b.0[2] < z + h
}

/// The plan distance from `p` to box `b`'s footprint (0 inside).
fn plan_dist(p: (f64, f64), b: &Taken) -> f64 {
    let dx = (b.0[0] - p.0).max(p.0 - b.1[0]).max(0.0);
    let dy = (b.0[1] - p.1).max(p.1 - b.1[1]).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// The share (0..=1) of its size a plant at `p` standing at `z`, of crown radius `r` and height
/// `h`, keeps to stay clear; `None` when it stands in an element (refused).
pub fn plant_scale(p: (f64, f64), z: f64, r: f64, h: f64, taken: &[Taken]) -> Option<f64> {
    let mut k: f64 = 1.0;
    for b in taken.iter().filter(|b| in_way(b, z, h)) {
        let d = plan_dist(p, b);
        if d >= r {
            continue;
        }
        if b.0[2] >= z + 0.3 {
            // Overhead (a balcony, a slab): the plant stays under it.
            k = k.min((b.0[2] - GAP - z) / h);
        } else if d < 0.1 {
            // Its trunk in an element: no plant here.
            return None;
        } else {
            // Beside it (a wall): the crown stays short of it.
            k = k.min((d - GAP) / r);
        }
    }
    (k >= 0.15).then_some(k.min(1.0))
}

/// A hedge along `line` standing at `z`, `w` wide and `h` high: the rectangles where it would
/// go through an element (left out of it) and its height kept under what is over it.
pub fn hedge_clear(line: &[(f64, f64)], z: f64, w: f64, h: f64, taken: &[Taken]) -> (Vec<Vec<(f64, f64)>>, f64) {
    let near = |b: &Taken| line.windows(2).any(|s| seg_box(s[0], s[1], b) < w / 2.0);
    let mut cuts = Vec::new();
    let mut top = h;
    for b in taken.iter().filter(|b| in_way(b, z, h) && near(b)) {
        if b.0[2] >= z + 0.3 {
            top = top.min(b.0[2] - GAP - z);
        } else {
            let e = w / 2.0;
            cuts.push(vec![(b.0[0] - e, b.0[1] - e), (b.1[0] + e, b.0[1] - e), (b.1[0] + e, b.1[1] + e), (b.0[0] - e, b.1[1] + e)]);
        }
    }
    (cuts, top.max(0.2))
}

/// The plan distance from segment `a`–`b` to box `t`'s footprint.
fn seg_box(a: (f64, f64), b: (f64, f64), t: &Taken) -> f64 {
    (0..=20).map(|i| i as f64 / 20.0).map(|s| plan_dist((a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s), t)).fold(f64::MAX, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plant_stays_under_a_balcony_short_of_a_wall_and_out_of_it() {
        let balcony: Taken = ([-2.0, -2.0, 3.0], [2.0, 2.0, 3.2]);
        assert!((plant_scale((0.0, 0.0), 0.0, 2.0, 6.0, &[balcony]).unwrap() - 2.95 / 6.0).abs() < 1e-9);
        let wall: Taken = ([1.0, -5.0, 0.0], [1.3, 5.0, 3.0]);
        assert!((plant_scale((0.0, 0.0), 0.0, 2.0, 2.5, &[wall]).unwrap() - 0.95 / 2.0).abs() < 1e-9);
        assert_eq!(plant_scale((1.1, 0.0), 0.0, 2.0, 2.5, &[wall]), None);
        // What it stands on is below it.
        let floor: Taken = ([-5.0, -5.0, -0.3], [5.0, 5.0, 0.0]);
        assert_eq!(plant_scale((0.0, 0.0), 0.0, 2.0, 2.5, &[floor]), Some(1.0));
        let finish: Taken = ([-5.0, -5.0, -0.2], [5.0, 5.0, 0.12]);
        assert_eq!(plant_scale((0.0, 0.0), 0.0, 2.0, 2.5, &[finish]), Some(1.0));
    }

    #[test]
    fn a_hedge_is_cut_where_a_wall_crosses_it_and_lowered_under_a_slab() {
        let line = [(0.0, 0.0), (10.0, 0.0)];
        let wall: Taken = ([5.0, -1.0, 0.0], [5.3, 1.0, 3.0]);
        let slab: Taken = ([7.0, -1.0, 1.0], [9.0, 1.0, 1.2]);
        let (cuts, top) = hedge_clear(&line, 0.0, 0.6, 1.5, &[wall, slab]);
        assert_eq!(cuts.len(), 1);
        assert!((top - 0.95).abs() < 1e-9);
    }
}
