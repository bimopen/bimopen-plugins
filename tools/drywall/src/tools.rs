// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The plugin's commands (`<id>-commands.wasm`, feature `commands`) in the contextual tab of a wall selection: Checks and Catalogues (the system picker is `drywall-picker`).

use serde_json::{Value, json};

/// The manifest: commands placed for a wall selection.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Drywall (plugin)" },
        "commands": [
            { "id": "drywall-grid", "label": "Grid line", "tip": "Click in the elevation to add a stud (the curtain grid engine)", "place": "context:wall", "command": "cgrid" },
            { "id": "drywall-stud", "label": "Stud", "tip": "Click a grid line to change its profile", "place": "context:wall", "command": "mullion" },
            { "id": "drywall-segment", "label": "Segment", "tip": "Click a stud to remove one of its segments (Shift: one segment)", "place": "context:wall", "command": "cgrid" },
            { "id": "drywall-boards", "label": "Board layout", "tip": "Type Properties: the board layer drawn in the elevation", "place": "context:wall", "type_dialog": true },
            { "id": "drywall-insulation", "label": "Insulation", "tip": "Type Properties: the cavity fill and its density", "place": "context:wall", "type_dialog": true },
            { "id": "drywall-checks", "label": "Checks", "tip": "Checks of the selected drywall walls", "place": "context:wall", "ok": "Close",
              "dialog": [
                { "key": "height", "label": "Wall height (m)", "kind": "number", "default": 0, "default_from": true },
                { "key": "result", "kind": "text-out", "choices_from": true }
              ] },
            { "id": "drywall-bom", "label": "Bill of materials", "tip": "Frame, boards, insulation and consumables of the selected drywall wall", "place": "context:wall", "ok": "Close",
              "dialog": [
                { "key": "tab", "kind": "segmented", "default": "frame", "choices": [{ "value": "frame", "label": "Frame" }, { "value": "boards", "label": "Boards" }, { "value": "ins", "label": "Insulation" }, { "value": "cons", "label": "Consumables" }] },
                { "key": "rows", "kind": "text-out", "choices_from": true }
              ] },
            { "id": "drywall-catalogues", "label": "Catalogues", "tip": "Manufacturer catalogues: install or remove their data plugins (source, version) in the Add-In Manager", "place": "context:wall", "command": "addins" }
        ]
    })
    .to_string()
}

/// The check lines of a drywall wall (JS `renderChk`) at height `h` (0: its own): ✓ or ⚠ each, then the EI box example.
pub fn check_lines(host: &Value, h: f64) -> Value {
    let Ok(spec) = serde_json::from_value::<crate::system::DrywallSpec>(host["params"].clone()) else { return json!([{ "text": "Select a drywall wall." }]) };
    let mut w = crate::shape_of(&host["shape"]);
    if h > 0.0 {
        w.outer = None;
        w.h = h;
    }
    let spec = crate::with_type_layers(spec, &host["shape"]);
    let mut out: Vec<Value> = crate::bom::checks(&spec, &w).into_iter().map(|c| json!({ "text": if c.ok { c.text } else { format!("⚠ {}", c.text) }, "strong": !c.ok })).collect();
    out.push(json!({ "text": format!("⚠ Example: non-certified electrical box in an EI {} wall (opposite boxes in the same bay).", crate::bom::perf(&spec).ei), "strong": true }));
    json!(out)
}

/// The bill of materials tab `tab` of a drywall wall as lines (JS `pageQ`), then the net area.
pub fn bom_lines(host: &Value, tab: &str) -> Value {
    let Ok(spec) = serde_json::from_value::<crate::system::DrywallSpec>(host["params"].clone()) else { return json!([{ "text": "Select a drywall wall." }]) };
    let w = crate::shape_of(&host["shape"]);
    let spec = crate::with_type_layers(spec, &host["shape"]);
    let [frame, boards, ins, cons] = crate::bom::bom_rows(&spec, &w);
    let (head, rows) = match tab {
        "boards" => ("Layer · Pieces · Full boards · m² · Waste", boards),
        "ins" => ("Item · Quantity · Unit", ins),
        "cons" => ("Item · Quantity · Unit", cons),
        _ => ("Item · Quantity · Unit", frame),
    };
    let mut out = vec![json!({ "text": head, "strong": true })];
    out.extend(rows.into_iter().map(|r| json!({ "text": r.join(" · ") })));
    out.push(json!({ "text": format!("Net area {} m² · thickness {} mm", crate::bom::r2(w.net_area()), crate::geom::thickness(&spec)), "weak": true }));
    json!(out)
}

