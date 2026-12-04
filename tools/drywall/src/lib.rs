// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drywall plugin (API 0.3): wall types of the drywall family (manifest `host_types`), drawn with
//! the wall tool; `host-fields` gives each drywall wall its frame, board, insulation and
//! consumable quantities and the system's indicative performance.

pub mod bom;
pub mod geom;
pub mod host;
pub mod manifest;
pub mod system;
pub mod tools;

use serde_json::{Value, json};

/// A wall shape from the host's JSON (`l`, `h`, `outer`, `holes`, `doors`).
pub fn shape_of(v: &Value) -> geom::WallShape {
    let pts = |v: &Value| -> Vec<geom::P> { v.as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?])).collect() };
    geom::WallShape {
        l: v["l"].as_f64().unwrap_or(0.0),
        h: v["h"].as_f64().unwrap_or(0.0),
        outer: v["outer"].is_array().then(|| pts(&v["outer"])),
        holes: v["holes"].as_array().into_iter().flatten().map(pts).collect(),
        doors: v["doors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| Some(geom::Door { x: d["x"].as_f64()?, w: d["w"].as_f64()?, h: d["h"].as_f64()? }))
            .collect(),
        added: v["data"]["grid"].as_array().into_iter().flatten().filter_map(|g| g["at"].as_f64()).collect(),
        removed: v["data"]["removed"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| (x * 1000.0).round() as i64).collect(),
        cuts: v["data"]["cuts"].as_array().into_iter().flatten().filter_map(|c| Some((c["at"].as_f64()?, c["along"].as_f64()?))).collect(),
        profiles: v["data"]["profiles"].as_array().into_iter().flatten().filter_map(|c| Some((c["at"].as_f64()?, c["profile"].as_str()?.to_owned()))).collect(),
        joins: v["joins"].as_array().into_iter().flatten().filter_map(|j| Some((j["s"].as_f64()?, j["kind"] == "L"))).collect(),
    }
}

/// The fields of a drywall wall of system `spec` (JSON rows for the host).
pub fn fields(spec: &system::DrywallSpec, w: &geom::WallShape) -> Value {
    let q = bom::quantities(spec, w);
    let p = bom::perf(spec);
    // Properties groups as the mockup's (JS renderSel): Identity, Frame, Quantities, Performance.
    let row = |name: &str, unit: &str, value: Value| {
        let group = match name {
            "Drywall system" => "Identity",
            "Stud profiles" | "Studs (no.)" | "Studs (m)" | "Tracks (m)" => "Frame",
            n if n.starts_with("Rw") || n.starts_with("EI") || n.starts_with("Weight") || n.contains("aximum height") || n == "Checks" || n == "Performance data" => "Performance",
            _ => "Quantities",
        };
        json!({ "name": name, "unit": unit, "value": value, "group": group })
    };
    json!([
        row("Drywall system", "text", json!(spec.code)),
        row("Studs (no.)", "number", json!(q.studs)),
        row("Studs (m)", "number", json!(q.stud_m)),
        row("Tracks (m)", "number", json!(q.track_m)),
        row("Boards side A (m²)", "area", json!(q.boards_a)),
        row("Boards side B (m²)", "area", json!(q.boards_b)),
        row("Full boards (no.)", "number", json!(q.full_boards)),
        row("Insulation (m²)", "area", json!(q.insulation)),
        row("Screws (no.)", "number", json!(q.screws)),
        row("Profile screws (no.)", "number", json!(q.profile_screws)),
        row("Anchors (no.)", "number", json!(q.anchors)),
        row("Seal tape (m)", "number", json!(q.seal_tape)),
        row("Joint tape (m)", "number", json!(q.joint_tape)),
        row("Compound (kg)", "number", json!(q.compound)),
        row("@grid", "data", grid(spec, w)),
        row("Stud profiles", "text", json!(bom::profiles(spec, w))),
        row("Performance data", "text", json!("Generic, not tested")),
        row("Rw (dB)", "number", json!(p.rw)),
        row("EI (min)", "number", json!(p.ei)),
        row("Weight (kg/m²)", "number", json!(p.kg)),
        row("Maximum height", "length", json!(p.hmax)),
        row("Taller than the maximum height", "text", json!(if w.outer_pts().iter().map(|q| q[1]).fold(0.0, f64::max) > p.hmax + 0.005 { "Yes" } else { "No" })),
        row("Checks", "text", json!(bom::checks(spec, w).iter().filter(|c| !c.ok).map(|c| c.text.clone()).collect::<Vec<_>>().join("; "))),
    ])
}

