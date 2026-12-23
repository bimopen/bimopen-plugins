// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The quantities of a drywall wall (the schedule fields) and its indicative performance,
//! ported from their JavaScript version.

use crate::geom::{self, StudKind, TrackKind, WallShape};
use crate::system::{DrywallSpec, FrameKind, Side, board_kg};

/// Rounds to centimetres / hundredths.
pub fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Indicative performance of a system ("not tested").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perf {
    /// Sound reduction index (dB).
    pub rw: i64,
    /// Fire resistance (minutes).
    pub ei: i64,
    /// Weight (kg/m²).
    pub kg: i64,
    /// Maximum height (m).
    pub hmax: f64,
}

/// Maximum height of a frame (m).
pub fn hmax(prof: f64, spacing: f64, layers: usize, frame: FrameKind) -> f64 {
    let base = match prof as i64 {
        50 => 2.6,
        75 => 3.5,
        100 => 4.5,
        _ => 3.0,
    };
    let sp = match spacing as i64 {
        400 => 1.1,
        300 => 1.2,
        _ => 1.0,
    };
    r2(base * sp * if layers >= 2 { 1.15 } else { 1.0 } * if frame == FrameKind::Single { 1.0 } else { 1.1 })
}

/// The indicative performance of `spec`.
pub fn perf(spec: &DrywallSpec) -> Perf {
    let a = spec.layers.iter().filter(|l| l.side == Side::A).count() as i64;
    let b = spec.layers.len() as i64 - a;
    let n = a + b;
    let fr = spec.frame;
    let rw = 30
        + n * 5
        + if spec.wool > 0.0 { 6 } else { 0 }
        + match fr {
            FrameKind::Staggered => 5,
            FrameKind::Double => 12,
            FrameKind::Triple => 16,
            FrameKind::Single => 0,
        }
        + (spec.prof / 50.0).round() as i64;
    let side_b = |x: i64| if b != 0 { b } else { x };
    let fire = if spec.layers.iter().any(|l| l.board.starts_with("GKF")) {
        30 * 4.min((if a != 0 { a } else { 1 }).min(side_b(a))) + 30
    } else {
        30 * a.min(side_b(a))
    };
    let kg = spec.layers.iter().map(|l| board_kg(&l.board)).sum::<f64>() + 5.0 * fr.count() as f64 + spec.wool / 1000.0 * spec.density;
    Perf { rw, ei: fire.min(120), kg: kg.round() as i64, hmax: hmax(spec.prof, spec.spacing, a.max(b) as usize, fr) }
}

/// The quantities of one wall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quantities {
    /// Net area (m²).
    pub net_area: f64,
    /// Studs (pieces), jambs of doubled C counted twice.
    pub studs: usize,
    /// Stud length (m).
    pub stud_m: f64,
    /// Track length (m).
    pub track_m: f64,
    /// Board area of side A and B (m²).
    pub boards_a: f64,
    /// Board area of side B (m²).
    pub boards_b: f64,
    /// Full boards after packing.
    pub full_boards: usize,
    /// Insulation (m²).
    pub insulation: f64,
    /// Board screws.
    pub screws: i64,
    /// Profile screws or crimps.
    pub profile_screws: usize,
    /// Anchors.
    pub anchors: i64,
    /// Seal tape (m).
    pub seal_tape: f64,
    /// Joint tape (m).
    pub joint_tape: f64,
    /// Compound (kg).
    pub compound: f64,
}

