// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The plugin's commands (`<id>-commands.wasm`, feature `commands`) in the contextual tab of a wall selection: Checks and Catalogues (the system picker is `drywall-picker`).

use serde_json::{Value, json};

/// The manifest: commands placed for a wall selection.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Drywall (plugin)" },
        "commands": [
            { "id": "drywall-checks", "label": "Checks", "tip": "Checks of the selected drywall walls", "place": "context:wall", "ok": "Close",
              "dialog": [
                { "key": "height", "label": "Wall height (m)", "kind": "number", "default": 0 },
                { "key": "result", "kind": "text-out", "choices_from": true }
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
            if id != "drywall-checks" || a["choices"] != "result" {
                return String::new();
            }
            let sel: Vec<u64> = document::query("selection", "{}").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            let host = sel.first().and_then(|i| document::query("host_type", &serde_json::json!({ "id": i }).to_string()).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            crate::tools::check_lines(&host, a["height"].as_f64().unwrap_or(0.0)).to_string()
        }
    }

    export!(Tools);
}

#[cfg(test)]
mod tests {
    #[test]
    fn check_lines_follow_the_mockup() {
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