/// The studs as grid lines for the curtain-grid tools: `u` the studs of the first frame, `v` base and top.
pub fn grid(spec: &system::DrywallSpec, w: &geom::WallShape) -> Value {
    let top = w.outer_pts().iter().map(|q| q[1]).fold(0.0, f64::max);
    let mut u: Vec<f64> = vec![0.0, w.l];
    u.extend(geom::frames(spec, w, &[]).first().into_iter().flatten().map(|s| bom::r2(s.x * 10.0) / 10.0));
    u.sort_by(f64::total_cmp);
    u.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    // Each stud line's Properties (JS `renderSel` stud: profile, length, pinned).
    let fr = geom::frames(spec, w, &[]);
    let u_rows: Vec<Value> = u.iter().filter_map(|&at| {
        let ss: Vec<_> = fr.first()?.iter().filter(|s| (s.x - at).abs() < 0.002).collect();
        let s0 = ss.first()?;
        let prof = w.profiles.iter().find(|(a, _)| (a - at).abs() < 0.01).map(|(_, p)| p.clone())
            .unwrap_or_else(|| if s0.kind == geom::StudKind::Jamb && spec.jamb_ua { format!("UA{}", spec.prof) } else { format!("C{}", spec.prof) });
        let len: f64 = ss.iter().map(|s| s.y1 - s.y0).sum();
        let kind = match s0.kind { geom::StudKind::Jamb => "Jamb", geom::StudKind::Cripple => "Cripple", geom::StudKind::End => "End stud", geom::StudKind::Stud => "Stud" };
        Some(json!({ "at": at, "rows": [["Part", kind], ["Profile", prof], ["Length", format!("{:.2} m", len)], ["Pinned", if w.added.iter().any(|a| (a - at).abs() < 0.002) { "Yes" } else { "No" }]] }))
    }).collect();
    json!({ "length": w.l, "height": top, "u": u, "v": [0.0, top], "u_rows": u_rows })
}

/// The board layers as the wall type holds them («Edit Structure», JS `renderLayers`): those outside the
/// structure on side A, those inside on side B; the board from the material's name.
pub fn with_type_layers(mut spec: system::DrywallSpec, v: &Value) -> system::DrywallSpec {
    let Some(ls) = v["layers"].as_array().filter(|l| !l.is_empty()) else { return spec };
    let Some(core) = ls.iter().position(|l| l["function"] == "Structure") else { return spec };
    let old = spec.layers.clone();
    let board = |l: &Value, side: system::Side, i: usize| {
        let m = l["material"].as_str().unwrap_or_default();
        let known = ["GKFI", "GKF", "GKI", "GKB", "Acoustic", "High hardness"].into_iter().find(|k| m.contains(k));
        let prev = old.iter().filter(|x| x.side == side).nth(i);
        system::BoardLayer {
            side,
            board: known.map(str::to_owned).or(prev.map(|p| p.board.clone())).unwrap_or_else(|| "GKB".into()),
            t: l["mm"].as_f64().unwrap_or(12.5),
            w: prev.map_or(1200.0, |p| p.w),
            len: prev.map_or(2700.0, |p| p.len),
        }
    };
    let a: Vec<_> = ls[..core].iter().rev().enumerate().map(|(i, l)| board(l, system::Side::A, i)).collect();
    let b: Vec<_> = ls[core + 1..].iter().enumerate().map(|(i, l)| board(l, system::Side::B, i)).collect();
    spec.layers = a.into_iter().chain(b).collect();
    spec
}

