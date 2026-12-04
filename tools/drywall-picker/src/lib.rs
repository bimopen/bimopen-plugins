// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drywall system picker (command plugin): filters the catalogue by category, Rw, EI and
//! height as the mockup's cards, and gives the selected walls the chosen system's type.

use serde_json::{Value, json};

/// The manifest: the picker in the wall selection's «Drywall (plugin)» panel, its dialog, the plugin's translations.
pub fn manifest() -> String {
    let mut c = drywall::manifest::picker();
    c["ok"] = json!("Apply");
    let full: Value = serde_json::from_str(&drywall::manifest::manifest()).unwrap_or_default();
    json!({ "id": "drywall-picker", "panel": { "label": "Drywall (plugin)" }, "commands": [c], "translations": full["translations"] }).to_string()
}

/// The chosen code: the dialog's system when it passes the filters, else the first that does.
pub fn chosen(args: &Value) -> Option<String> {
    let found = drywall::manifest::pick(args);
    let want = args["system"].as_str().unwrap_or_default();
    found.iter().find(|(s, _)| s.code == want).or(found.first()).map(|(s, _)| s.code.clone())
}

/// The preview line: each matching system as a card's line.
pub fn preview(args: &Value) -> String {
    let found = drywall::manifest::pick(args);
    if found.is_empty() {
        return "No system with these filters.".into();
    }
    found.iter().map(|(s, p)| format!("{} · Rw {} dB · EI {} · {} kg/m² · H max {} m", s.code, p.rw, p.ei, p.kg, p.hmax)).collect::<Vec<_>>().join("  |  ")
}

/// The type whose name ends with ` - <code>` among the project's elements (JSON of `elements`).
pub fn type_id(elements: &Value, code: &str) -> Option<u64> {
    let suffix = format!(" - {code}");
    elements.as_array()?.iter().find(|e| e["name"].as_str().is_some_and(|n| n.ends_with(&suffix)) && e["type"].is_null()).and_then(|e| e["id"].as_u64())
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;
    use serde_json::{Value, json};

    struct Picker;

    impl Guest for Picker {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "drywall.pick" {
                return Err(format!("unknown command {id}"));
            }
            let a: Value = serde_json::from_str(&args).unwrap_or_default();
            let code = crate::chosen(&a).ok_or("No system with these filters.")?;
            let sel: Vec<u64> = serde_json::from_str(&document::query("selection", "{}")?).unwrap_or_default();
            // The catalogue type joins the project when first applied.
            let name = drywall::manifest::type_name(&drywall::system::systems().into_iter().find(|s| s.code == code).ok_or("unknown system")?);
            document::run("hosttype", &json!({ "plugin": "drywall", "name": name, "ids": sel }).to_string());
            Ok(format!("{code}: {} walls", sel.len()))
        }
        fn preview(_id: String, args: String) -> String {
            let a: Value = serde_json::from_str(&args).unwrap_or_default();
            match a["choices"].as_str() {
                Some("system") => drywall::manifest::cards(&a).to_string(),
                Some("system:thumb") => drywall::manifest::thumb(a["value"].as_str().unwrap_or("")).to_string(),
                Some("status") => json!({ "text": crate::preview(&a) }).to_string(),
                _ => crate::preview(&a),
            }
        }
    }

    export!(Picker);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_the_dialog_system_or_the_first_that_passes() {
        assert_eq!(chosen(&json!({"system": "TD · double 2+2"})).as_deref(), Some("TD · double 2+2"));
        let fire = chosen(&json!({"ei": 90, "system": "T1 · single 1+1"})).unwrap();
        assert_ne!(fire, "T1 · single 1+1");
        assert!(preview(&json!({"rw": 999})).starts_with("No system"));
        let els = json!([{ "id": 7, "name": "Drywall - T1 · single 1+1", "type": null }, { "id": 9, "name": "Drywall - T1 · single 1+1", "type": 7 }]);
        assert_eq!(type_id(&els, "T1 · single 1+1"), Some(7));
        assert!(manifest().contains("drywall.pick"));
    }
}