/// The failed checks of each selected wall, from its parameters (`all_params` JSON).
pub fn check_report(params: &str) -> String {
    let v: Value = serde_json::from_str(params).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for (id, ps) in v.as_object().into_iter().flatten() {
        if let Some(p) = ps.as_array().into_iter().flatten().find(|p| p["key"] == "Checks") {
            let t = p["value"].as_str().unwrap_or("");
            out.push(if t.is_empty() { format!("{id}: all checks pass") } else { format!("{id}: {t}") });
        }
    }
    if out.is_empty() { "No drywall wall selected".into() } else { out.join(" | ") }
}

#[cfg(all(target_arch = "wasm32", feature = "commands"))]
mod guest {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct Tools;

    impl Guest for Tools {
        fn manifest() -> String {
            crate::tools::manifest()
        }
        fn run(id: String, _args: String) -> Result<String, String> {
            match id.as_str() {
                "drywall-bom" => Ok(String::new()),
                "drywall-checks" => {
                    let sel = document::query("selection", "{}")?;
                    let ids: serde_json::Value = serde_json::from_str(&sel).unwrap_or_default();
                    let ids = if ids.is_array() { ids } else { ids["ids"].clone() };
                    Ok(crate::tools::check_report(&document::query("all_params", &serde_json::json!({ "ids": ids }).to_string())?))
                }
                _ => Err(format!("unknown command {id}")),
            }
        }
        fn preview(id: String, args: String) -> String {
            let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
            let sel: Vec<u64> = document::query("selection", "{}").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            let host: serde_json::Value = sel.first().and_then(|i| document::query("host_type", &serde_json::json!({ "id": i }).to_string()).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            match (id.as_str(), a["choices"].as_str()) {
                ("drywall-checks", Some("height")) => host["shape"]["h"].as_f64().map(|h| ((h * 100.0).round() / 100.0).to_string()).unwrap_or_default(),
                ("drywall-checks", Some("result")) => crate::tools::check_lines(&host, a["height"].as_f64().unwrap_or(0.0)).to_string(),
                ("drywall-bom", Some("rows")) => crate::tools::bom_lines(&host, a["tab"].as_str().unwrap_or("frame")).to_string(),
                _ => String::new(),
            }
        }
    }

    export!(Tools);
}

#[cfg(test)]
mod tests {
    #[test]
    fn bom_frame_tab_lists_studs_by_profile_and_length() {
        let host = serde_json::json!({ "params": crate::system::systems()[1], "shape": { "l": 4.0, "h": 2.7, "doors": [{ "x": 1.8, "w": 0.9, "h": 2.1 }] } });
        let l = super::bom_lines(&host, "frame").to_string();
        assert!(l.contains("C75 · 2.68 m") && l.contains("UA75") && l.contains("Track U75"), "{l}");
        assert!(super::bom_lines(&host, "boards").to_string().contains("A1 · GKB 12.5"));
    }
    #[test]
    fn check_lines_give_the_wall_checks() {
        let host = serde_json::json!({ "params": crate::system::systems()[1], "shape": { "l": 4.0, "h": 2.7, "doors": [{ "x": 1.8, "w": 0.9, "h": 2.1 }] } });
        let l = super::check_lines(&host, 4.2).to_string();
        assert!(l.contains("⚠ Height 4.2 m over the maximum 4.02 m") && l.contains("\"Every vertical joint is on a stud") && l.contains("EI 60"), "{l}");
    }
    #[test]
    fn checks_report_reads_the_checks_row() {
        let p = r#"{"7":[{"key":"Checks","value":""}],"8":[{"key":"Checks","value":"Height 4.5 m over the maximum 4.02 m"}]}"#;
        let r = super::check_report(p);
        assert!(r.contains("7: all checks pass") && r.contains("8: Height"), "{r}");
    }
}