/// The type's «Board width» / «Board length» rows (JS `renderLayers` w, len) on every board layer.
pub fn with_board_size(mut spec: system::DrywallSpec, ty: &str) -> system::DrywallSpec {
    let v: Value = serde_json::from_str(ty).unwrap_or_default();
    let num = |k: &str| v[k].as_f64().filter(|x| *x > 0.0);
    for l in &mut spec.layers {
        let b = l.side == system::Side::B;
        l.w = b.then(|| num("board_w_b")).flatten().or(num("board_w")).unwrap_or(l.w);
        l.len = b.then(|| num("board_len_b")).flatten().or(num("board_len")).unwrap_or(l.len);
    }
    spec
}

/// The system, the wall and where it stands, for kind `host:wall` (data: the host's shape JSON).
pub fn host_input(kind: &str, ty: &str, data: &[u8]) -> Option<(system::DrywallSpec, geom::WallShape, host::Frame)> {
    if kind != "host:wall" {
        return None;
    }
    let v: Value = serde_json::from_slice(data).ok()?;
    Some((with_board_size(with_type_layers(serde_json::from_str(ty).ok()?, &v), ty), shape_of(&v), host::Frame::of(&v)?))
}

/// `host-fields` for JSON texts.
pub fn host_fields(category: &str, ty: &str, shape: &str) -> String {
    let (Ok(spec), Ok(s)) = (serde_json::from_str::<system::DrywallSpec>(ty), serde_json::from_str::<Value>(shape)) else { return "[]".into() };
    if category != "wall" {
        return "[]".into();
    }
    fields(&with_board_size(with_type_layers(spec, &s), ty), &shape_of(&s)).to_string()
}

