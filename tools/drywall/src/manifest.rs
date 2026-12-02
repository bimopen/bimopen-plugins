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
    let board = |t: f64| json!({ "function": "Finish", "material": "Plasterboard", "mm": t });
    let mut v: Vec<Value> = s.layers.iter().filter(|l| l.side == Side::A).rev().map(|l| board(l.t)).collect();
    v.push(json!({ "function": "Structure", "material": "Metal studs and insulation", "mm": crate::geom::depth(s) }));
    v.extend(s.layers.iter().filter(|l| l.side == Side::B).map(|l| board(l.t)));
    json!(v)
}

pub fn manifest() -> String {
    let mut tr: Value = serde_json::from_str(include_str!("translations.json")).expect("translations.json");
    let types: Vec<Value> = systems().iter().map(|s| json!({ "category": "wall", "name": type_name(s), "layers": layers(s), "params": s })).collect();
    // Each type name in every language: the family translated, the code as it is.
    for (_, t) in tr.as_object_mut().into_iter().flatten() {
        let fam = t[FAMILY].as_str().unwrap_or(FAMILY).to_owned();
        for s in systems() {
            t[type_name(&s)] = json!(format!("{fam} - {}", s.code));
        }
    }
    json!({ "id": "drywall", "api": "0.3", "name": FAMILY, "panel": { "label": FAMILY }, "kinds": [], "commands": [], "host_types": types, "translations": tr }).to_string()
}
