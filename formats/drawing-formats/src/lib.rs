// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drawings of the views as an external command plugin: the host's `drawings` query (each
//! view's display list with its items' category, colour and phase) written as DGN, DWFx or HTML.

pub mod dgn;
pub mod dwfx;
pub mod dxf;
pub mod html;
pub mod pdf;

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
                "drawing-svg" => {
                    let o: serde_json::Value = serde_json::from_str(&_args).unwrap_or_default();
                    let path = o["path"].as_str().unwrap_or("drawing.svg").to_string();
                    let mut q = crate::drawings_args(&o);
                    q["boundaries"] = serde_json::json!(false);
                    q["svg"] = serde_json::json!(true);
                    q["titled"] = serde_json::json!(true);
                    q["scale"] = o["scale"].clone();
                    let v = crate::views(&document::query("drawings", &q.to_string())?)?.into_iter().next().ok_or("no view")?;
                    document::save_file(&path, v.svg.as_bytes());
                    Ok(path)
                }
                "drawing-pdf" => {
                    let o: serde_json::Value = serde_json::from_str(&_args).unwrap_or_default();
                    let path = o["path"].as_str().unwrap_or("drawing.pdf").to_string();
                    let info: serde_json::Value = serde_json::from_str(&document::query("info", "{}")?).unwrap_or_default();
                    let project = info["name"].as_str().unwrap_or("").to_string();
                    let ask = |q: serde_json::Value| -> Result<Vec<crate::View>, String> { crate::views(&document::query("drawings", &q.to_string())?) };
                    if o["print"].is_object() {
                        document::save_file(&path, &crate::pdf::print(&o["print"])?);
                        return Ok(path);
                    }
                    let sheets: Vec<serde_json::Value> = o["sheets"].as_array().cloned().unwrap_or_default();
                    let (views, title) = if sheets.is_empty() {
                        let mut q = crate::drawings_args(&o);
                        q["boundaries"] = serde_json::json!(false);
                        q["pdf"] = serde_json::json!(true);
                        q["scale"] = o["scale"].clone();
                        let v = ask(q)?;
                        let title = format!("{project} — {}", v.first().map(|v| v.name.as_str()).unwrap_or(""));
                        (v, title)
                    } else {
                        let mut all = Vec::new();
                        for id in sheets {
                            all.extend(ask(serde_json::json!({ "sheet": id, "pdf": true }))?);
                        }
                        (all, project)
                    };
                    document::save_file(&path, &crate::pdf::export(&views, &title));
                    Ok(path)
                }
                "drawing-csv" => {
                    let o: serde_json::Value = serde_json::from_str(&_args).unwrap_or_default();
                    let path = o["path"].as_str().unwrap_or("schedule.csv").to_string();
                    let s = &o["schedule"];
                    let rows: Vec<Vec<String>> = serde_json::from_str(&document::query("schedule", &s.to_string())?).map_err(|e| e.to_string())?;
                    document::save_file(&path, crate::text_options(s).text(&rows).as_bytes());
                    Ok(path)
                }
                "drawing-image" => {
                    let o: serde_json::Value = serde_json::from_str(&_args).unwrap_or_default();
                    let path = o["path"].as_str().unwrap_or("image.png").to_string();
                    let bytes = crate::image(&path, &o["pixels"])?;
                    document::save_file(&path, &bytes);
                    Ok(path)
                }
                "drawing-dxf" => {
                    let o: serde_json::Value = serde_json::from_str(&_args).unwrap_or_default();
                    let path = o["path"].as_str().unwrap_or("drawing.dxf").to_string();
                    let ext = path.rsplit('.').next().unwrap_or("dxf").to_ascii_lowercase();
                    let bytes = if o["view3d"].as_bool() == Some(true) && o["sheets"].as_array().is_none_or(|s| s.is_empty()) && o["section"].is_null() {
                        let view = serde_json::json!({ "view": o["view3d_view"] }).to_string();
                        let props: serde_json::Value = serde_json::from_str(&document::query("view_props", &view)?).unwrap_or_default();
                        let scale = props["scale"].as_f64().unwrap_or(1.0).max(1.0);
                        crate::dxf::export_3d(&ext, &crate::parts(&document::query("parts", &view)?), &o, scale)?
                    } else {
                        let v = crate::views(&document::query("drawings", &crate::drawings_args(&o).to_string())?)?.into_iter().next().ok_or("no view")?;
                        let shared: Option<[f64; 3]> = serde_json::from_str(&document::query("shared", "{}")?).ok().flatten();
                        crate::dxf::export(&ext, v, &o, map.as_ref(), shared.map(|s| (bimopen_geom::V2::new(s[0], s[1]), s[2])))?
                    };
                    document::save_file(&path, &bytes);
                    Ok(path)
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
    /// How a PDF page draws it (asked with `pdf`).
    pub pdf: Value,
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
    /// Its paper (m): a sheet's, or a view laid on paper (asked with `pdf`).
    pub paper: Option<bimopen_geom::V2>,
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
    v.as_array().ok_or("drawings")?.iter().map(view).collect()
}