/// The quantities of wall `w` of system `spec`.
pub fn quantities(spec: &DrywallSpec, w: &WallShape) -> Quantities {
    let an = w.net_area();
    let fr = geom::frames(spec, w, &[]);
    let mut studs = 0;
    let mut stud_m = 0.0;
    for f in &fr {
        for s in f {
            let n = if s.kind == StudKind::Jamb && !spec.jamb_ua { 2 } else { 1 };
            studs += n;
            stud_m += n as f64 * r2(s.y1 - s.y0);
        }
    }
    let trk = geom::tracks(w);
    let per_frame = if spec.frame == FrameKind::Staggered { 1.0 } else { spec.frame.count() as f64 };
    let track_m = trk.iter().map(|t| t.len()).sum::<f64>() * per_frame;
    let seg: Vec<_> = trk.iter().filter(|t| matches!(t.kind, TrackKind::Floor | TrackKind::Ceiling)).collect();
    let anch = seg.iter().map(|t| (t.len() / 0.8).ceil() as i64 + 1).sum::<i64>() + (w.top_at(0.0) / 0.8).ceil() as i64 + (w.top_at(w.l) / 0.8).ceil() as i64 + 2;
    let anchors = anch * if matches!(spec.frame, FrameKind::Single | FrameKind::Staggered) { 1 } else { spec.frame.count() as i64 };
    let (mut full, mut screws, mut tape) = (0, 0, 0.0);
    let mut idx = [0usize; 2];
    for l in &spec.layers {
        let si = usize::from(l.side == Side::B);
        let i = idx[si];
        idx[si] += 1;
        let pcs = geom::boards(spec, l, i, w);
        full += geom::pack(&pcs, l.w / 1000.0, l.len / 1000.0);
        let last = i == spec.layers.iter().filter(|x| x.side == l.side).count() - 1;
        screws += (an * if last { 20.0 } else { 9.0 }).round() as i64;
        if last {
            tape += an * 1.5;
        }
    }
    let sides = [Side::A, Side::B].iter().filter(|s| spec.layers.iter().any(|l| l.side == **s)).count() as f64;
    let compound = spec.layers.len() as f64 * an * 0.25 + sides * an * 0.1;
    let insulation = if spec.wool > 0.0 { r2(an * 1.05 * if matches!(spec.frame, FrameKind::Double | FrameKind::Triple) { 2.0 } else { 1.0 }) } else { 0.0 };
    let profile_screws = fr.iter().map(|f| f.iter().filter(|s| s.kind == StudKind::Jamb).count() * 4 + f.iter().filter(|s| s.kind == StudKind::Cripple).count() * 2).sum();
    let side = |sd| r2(spec.layers.iter().filter(|l| l.side == sd).count() as f64 * an);
    Quantities {
        net_area: r2(an),
        studs,
        stud_m: r2(stud_m),
        track_m: r2(track_m),
        boards_a: side(Side::A),
        boards_b: side(Side::B),
        full_boards: full,
        insulation,
        screws,
        profile_screws,
        anchors,
        seal_tape: r2(seg.iter().map(|t| t.len()).sum::<f64>() + w.top_at(0.0) + w.top_at(w.l)),
        joint_tape: r2(tape),
        compound: r2(compound),
    }
}

/// A check: passed, and its message key (JS `renderChk`).
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// True when it passes.
    pub ok: bool,
    /// What it says (English, translated by the host).
    pub text: String,
}

/// The checks of a drywall wall (JS `renderChk`): height, joints on studs, joints at jambs.
pub fn checks(spec: &DrywallSpec, w: &WallShape) -> Vec<Check> {
    let h = w.outer_pts().iter().map(|q| q[1]).fold(0.0, f64::max);
    let a = [Side::A, Side::B].map(|s| spec.layers.iter().filter(|l| l.side == s).count()).into_iter().max().unwrap_or(0);
    let hm = hmax(spec.prof, spec.spacing, a, spec.frame);
    let s = spec.spacing / 1000.0;
    let joints = spec.layers.iter().any(|l| (l.w / 1000.0 / s - (l.w / 1000.0 / s).round()).abs() > 1e-6);
    let mut idx = [0usize; 2];
    let dj = spec.layers.iter().any(|l| {
        let k = (l.side == Side::B) as usize;
        let i = idx[k];
        idx[k] += 1;
        geom::boards(spec, l, i, w).iter().any(|p| p.y == 0.0 && w.doors.iter().any(|d| (p.x + p.w - d.x).abs() < 0.001 || (p.x - d.x - d.w).abs() < 0.001))
    });
    vec![
        Check { ok: h <= hm, text: if h > hm { format!("Height {} m over the maximum {hm} m", r2(h)) } else { format!("Height {} m within the maximum {hm} m", r2(h)) } },
        Check { ok: !joints, text: if joints { "Board width not a multiple of the spacing: some joints miss a stud".into() } else { "Every vertical joint is on a stud".into() } },
        Check { ok: !dj, text: if dj { "Joint aligned with a jamb: prefer L-cut boards around the opening".into() } else { "No joint aligned with a jamb".into() } },
    ]
}

