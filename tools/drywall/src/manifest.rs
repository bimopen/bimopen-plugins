// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Manifest JSON: the catalogue's wall types (`host_types`) and the translations.

use crate::system::{DrywallSpec, Side, systems};
use serde_json::{Value, json};

/// The family name, prefix of the type names.
pub const FAMILY: &str = "Drywall";

/// A system's wall type name.
pub fn type_name(s: &DrywallSpec) -> String {
    format!("{FAMILY} - {}", s.code)
}

/// The wall layers of system `s`: side A outermost first, the frame, side B.
pub fn layers(s: &DrywallSpec) -> Value {
    let board = |l: &crate::system::BoardLayer| json!({ "function": "Finish", "material": format!("Plasterboard {}", l.board), "mm": l.t });
    let mut v: Vec<Value> = s.layers.iter().filter(|l| l.side == Side::A).rev().map(board).collect();
    v.push(json!({ "function": "Structure", "material": "Metal studs and insulation", "mm": crate::geom::depth(s) }));
    v.extend(s.layers.iter().filter(|l| l.side == Side::B).map(board));
    json!(v)
}

/// The system picker (JS `renderCards`): category, Rw ≥, EI ≥, height ≥ on top, the cards below.
pub fn picker() -> Value {
    let cats = ["all", "Partition", "Counter-wall", "Lining", "Shaft"];
    json!({
        "id": "drywall.pick", "label": "Drywall system", "tip": "Pick a drywall system by its performance", "place": "context:wall",
        "layout": { "size": [1100, 640], "top": ["category", "rw", "ei", "height"], "columns": [{ "keys": ["system"] }], "status": "status" },
        "dialog": [
            { "key": "category", "label": "Category", "kind": "segmented", "choices": cats.iter().map(|c| json!({ "value": c, "label": if *c == "all" { "All" } else { c } })).collect::<Vec<_>>(), "default": "all" },
            { "key": "rw", "label": "Rw ≥ (dB)", "kind": "number", "default": 0 },
            { "key": "ei", "label": "EI ≥ (min)", "kind": "number", "default": 0 },
            { "key": "height", "label": "Height ≥ (m)", "kind": "number", "default": 0 },
            { "key": "system", "kind": "cards", "choices_from": true, "default": "T2 · single 2+2" },
            { "key": "status", "kind": "text-out", "choices_from": true }
        ]
    })
}

/// The cards of the systems passing the filters (JS `renderCards`), or the empty line.
pub fn cards(args: &Value) -> Value {
    let found = pick(args);
    if found.is_empty() {
        return json!([{ "empty": "No system with these filters." }]);
    }
    json!(found.iter().map(|(s, p)| {
        let th: f64 = s.layers.iter().map(|l| l.t).sum::<f64>() + s.prof * s.frame.count() as f64;
        json!({ "value": s.code, "title": s.code, "thumb": true, "badge": "not tested",
                "subtitle": format!("{} · C{} · {th} mm · Rw {} dB · EI {} · {} kg/m² · H max {} m", s.category, s.prof, p.rw, p.ei, p.kg, p.hmax) })
    }).collect::<Vec<_>>())
}

/// A card's thumbnail (JS `sectionSvg`): the section's layers as boxes, boards in their colours, the cavity as wool.
pub fn thumb(code: &str) -> Value {
    let Some(s) = systems().into_iter().find(|s| s.code == code) else { return json!([]) };
    let e = crate::host::band_edges(&s);
    let na = s.layers.iter().filter(|l| l.side == Side::A).count();
    let nb = s.layers.len() - na;
    let n = e.len() - 1;
    let colour = |i: usize| -> [f32; 3] {
        let board = if i < na { s.layers.iter().filter(|l| l.side == Side::A).rev().nth(i).map(|l| l.board.clone()) } else if i >= n - nb { s.layers.iter().filter(|l| l.side == Side::B).nth(i + nb - n).map(|l| l.board.clone()) } else { None };
        match board { Some(b) => { let c = crate::host::board_col(&b); [c.0 * 255.0, c.1 * 255.0, c.2 * 255.0] } None => [236.0, 204.0, 115.0] }
    };
    let quad = |x0: f64, x1: f64, h: f64| -> Vec<[f64; 9]> { vec![[x0, 0.0, 0.0, x1, 0.0, 0.0, x1, 0.0, h], [x0, 0.0, 0.0, x1, 0.0, h, x0, 0.0, h]] };
    json!((0..n).map(|i| json!({ "c": colour(i), "t": quad(e[i] * 4.0, e[i + 1] * 4.0, 0.6) })).collect::<Vec<_>>())
}

/// The systems the picker shows for its filters (the mockup's cards), with their performance.
pub fn pick(args: &Value) -> Vec<(DrywallSpec, crate::bom::Perf)> {
    let cat = args["category"].as_str().unwrap_or("all");
    let n = |k: &str| args[k].as_f64().unwrap_or(0.0);
    systems()
        .into_iter()
        .map(|s| {
            let p = crate::bom::perf(&s);
            (s, p)
        })
        .filter(|(s, p)| (cat == "all" || s.category == cat) && p.rw as f64 >= n("rw") && p.ei as f64 >= n("ei") && p.hmax >= n("height"))
        .collect()
}

/// The type's editable rows (JS `syncForm`: frames, profile, spacing, justification, gap, jamb, wool).
pub fn type_schema() -> Value {
    json!([
        { "key": "frame", "label": "Frames", "kind": "text", "choices": ["Single", "Staggered", "Double", "Triple"] },
        { "key": "prof", "label": "Stud profile (mm)", "kind": "number" },
        { "key": "spacing", "label": "Stud spacing (mm)", "kind": "number" },
        { "key": "just", "label": "Justification", "kind": "text", "choices": ["Start", "Centre", "End"] },
        { "key": "gap", "label": "Gap between frames (mm)", "kind": "number" },
        { "key": "jamb_ua", "label": "UA jambs", "kind": "bool" },
        { "key": "board_w", "label": "Board width (mm)", "kind": "number" },
        { "key": "board_len", "label": "Board length (mm)", "kind": "number" },
        { "key": "board_w_b", "label": "Board width side B (mm)", "kind": "number" },
        { "key": "board_len_b", "label": "Board length side B (mm)", "kind": "number" },
        { "key": "show", "label": "Board layout", "kind": "text", "choices": ["", "A1", "A2", "A3", "B1", "B2", "B3"] },
        { "key": "wool", "label": "Insulation thickness (mm)", "kind": "number" },
        { "key": "density", "label": "Insulation density (kg/m³)", "kind": "number" }
    ])
}

pub fn manifest() -> String {
    let mut tr: Value = serde_json::from_str(include_str!("translations.json")).expect("translations.json");
    let types: Vec<Value> = systems().iter().map(|s| json!({ "category": "wall", "name": type_name(s), "layers": layers(s), "params": s, "default": s.code.starts_with("T2 ") })).collect();
    // Each type name in every language: the family translated, the code as it is.
    for (_, t) in tr.as_object_mut().into_iter().flatten() {
        let fam = t[FAMILY].as_str().unwrap_or(FAMILY).to_owned();
        for s in systems() {
            t[type_name(&s)] = json!(format!("{fam} - {}", s.code));
        }
    }
    json!({ "id": "drywall", "api": "0.4", "name": FAMILY, "panel": { "label": FAMILY }, "kinds": [], "commands": [], "host_types": types, "host_type_schema": { "wall": type_schema() }, "translations": tr }).to_string()
}