/// One view of the host's answer.
pub fn view(w: &Value) -> Result<View, String> {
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
            pdf: m["pdf"].clone(),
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
        paper: w["paper"].as_array().map(|p| bimopen_geom::V2::new(p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0))),
    })
}

/// The plugin's commands, on File ▸ Export.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Drawing formats" },
        "formats": [
            { "name": "DWG / DXF", "extensions": ["dxf", "dwg"], "export": "drawing-dxf" },
            { "name": "DGN", "extensions": ["dgn"], "export": "drawing-dgn" },
            { "name": "DWFx", "extensions": ["dwfx"], "export": "drawing-dwfx" },
            { "name": "HTML", "extensions": ["html"], "export": "drawing-html" },
            { "name": "SVG", "extensions": ["svg"], "export": "drawing-svg" },
            { "name": "PDF", "extensions": ["pdf"], "export": "drawing-pdf" },
            { "name": "PNG", "extensions": ["png"], "export": "drawing-image" },
            { "name": "CSV", "extensions": ["csv", "txt"], "export": "drawing-csv" },
            { "name": "JPEG/BMP/TIFF", "extensions": ["jpg", "jpeg", "bmp", "tif", "tiff"], "export": "drawing-image" }
        ],
        "commands": [
            { "id": "drawing-dxf", "label": "DWG / DXF", "place": "none", "tip": "" },
            { "id": "drawing-dgn", "label": "DGN…", "place": "export", "tip": "The view as a 2D DGN drawing, a level per CAD layer" },
            { "id": "drawing-dwfx", "label": "DWFx…", "place": "export", "tip": "The views as a DWFx document, a page per view and a layer per CAD layer" },
            { "id": "drawing-html", "label": "HTML…", "place": "export", "tip": "The views as one web page, each as a drawing" },
            { "id": "drawing-svg", "label": "SVG", "place": "none", "tip": "" },
            { "id": "drawing-pdf", "label": "PDF", "place": "none", "tip": "" },
            { "id": "drawing-image", "label": "Image", "place": "none", "tip": "" },
            { "id": "drawing-csv", "label": "CSV", "place": "none", "tip": "" }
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

/// A 3D view's element part, as the host's `parts` query gives it.
pub struct Part3 {
    /// Its category's name.
    pub category: String,
    /// Its colour (linear rgba).
    pub color: [f32; 4],
    /// Its triangles (metres).
    pub tris: Vec<[bimopen_geom::V3; 3]>,
}

/// The parts of a `parts` answer.
pub fn parts(json: &str) -> Vec<Part3> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    v.as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let n: Vec<f64> = p["tris"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            let q = |c: &[f64]| bimopen_geom::V3::new(c[0], c[1], c[2]);
            Part3 {
                category: p["category"].as_str().unwrap_or("").into(),
                color: std::array::from_fn(|i| p["color"][i].as_f64().unwrap_or(1.0) as f32),
                tris: n.chunks_exact(9).map(|c| [q(&c[0..3]), q(&c[3..6]), q(&c[6..9])]).collect(),
            }
        })
        .collect()
}

/// The `drawings` query of an export's options: its sheet, section or level, with the plan's
/// rooms as polylines when the settings ask.
pub fn drawings_args(o: &Value) -> Value {
    let mut q = json!({});
    if let Some(s) = o["sheets"].as_array().and_then(|s| s.first()) {
        q["sheet"] = s.clone();
    } else if !o["section"].is_null() {
        q["section"] = o["section"].clone();
    } else {
        if !o["level"].is_null() {
            q["level"] = o["level"].clone();
        }
        q["boundaries"] = json!(o["args"]["room_polylines"].as_bool() == Some(true));
    }
    q
}

/// An image file of the format `path`'s extension says, from the host's pixels `[w, h, RGBA in
/// base64]`.
pub fn image(path: &str, px: &Value) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let (w, h) = (px[0].as_u64().ok_or("no image")? as u32, px[1].as_u64().ok_or("no image")? as u32);
    let rgba = base64::engine::general_purpose::STANDARD.decode(px[2].as_str().ok_or("no image")?).map_err(|e| e.to_string())?;
    let rgb = || rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>();
    use bimopen_image_write as f;
    Ok(match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => f::jpeg(w, h, &rgb(), 92),
        "bmp" => f::bmp(w, h, &rgb()),
        "tif" | "tiff" => f::tiff(w, h, &rgb()),
        _ => f::png_rgba(w, h, rgba)?,
    })
}

/// «Export Schedule»'s options as the host gives them.
pub fn text_options(s: &Value) -> bimopen_text_write::TextExport {
    use bimopen_text_write::{Qualifier, TextExport};
    TextExport {
        delimiter: s["delimiter"].as_str().and_then(|d| d.chars().next()).unwrap_or(';'),
        qualifier: match s["qualifier"].as_str() {
            Some("Double") => Qualifier::Double,
            Some("Single") => Qualifier::Single,
            Some("None") => Qualifier::None,
            _ => Qualifier::WhenNeeded,
        },
        all_headings: s["all_headings"].as_bool().unwrap_or(true),
        group_rows: s["group_rows"].as_bool().unwrap_or(true),
    }
}