/// The studs by profile (JS `bom` stud rows `C75 · …`), a line given another profile counted under it.
pub fn profiles(spec: &DrywallSpec, w: &WallShape) -> String {
    let mut n: std::collections::BTreeMap<String, usize> = Default::default();
    for s in geom::frames(spec, w, &[]).iter().flatten() {
        let p = w.profiles.iter().find(|(at, _)| (at - s.x).abs() < 0.01).map(|(_, p)| p.clone());
        let p = p.unwrap_or_else(|| if s.kind == StudKind::Jamb && spec.jamb_ua { format!("UA{}", spec.prof) } else { format!("C{}", spec.prof) });
        *n.entry(p).or_default() += 1;
    }
    n.into_iter().map(|(p, k)| format!("{p} × {k}")).collect::<Vec<_>>().join("; ")
}

/// The bill of materials' rows (JS `bom`): frame, boards, insulation, consumables, each `[item, quantity, unit]`
/// (boards: `[layer, pieces, full boards, m², waste]`).
pub fn bom_rows(spec: &DrywallSpec, w: &WallShape) -> [Vec<Vec<String>>; 4] {
    let an = w.net_area();
    let fr = geom::frames(spec, w, &[]);
    let mut studs: Vec<(String, usize)> = Vec::new();
    for s in fr.iter().flatten() {
        let prof = if s.kind == StudKind::Jamb && spec.jamb_ua { format!("UA{}", spec.prof) } else { format!("C{}", spec.prof) };
        let k = format!("{prof} · {:.2} m", r2(s.y1 - s.y0));
        let n = if s.kind == StudKind::Jamb && !spec.jamb_ua { 2 } else { 1 };
        match studs.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 += n,
            None => studs.push((k, n)),
        }
    }
    let q = quantities(spec, w);
    let track = if spec.frame == FrameKind::Staggered { spec.prof + 25.0 } else { spec.prof };
    let row = |a: String, b: String, c: &str| vec![a, b, c.to_string()];
    let mut frame: Vec<Vec<String>> = studs.iter().map(|(k, n)| row(k.clone(), n.to_string(), "pcs")).collect();
    frame.push(row(format!("Track U{track} (floor, ceiling, header)"), format!("{}", q.track_m), "m"));
    frame.push(row("Track bars 3 m".into(), format!("{}", (q.track_m * 1.05 / 3.0).ceil()), "pcs"));
    frame.push(row("Studs total".into(), format!("{}", q.stud_m), "m"));
    frame.push(row("Stud bars 3 m".into(), format!("{}", (q.stud_m * 1.05 / 3.0).ceil()), "pcs"));
    let mut boards = Vec::new();
    let mut idx = [0usize; 2];
    for l in &spec.layers {
        let si = usize::from(l.side == Side::B);
        let i = idx[si];
        idx[si] += 1;
        let pcs = geom::boards(spec, l, i, w);
        let n = geom::pack(&pcs, l.w / 1000.0, l.len / 1000.0);
        let area: f64 = pcs.iter().map(|p| p.area).sum();
        let full = n as f64 * l.w * l.len / 1e6;
        let key = format!("{}{}", if si == 0 { "A" } else { "B" }, i + 1);
        boards.push(vec![format!("{key} · {} {} × {} × {}", l.board, l.t, l.w, l.len), pcs.len().to_string(), n.to_string(), format!("{}", r2(full)), format!("{} %", ((full / area.max(1e-9) - 1.0) * 100.0).round())]);
    }
    let ins = if spec.wool > 0.0 { vec![row(format!("Mineral wool {} mm {} kg/m³", spec.wool, spec.density), format!("{}", q.insulation), "m²")] } else { vec![row("Air (no insulation)".into(), "0".into(), "")] };
    let cons = vec![
        row("Screws".into(), q.screws.to_string(), "pcs"),
        row("Profile screws/punching".into(), q.profile_screws.to_string(), "pcs"),
        row("Anchors (0.8 m spacing)".into(), q.anchors.to_string(), "pcs"),
        row("Acoustic tape".into(), format!("{}", q.seal_tape), "m"),
        row("Joint tape".into(), format!("{}", q.joint_tape), "m"),
        row("Compound".into(), format!("{}", q.compound), "kg"),
        row("Corner beads".into(), "0".into(), "m (jambs covered by the door frame)"),
    ];
    let _ = an;
    [frame, boards, ins, cons]
}
