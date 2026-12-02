// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drywall plugin (API 0.3): wall types of the drywall family (manifest `host_types`), drawn with
//! the wall tool; `host-fields` gives each drywall wall its frame, board, insulation and
//! consumable quantities and the system's indicative performance.

pub mod bom;
pub mod geom;
pub mod manifest;
pub mod system;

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
    }
}

/// The fields of a drywall wall of system `spec` (JSON rows for the host).
pub fn fields(spec: &system::DrywallSpec, w: &geom::WallShape) -> Value {
    let q = bom::quantities(spec, w);
    let p = bom::perf(spec);
    let row = |name: &str, unit: &str, value: Value| json!({ "name": name, "unit": unit, "value": value });
    json!([
        row("Drywall system", "text", json!(spec.code)),
        row("Studs (no.)", "number", json!(q.studs)),
        row("Studs (m)", "length", json!(q.stud_m)),
        row("Tracks (m)", "length", json!(q.track_m)),
        row("Boards side A (m²)", "area", json!(q.boards_a)),
        row("Boards side B (m²)", "area", json!(q.boards_b)),
        row("Full boards (no.)", "number", json!(q.full_boards)),
        row("Insulation (m²)", "area", json!(q.insulation)),
        row("Screws (no.)", "number", json!(q.screws)),
        row("Profile screws (no.)", "number", json!(q.profile_screws)),
        row("Anchors (no.)", "number", json!(q.anchors)),
        row("Seal tape (m)", "length", json!(q.seal_tape)),
        row("Joint tape (m)", "length", json!(q.joint_tape)),
        row("Compound (kg)", "number", json!(q.compound)),
        row("Rw (dB)", "number", json!(p.rw)),
        row("EI (min)", "number", json!(p.ei)),
        row("Weight (kg/m²)", "number", json!(p.kg)),
        row("Maximum height", "length", json!(p.hmax)),
        row("Taller than the maximum height", "text", json!(if w.outer_pts().iter().map(|q| q[1]).fold(0.0, f64::max) > p.hmax + 0.005 { "Yes" } else { "No" })),
    ])
}

/// `host-fields` for JSON texts.
pub fn host_fields(category: &str, ty: &str, shape: &str) -> String {
    let (Ok(spec), Ok(s)) = (serde_json::from_str::<system::DrywallSpec>(ty), serde_json::from_str::<Value>(shape)) else { return "[]".into() };
    if category != "wall" {
        return "[]".into();
    }
    fields(&spec, &shape_of(&s)).to_string()
}

#[cfg(target_arch = "wasm32")]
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
        fn regen(_ctx: Context, _kind: String, _ty: String, _data: Vec<u8>, _lod: u8) -> Output {
            Output { meshes: vec![], materials: vec![], instances: vec![], outline: vec![] }
        }
        fn symbol(_ctx: Context, _kind: String, _ty: String, _data: Vec<u8>, _view: ViewKind, _detail: Detail) -> Vec<Polyline> {
            Vec::new()
        }
        fn host_fields(category: String, ty: String, shape: String) -> String {
            crate::host_fields(&category, &ty, &shape)
        }
    }

    export!(Drywall);
}
