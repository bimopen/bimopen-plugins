// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! IFC as an external command plugin: `ifc-import` reads the file and hands the host the read
//! (storeys, spaces, shapes) through `importifc`; `ifc-export` writes the model's generic data.

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct Ifc;

    impl Guest for Ifc {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id == "ifc-export" {
                let q =
                    |what: &str, a: &str| -> Result<serde_json::Value, String> { serde_json::from_str(&document::query(what, a)?).map_err(|e| e.to_string()) };
                let kinds = serde_json::Value::Array(
                    q("data", r#"{"what":"model"}"#)?
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or(&[])
                        .iter()
                        .flat_map(|v| v.as_array().cloned().unwrap_or_default())
                        .collect(),
                );
                let (project, elements, bodies) = (q("model_project", "{}")?, q("model_elements", "{}")?, q("model_bodies", "{}")?);
                let mut options = q("setting", r#"{"key":"ifc_export"}"#)?;
                // The export's own options (`args` of the command `export`) over the project's.
                let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
                let own = if a["args"].is_object() { a["args"].clone() } else { a.clone() };
                match (options.as_object_mut(), own.as_object()) {
                    (Some(m), Some(o)) => m.extend(o.clone()),
                    _ if own.is_object() => options = own.clone(),
                    _ => {}
                }
                let date = q("today", "{}")?.as_str().unwrap_or("").to_string();
                let m = bimopen_ifc_format_logic::ifc_file::Model { project: &project, kinds: &kinds, elements: &elements, bodies: &bodies };
                let path = a["path"].as_str().or(a["file"].as_str()).unwrap_or("model.ifc");
                let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
                document::save_file(file, bimopen_ifc_format_logic::ifc_file::write(&m, &options, file, &date).as_bytes());
                return Ok(String::new());
            }
            if id != "ifc-import" {
                return Err(format!("unknown command {id}"));
            }
            let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
            let path = a["path"].as_str().ok_or("no file")?;
            let cmd = crate::import_args(&document::read_file(path)?, &a)?;
            document::run("importifc", &cmd.to_string());
            Ok(String::new())
        }
        fn preview(_id: String, _args: String) -> String {
            String::new()
        }
    }
    export!(Ifc);
}

use bimopen_ifc_format_logic::ifc_read;
use serde_json::{Value, json};

/// The plugin's commands: the import, not yet in any menu (the host's Import IFC is the way).
pub fn manifest() -> String {
    json!({ "formats": [{ "name": "IFC", "extensions": ["ifc"], "export": "ifc-export" }], "commands": [{ "id": "ifc-import", "label": "IFC import", "place": "none", "tip": "" }, { "id": "ifc-export", "label": "IFC export", "place": "none", "tip": "" }] }).to_string()
}

/// `importifc`'s arguments for a file read here: the import's own (`a`) plus the read and schema.
pub fn import_args(bytes: &[u8], a: &Value) -> Result<Value, String> {
    let read = ifc_read::read(bytes)?;
    let mut cmd = a.clone();
    cmd["read"] = serde_json::to_value(&read).map_err(|e| e.to_string())?;
    cmd["schema"] = json!(ifc_read::schema(bytes));
    Ok(cmd)
}
