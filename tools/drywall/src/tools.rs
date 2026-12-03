// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The plugin's commands (`<id>-commands.wasm`, feature `commands`) in the contextual tab of a wall selection: Checks and Catalogues (the system picker is `drywall-picker`).

use serde_json::{Value, json};

/// The manifest: commands placed for a wall selection.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Drywall (plugin)" },
        "commands": [
            { "id": "drywall-checks", "label": "Checks", "tip": "Checks of the selected drywall walls", "place": "context:wall" },
            { "id": "drywall-catalogues", "label": "Catalogues", "tip": "Manufacturer catalogues: install or remove their data plugins (source, version) in the Add-In Manager", "place": "context:wall", "command": "addins" }
        ]
    })
    .to_string()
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
        fn preview(_id: String, _args: String) -> String {
            String::new()
        }
    }

    export!(Tools);
}

#[cfg(test)]
mod tests {
    #[test]
    fn checks_report_reads_the_checks_row() {
        let p = r#"{"7":[{"key":"Checks","value":""}],"8":[{"key":"Checks","value":"Height 4.5 m over the maximum 4.02 m"}]}"#;
        let r = super::check_report(p);
        assert!(r.contains("7: all checks pass") && r.contains("8: Height"), "{r}");
    }
}
