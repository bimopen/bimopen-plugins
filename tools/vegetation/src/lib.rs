// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Site plugin (API 0.1): Plant, Lawn, Hedge, Road, Path, Parking, ParkingArea, Grading.

pub mod manifest;
pub mod season;

#[cfg(target_arch = "wasm32")]
mod guest {
wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "plugin" });

use exports::bimopen::plugin::element::Guest;
use bimopen::plugin::types::*;

struct Site;


impl Guest for Site {
    fn manifest() -> String { crate::manifest::manifest() }
    fn create(kind: String, _ty: String, inst: String, points: Vec<Point2>) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "kind": kind, "inst": serde_json::from_str::<serde_json::Value>(&inst).unwrap_or_default(),
            "pts": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>() })).unwrap_or_default()
    }
    fn upgrade(_kind: String, _schema: u32, data: Vec<u8>) -> Vec<u8> { data }
    fn regen(_ctx: Context, _kind: String, _ty: String, data: Vec<u8>, _lod: u8) -> Output {
        let pts = points(&data);
        let z = bimopen::plugin::host::terrain_heights(&pts);
        let _ = z;
        Output { meshes: vec![], materials: vec![], instances: vec![], outline: pts }
    }
    fn symbol(_ctx: Context, _kind: String, _ty: String, data: Vec<u8>, _v: ViewKind, _d: Detail) -> Vec<Polyline> {
        vec![Polyline { points: points(&data), closed: true, fill: None, weight: 1 }]
    }
}

fn points(data: &[u8]) -> Vec<Point2> {
    let v: serde_json::Value = serde_json::from_slice(data).unwrap_or_default();
    v["pts"].as_array().into_iter().flatten()
        .filter_map(|p| Some(Point2 { x: p[0].as_f64()?, y: p[1].as_f64()? })).collect()
}

export!(Site);
}
