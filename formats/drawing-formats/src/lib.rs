// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drawings of the views as an external command plugin: the host's `drawings` query (each
//! view's display list with its items' category, colour and phase) written as DGN, DWFx or HTML.

pub mod dgn;
pub mod dwfx;
pub mod html;

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct DrawingFormats;

    impl Guest for DrawingFormats {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, _args: String) -> Result<String, String> {
            let map: Option<serde_json::Value> = document::query("setting", r#"{"key":"cad_export_layers"}"#)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .filter(|v: &serde_json::Value| !v.is_null());
            match id.as_str() {
                "drawing-dgn" => {
                    let views = crate::views(&document::query("drawings", "{}")?)?;
                    let v = views.first().ok_or("no view")?;
                    document::save_file("drawing.dgn", &crate::dgn::export(v, map.as_ref()));
                    Ok(v.name.clone())
                }
                "drawing-dwfx" => {
                    let views = crate::views(&document::query("drawings", r#"{"else_all":true,"outlines":true}"#)?)?;
                    document::save_file("drawings.dwfx", &crate::dwfx::export(&views, map.as_ref())?);
                    Ok(format!("{} views", views.len()))
                }
                "drawing-html" => {
                    let views = crate::views(&document::query("drawings", r#"{"else_all":true,"svg":true}"#)?)?;
                    let info: serde_json::Value = serde_json::from_str(&document::query("info", "{}")?).unwrap_or_default();
                    document::save_file("drawings.html", &crate::html::export(&views, info["name"].as_str().unwrap_or("")));
                    Ok(format!("{} views", views.len()))
                }
                _ => Err(format!("unknown command {id}")),
            }
        }
        fn preview(_id: String, _args: String) -> String {
            String::new()
        }
    }
    export!(DrawingFormats);
}

use bimopen_kernel::display::{DisplayList, Item, Pen, Prim};
use serde_json::{Value, json};

/// What the host says of an item of a view.
#[derive(Clone, Debug, Default)]
pub struct Meta {
    /// Its element's category: key and label.
    pub cat: Option<(String, String)>,
    /// Its element's type name.
    pub type_name: Option<String>,
    /// Its printed colour.
    pub rgb: [u8; 3],
    /// Its phase layer suffix (`-DEMO`…).
    pub phase: String,
    /// A text's letters as closed outlines (asked with `outlines`).
    pub outline: Vec<Vec<bimopen_geom::V2>>,
}

impl Meta {
    /// Its CAD layer: the project's export layers `map`, else by its category.
    pub fn layer(&self, map: Option<&Value>, it: &Item) -> String {
        let model_line = self.cat.as_ref().is_some_and(|c| c.0 == "ModelLine");
        bimopen_cad_layers::cad_layer(
            map,
            self.cat.as_ref().map(|(k, l)| (k.as_str(), l.as_str())),
            self.type_name.as_deref().filter(|_| model_line),
            it.pen == Pen::Cut,
            matches!(it.prim, Prim::Text { .. }),
            matches!(it.pen, Pen::Grid),
        )
    }
}

/// A view drawn, as the host's `drawings` query gives it.
pub struct View {
    /// The view, sheet or level.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// Its scale (1:n; sheets 1).
    pub scale: f64,
    /// What it draws.
    pub dl: DisplayList,
    /// What the host says of each item.
    pub meta: Vec<Meta>,
    /// The view as the SVG the program draws (asked with `svg`).
    pub svg: String,
}

impl View {
    /// The plain items a drawing exports (no pick or region helpers), with what the host says of each.
    pub fn drawn(&self) -> impl Iterator<Item = (&Item, &Meta)> {
        self.dl.items.iter().zip(&self.meta).filter(|(it, _)| !matches!(it.pen, Pen::Hit | Pen::Region))
    }
}

/// The views of a `drawings` answer.
pub fn views(json: &str) -> Result<Vec<View>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    v.as_array()
        .ok_or("drawings")?
        .iter()
        .map(|w| {
            let dl: DisplayList = serde_json::from_value(w["dl"].clone()).map_err(|e| e.to_string())?;
            let meta = w["meta"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| Meta {
                    cat: m["cat"].as_str().map(|k| (k.to_string(), m["label"].as_str().unwrap_or("").to_string())),
                    type_name: m["type"].as_str().map(str::to_string),
                    rgb: std::array::from_fn(|i| m["rgb"][i].as_u64().unwrap_or(0) as u8),
                    phase: m["phase"].as_str().unwrap_or("").to_string(),
                    outline: m["outline"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|l| {
                            l.as_array()
                                .into_iter()
                                .flatten()
                                .map(|q| bimopen_geom::V2::new(q[0].as_f64().unwrap_or(0.0), q[1].as_f64().unwrap_or(0.0)))
                                .collect()
                        })
                        .collect(),
                })
                .collect();
            Ok(View {
                id: w["id"].as_u64().unwrap_or(0),
                name: w["name"].as_str().unwrap_or("").to_string(),
                scale: w["scale"].as_f64().unwrap_or(1.0),
                dl,
                meta,
                svg: w["svg"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// The plugin's commands, on File ▸ Export.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Drawing formats" },
        "commands": [
            { "id": "drawing-dgn", "label": "DGN…", "place": "export", "tip": "The view as a 2D DGN drawing, a level per CAD layer" },
            { "id": "drawing-dwfx", "label": "DWFx…", "place": "export", "tip": "The views as a DWFx document, a page per view and a layer per CAD layer" },
            { "id": "drawing-html", "label": "HTML…", "place": "export", "tip": "The views as one web page, each as a drawing" }
        ]
    })
    .to_string()
}

/// Points along an arc, counter-clockwise from `a0` to `a1`.
pub fn arc_points(c: bimopen_geom::V2, r: f64, a0: f64, mut a1: f64) -> Vec<bimopen_geom::V2> {
    while a1 <= a0 {
        a1 += std::f64::consts::TAU;
    }
    let n = (((a1 - a0) / std::f64::consts::TAU) * 48.0).ceil().max(2.0) as usize;
    (0..=n).map(|i| a0 + (a1 - a0) * i as f64 / n as f64).map(|a| c + bimopen_geom::V2::new(a.cos() * r, a.sin() * r)).collect()
}
