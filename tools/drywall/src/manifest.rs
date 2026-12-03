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

/// The system picker (command world dialog): category, Rw ≥, EI ≥, height ≥, then the system.
pub fn picker() -> Value {
    let cats = ["all", "Partition", "Counter-wall", "Lining", "Shaft"];
    json!({
        "id": "drywall.pick", "label": "Drywall system", "tip": "Pick a drywall system by its performance", "place": "context:wall",
        "dialog": [
            { "key": "category", "label": "Category", "kind": "choice", "choices": cats.iter().map(|c| json!({ "value": c, "label": c })).collect::<Vec<_>>(), "default": "all" },
            { "key": "rw", "label": "Rw ≥ (dB)", "kind": "number", "default": 0 },
            { "key": "ei", "label": "EI ≥ (min)", "kind": "number", "default": 0 },
            { "key": "height", "label": "Height ≥ (m)", "kind": "number", "default": 0 },
            { "key": "system", "label": "Drywall system", "kind": "choice", "choices": systems().iter().map(|s| json!({ "value": s.code, "label": s.code })).collect::<Vec<_>>(), "default": "T2 · single 2+2" }
        ]
    })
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
