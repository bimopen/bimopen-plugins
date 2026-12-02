// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Manifest JSON: kinds, commands and the species presets.

pub fn manifest() -> String {
    let mut m: serde_json::Value = serde_json::from_str(include_str!("manifest.json")).expect("manifest.json");
    let mut presets: serde_json::Value = serde_json::from_str(include_str!("species.json")).expect("species.json");
    for p in presets.as_array_mut().into_iter().flatten() {
        type_rows(p);
    }
    m["presets"]["plant"] = presets;
    m.to_string()
}

/// A preset's editable type rows: colours, leaves, flowers and fruit, from the species tables.
pub fn type_rows(p: &mut serde_json::Value) {
    use serde_json::json;
    let name = p["name"].as_str().unwrap_or("").to_owned();
    let sp = crate::tree::sp_by_name(p["base"].as_str().unwrap_or(&name));
    let id = sp.as_ref().map_or("", |s| s.id);
    let row = crate::tree::SEASON_ROWS.iter().find(|r| r.0 == id);
    let (g1, g2, a1, a2) = row.map_or(("#56653a", "#6b7546", "#8f7a3e", "#6e5530"), |r| (r.1, r.2, r.3, r.4));
    let fr = crate::tree::FRUIT_ROWS.iter().find(|r| r.0 == id);
    let fl = p["flower"].clone();
    let rows = json!({
        "leaf_colour": g1, "leaf_colour_2": g2, "autumn_colour": a1, "autumn_colour_2": a2,
        "margin": "Smooth", "leaflets": p["leaf"] == "compound pinnate",
        "leaf_size": sp.as_ref().map_or(0.08, |s| s.ls),
        "flower_shape": sp.as_ref().map(|s| s.fshape).filter(|f| !f.is_empty()).map(str::to_owned).or_else(|| fl["form"].as_str().map(str::to_owned)).unwrap_or_else(|| "single".into()),
        "flower_size": sp.as_ref().map(|s| s.fsize).filter(|f| *f > 0.0).unwrap_or(0.05),
        "flower_colour": fl["color"].as_str().or(row.map(|r| r.6).filter(|c| !c.is_empty())).unwrap_or("#ffffff"),
        "flower_from": fl["from"].as_u64().unwrap_or(row.map_or(0, |r| r.7 as u64)),
        "flower_to": fl["to"].as_u64().unwrap_or(row.map_or(0, |r| r.8 as u64)),
        "fruit_shape": p["fruit"]["form"].as_str().unwrap_or("sphere"),
        "fruit_size": fr.map_or(0.02, |r| r.2),
        "fruit_count": fr.map_or(0.0, |r| r.6),
        "unripe_colour": fr.map(|r| r.9).filter(|c| !c.is_empty()).unwrap_or("#5f7a2e"),
        "ripe_colour": fr.map_or("#7a6a3a", |r| r.1),
        "fruit_set": fr.map_or(0, |r| r.3 as u64), "fruit_ripe": fr.map_or(0, |r| r.4 as u64), "fruit_drop": fr.map_or(0, |r| r.5 as u64),
        "flower_density": 100.0, "fruit_density": 100.0,
    });
    // (A type's own colours stay.)
    for (k, v) in rows.as_object().into_iter().flatten() {
        if p.get(k).is_some() { continue; }
        p[k.as_str()] = v.clone();
    }
}
