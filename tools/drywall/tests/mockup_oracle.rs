// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The quantities equal the approved mockup's on its 4 × 2.70 wall with a 0.90 × 2.10 door
//! (values from running the mockup's own functions).

use drywall::system::{FrameKind, systems};
use drywall::bom::{perf, quantities};
use drywall::geom::{Door, WallShape, thickness};

fn wall() -> WallShape {
    WallShape { doors: vec![Door { x: 1.8, w: 0.9, h: 2.1 }], ..WallShape::rect(4.0, 2.7) }
}

#[allow(clippy::too_many_arguments)]
fn check(spec: &drywall::system::DrywallSpec, w: &WallShape, an: f64, studs: usize, stud_m: f64, track: f64, full: usize, ins: f64, screws: i64, prof: usize, anch: i64, seal: f64, tape: f64, comp: f64) {
    let q = quantities(spec, w);
    assert_eq!((q.net_area, q.studs, q.stud_m, q.track_m, q.full_boards, q.insulation), (an, studs, stud_m, track, full, ins), "{q:?}");
    assert_eq!((q.screws, q.profile_screws, q.anchors, q.seal_tape, q.joint_tape, q.compound), (screws, prof, anch, seal, tape, comp), "{q:?}");
}

#[test]
fn single_frame_worked_example() {
    let s = systems()[1].clone();
    check(&s, &wall(), 8.91, 9, 22.02, 8.3, 16, 9.36, 516, 10, 23, 12.5, 26.73, 10.69);
    let p = perf(&s);
    assert_eq!((p.rw, p.ei, p.kg, p.hmax, thickness(&s)), (58, 60, 41, 4.02, 125.0));
}

#[test]
fn staggered_and_double_frames() {
    let mut s = systems()[1].clone();
    (s.frame, s.prof) = (FrameKind::Staggered, 50.0);
    check(&s, &wall(), 8.91, 19, 46.72, 8.3, 16, 9.36, 516, 20, 23, 12.5, 26.73, 10.69);
    assert_eq!((perf(&s).rw, perf(&s).kg, perf(&s).hmax), (62, 46, 3.29));
    s.frame = FrameKind::Double;
    check(&s, &wall(), 8.91, 18, 44.04, 16.6, 16, 18.71, 516, 20, 46, 12.5, 26.73, 10.69);
    assert_eq!((perf(&s).rw, thickness(&s)), (69, 160.0));
}

#[test]
fn edited_profile_with_gable_and_hole() {
    let s = systems()[1].clone();
    let mut w = wall();
    w.outer = Some(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 2.7], [2.0, 3.5], [0.0, 2.7]]);
    w.holes = vec![vec![[0.3, 1.0], [1.2, 1.0], [1.2, 1.8], [0.3, 1.8]]];
    check(&s, &w, 9.79, 10, 24.38, 10.41, 18, 10.28, 568, 10, 25, 12.81, 29.37, 11.75);
}

#[test]
fn every_catalogue_system_has_quantities() {
    for s in systems() {
        let q = quantities(&s, &wall());
        assert!(q.studs > 0 && q.full_boards > 0 && q.track_m > 0.0, "{}: {q:?}", s.code);
    }
}

#[test]
fn host_drawing_has_a_box_per_stud_and_plan_symbols_at_the_cut() {
    use drywall::host::{Frame, boxes, elevation_lines, plan_lines};
    let s = systems()[1].clone();
    let f = Frame { a: [0.0, 0.0], dir: [1.0, 0.0], ext: [0.0, 1.0], half: 0.0625, z0: 0.0 };
    let (studs, tracks) = boxes(&s, &wall(), &f);
    assert_eq!(studs.len(), 9);
    assert!(tracks.len() >= 3);
    // The cut at 1.2 m misses the cripples above the door.
    let plan = plan_lines(&s, &wall(), &f, true);
    assert_eq!(plan.len(), 8);
    assert!(plan.iter().flatten().all(|p| p[1] <= 0.0625 + 1e-9 && p[1] >= -0.0625 - 1e-9));
    assert!(elevation_lines(&s, &wall(), true).len() > elevation_lines(&s, &wall(), false).len());
}

#[test]
fn picker_filters_as_the_mockup_cards() {
    use drywall::manifest::pick;
    use serde_json::json;
    assert_eq!(pick(&json!({})).len(), 11);
    let fire = pick(&json!({"ei": 90}));
    assert!(!fire.is_empty() && fire.iter().all(|(s, p)| p.ei >= 90 && s.layers.iter().any(|l| l.board.starts_with("GKF"))));
    assert!(pick(&json!({"category": "Counter-wall"})).iter().all(|(s, _)| s.category == "Counter-wall"));
    assert!(pick(&json!({"rw": 200})).is_empty());
}

#[test]
fn section_band_edges_match_the_mockup_thickness() {
    let s = systems()[1].clone();
    let e = drywall::host::band_edges(&s);
    assert_eq!(e.len(), 6);
    assert!((e[5] * 1000.0 - thickness(&s)).abs() < 1e-9, "{e:?}");
}
