// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The quantities of a 4 × 2.70 wall with a 0.90 × 2.10 door equal the reference values
//! (from running the JavaScript version of the same functions).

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
fn picker_filters_the_systems_by_performance_and_category() {
    use drywall::manifest::pick;
    use serde_json::json;
    assert_eq!(pick(&json!({})).len(), 11);
    let fire = pick(&json!({"ei": 90}));
    assert!(!fire.is_empty() && fire.iter().all(|(s, p)| p.ei >= 90 && s.layers.iter().any(|l| l.board.starts_with("GKF"))));
    assert!(pick(&json!({"category": "Counter-wall"})).iter().all(|(s, _)| s.category == "Counter-wall"));
    assert!(pick(&json!({"rw": 200})).is_empty());
}

#[test]
fn section_band_edges_match_the_system_thickness() {
    let s = systems()[1].clone();
    let e = drywall::host::band_edges(&s);
    assert_eq!(e.len(), 6);
    assert!((e[5] * 1000.0 - thickness(&s)).abs() < 1e-9, "{e:?}");
}

#[test]
fn checks_height_and_stud_joints_pass_on_the_worked_example() {
    let c = drywall::bom::checks(&systems()[1], &wall());
    assert!(c[0].ok && c[1].ok, "{c:?}");
}

#[test]
fn board_layout_shows_the_chosen_layer() {
    let mut s = systems()[1].clone();
    let wool = drywall::host::elevation_lines(&s, &wall(), true).iter().filter(|l| !l.1).count();
    s.show = "B1".into();
    let b1 = drywall::host::elevation_lines(&s, &wall(), true);
    let filled = b1.iter().filter(|l| l.2.is_some_and(|c| c == drywall::host::board_col("GKB"))).count();
    assert!(wool > 20 && filled >= 4, "{wool} {filled}");
}

#[test]
fn t_and_l_junctions_add_their_studs() {
    let s = systems()[1].clone();
    let n = |w: &WallShape| drywall::geom::frames(&s, w, &[])[0].len();
    let base = n(&wall());
    let t = WallShape { joins: vec![(1.0, false)], ..wall() };
    let l = WallShape { joins: vec![(4.0, true)], ..wall() };
    assert_eq!((n(&t), n(&l)), (base + 1, base + 1));
}

#[test]
fn grid_commands_add_remove_and_cut_studs() {
    let s = systems()[1].clone();
    let n = |w: &WallShape| drywall::geom::frames(&s, w, &[])[0].len();
    let base = n(&wall());
    assert_eq!(n(&WallShape { added: vec![1.0], ..wall() }), base + 1);
    assert_eq!(n(&WallShape { removed: vec![600], ..wall() }), base - 1);
    assert_eq!(n(&WallShape { cuts: vec![(0.6, 1.0)], ..wall() }), base - 1);
}

#[test]
fn a_stud_line_takes_another_profile() {
    let s = systems()[1].clone();
    let w = WallShape { profiles: vec![(0.6, "C100".into())], ..wall() };
    assert!(drywall::bom::profiles(&s, &w).contains("C100 × 1"), "{}", drywall::bom::profiles(&s, &w));
}

#[test]
fn board_layers_follow_the_wall_type_structure() {
    let v = serde_json::json!({ "layers": [
        { "function": "Finish", "material": "Plasterboard GKF", "mm": 15.0 },
        { "function": "Finish", "material": "Plasterboard GKB", "mm": 12.5 },
        { "function": "Structure", "material": "Metal studs", "mm": 75.0 },
        { "function": "Finish", "material": "Plasterboard GKI", "mm": 12.5 } ] });
    let s = drywall::with_type_layers(systems()[1].clone(), &v);
    let k: Vec<_> = s.layers.iter().map(|l| (l.side, l.board.as_str(), l.t)).collect();
    use drywall::system::Side::*;
    assert_eq!(k, vec![(A, "GKB", 12.5), (A, "GKF", 15.0), (B, "GKI", 12.5)]);
}

#[test]
fn type_board_size_rows_set_every_layer() {
    let s = drywall::with_board_size(systems()[1].clone(), r#"{"board_w":625,"board_len":3000}"#);
    assert!(s.layers.iter().all(|l| l.w == 625.0 && l.len == 3000.0));
    let p = drywall::with_board_size(systems()[1].clone(), r#"{"board_w":625,"board_w_b":900}"#);
    assert!(p.layers.iter().all(|l| l.w == if l.side == drywall::system::Side::B { 900.0 } else { 625.0 }));
    let k = drywall::with_board_size(systems()[1].clone(), "{}");
    assert!(k.layers.iter().zip(&systems()[1].layers).all(|(a, b)| a.w == b.w && a.len == b.len));
}

#[test]
fn fine_3d_has_boards_cut_away_and_wool() {
    use drywall::host::{Frame, board_boxes};
    let f = Frame { a: [0.0, 0.0], dir: [1.0, 0.0], ext: [0.0, 1.0], half: 0.0625, z0: 0.0 };
    let b = board_boxes(&systems()[1], &wall(), &f);
    assert!(b.iter().any(|x| x.0 == "wool") && b.iter().filter(|x| x.0 == "GKB").count() >= 4);
}

#[test]
fn offcut_numbers_on_the_board_layout() {
    let mut s = systems()[1].clone();
    s.show = "A1".into();
    let l = drywall::host::board_labels(&s, &wall());
    assert!(l.iter().any(|x| x.1 == "A1-1") && l.iter().any(|x| x.1.contains('×')), "{l:?}");
}

#[test]
fn plan_fine_fills_boards_and_wool() {
    let f = drywall::host::Frame { a: [0.0, 0.0], dir: [1.0, 0.0], ext: [0.0, 1.0], half: 0.0625, z0: 0.0 };
    let p = drywall::host::plan_fills(&systems()[1], &wall(), &f);
    // Two runs (the door cuts the wall), four boards and one wave each.
    assert_eq!(p.iter().filter(|x| x.2.is_some()).count(), 8);
    assert_eq!(p.iter().filter(|x| !x.1).count(), 2);
}

#[test]
fn section_fills_boards_wool_and_tracks() {
    use drywall::host::{Frame, section_fills};
    let f = Frame { a: [0.0, 0.0], dir: [1.0, 0.0], ext: [0.0, 1.0], half: 0.0625, z0: 0.0 };
    let s = &systems()[1];
    let fine = section_fills(s, &wall(), &f, true);
    let boards = fine.iter().filter(|x| x.1 && x.2.is_some()).count();
    assert_eq!(boards, s.layers.len());
    assert!(fine.iter().any(|x| x.3 == 3), "U tracks at fine");
    assert!(section_fills(s, &wall(), &f, false).iter().all(|x| x.3 == 1));
}

#[test]
fn performance_rows_carry_not_tested_badge() {
    let spec = systems().into_iter().next().unwrap();
    let w = drywall::geom::WallShape::rect(4.0, 2.7);
    let f = drywall::fields(&spec, &w);
    let r = f.as_array().unwrap().iter().find(|r| r["name"] == "Performance data").unwrap();
    assert_eq!((r["value"].as_str(), r["group"].as_str()), (Some("Generic, not tested"), Some("Performance")));
}