#[cfg(all(target_arch = "wasm32", feature = "guest"))]
mod guest {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "plugin" });

    use bimopen::plugin::types::*;
    use exports::bimopen::plugin::element::Guest;

    struct Drywall;

    impl Guest for Drywall {
        fn manifest() -> String {
            crate::manifest::manifest()
        }
        fn create(_kind: String, _ty: String, _inst: String, _points: Vec<Point2>) -> Vec<u8> {
            Vec::new()
        }
        fn upgrade(_kind: String, _schema: u32, data: Vec<u8>) -> Vec<u8> {
            data
        }
        fn regen(_ctx: Context, kind: String, ty: String, data: Vec<u8>, lod: u8) -> Output {
            let mut out = Output { meshes: vec![], materials: vec![], instances: vec![], outline: vec![] };
            let Some((spec, w, f)) = crate::host_input(&kind, &ty, &data) else { return out };
            // Coarse (lod 2): the wall's own layers only.
            if lod >= 2 {
                return out;
            }
            let (studs, tracks) = crate::host::boxes(&spec, &w, &f);
            for (key, col, list) in [("drywall-stud", (0.62, 0.66, 0.70, 1.0), studs), ("drywall-track", (0.50, 0.54, 0.58, 1.0), tracks)] {
                out.materials.push(Material { id: key.into(), base_color: col, texture: None, image: None, roughness: 0.4, sways: false, casts_shadow: true });
                out.meshes.push(unit_cube(key));
                out.instances.extend(list.into_iter().map(|t| Instance { mesh: key.into(), transform: t, tint: (1.0, 1.0, 1.0) }));
            }
            // Fine (lod 0): boards (side A cut away on the last third) and wool.
            if lod == 0 {
                for (board, t) in crate::host::board_boxes(&spec, &w, &f) {
                    let key = format!("drywall-{board}");
                    if !out.materials.iter().any(|m| m.id == key) {
                        let (r, g, b) = if board == "wool" { (0.93, 0.80, 0.45) } else { crate::host::board_col(&board) };
                        out.materials.push(Material { id: key.clone(), base_color: (r, g, b, 1.0), texture: None, image: None, roughness: 0.8, sways: false, casts_shadow: true });
                        out.meshes.push(unit_cube(&key));
                    }
                    out.instances.push(Instance { mesh: key, transform: t, tint: (1.0, 1.0, 1.0) });
                }
            }
            out
        }
        fn symbol(_ctx: Context, kind: String, ty: String, data: Vec<u8>, view: ViewKind, detail: Detail) -> Vec<Polyline> {
            let Some((spec, w, f)) = crate::host_input(&kind, &ty, &data) else { return Vec::new() };
            let pl = |points: Vec<[f64; 2]>, closed: bool| Polyline { points: points.into_iter().map(|q| Point2 { x: q[0], y: q[1] }).collect(), closed, fill: None, weight: 1 };
            match (view, detail) {
                (_, Detail::Coarse) => Vec::new(),
                (ViewKind::Plan, d) => {
                    let fills = if d == Detail::Fine { crate::host::plan_fills(&spec, &w, &f) } else { Vec::new() };
                    fills.into_iter().map(|(p, c, fill)| Polyline { fill, ..pl(p, c) }).chain(crate::host::plan_lines(&spec, &w, &f, d == Detail::Fine).into_iter().map(|p| pl(p, true))).collect()
                }
                (ViewKind::ThreeD, _) => Vec::new(),
                (_, d) => crate::host::elevation_lines(&spec, &w, d == Detail::Fine).into_iter().map(|(p, c, fill)| Polyline { fill, ..pl(p, c) }).collect(),
            }
        }
        fn labels(_ctx: Context, kind: String, ty: String, data: Vec<u8>, view: ViewKind, detail: Detail) -> Vec<Label> {
            let Some((spec, w, _)) = crate::host_input(&kind, &ty, &data) else { return Vec::new() };
            if detail != Detail::Fine || matches!(view, ViewKind::Plan | ViewKind::ThreeD) {
                return Vec::new();
            }
            crate::host::board_labels(&spec, &w).into_iter().map(|(p, text)| Label { at: Point2 { x: p[0], y: p[1] }, height: 0.7, text }).collect()
        }
        fn symbol3(_ctx: Context, kind: String, ty: String, data: Vec<u8>, view: ViewKind, detail: Detail) -> Vec<Polyline3> {
            let Some((spec, w, f)) = crate::host_input(&kind, &ty, &data) else { return Vec::new() };
            if view != ViewKind::Section || detail == Detail::Coarse {
                return Vec::new();
            }
            crate::host::section_fills(&spec, &w, &f, detail == Detail::Fine).into_iter().map(|(p, closed, fill, weight)| Polyline3 { points: p.into_iter().map(|q| Point3 { x: q[0], y: q[1], z: q[2] }).collect(), closed, fill, weight }).collect()
        }
        fn host_fields(category: String, ty: String, shape: String) -> String {
            crate::host_fields(&category, &ty, &shape)
        }
    }

    /// The unit cube 0..1 on every axis, flat-shaded.
    fn unit_cube(key: &str) -> Mesh {
        let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            ([-1.0, 0.0, 0.0], [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]]),
            ([1.0, 0.0, 0.0], [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]]),
            ([0.0, -1.0, 0.0], [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
            ([0.0, 1.0, 0.0], [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
            ([0.0, 0.0, -1.0], [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]]),
            ([0.0, 0.0, 1.0], [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]),
        ];
        for (n, q) in faces {
            let b = (positions.len() / 3) as u32;
            for p in q {
                positions.extend(p);
                normals.extend(n);
            }
            indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        Mesh { key: key.into(), positions, normals, uvs: vec![], sway: vec![], colors: vec![], instances: vec![], indices, material: key.into() }
    }

    export!(Drywall);
}
