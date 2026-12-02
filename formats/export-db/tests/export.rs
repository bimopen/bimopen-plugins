// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The export on a small project answered by a fake host: tables, rows, units, scope, views.

use export_db::sqlite::{Cell, read_tables};
use serde_json::{Value, json};

fn host(what: &str, _args: &str) -> Result<String, String> {
    Ok(match what {
        "info" => json!({ "name": "Casa" }),
        "units" => json!({ "length": "mm", "area": "m²", "volume": "m³" }),
        "levels" => json!([{ "id": 1, "name": "Piano terra", "elevation": 0.0 }]),
        "elements" => json!([
            { "id": 10, "uid": "a", "category": "Wall", "type": 20, "level": 1, "name": "Muro" },
            { "id": 11, "uid": "b", "category": "Room", "type": null, "level": 1, "name": "Soggiorno" },
            { "id": 20, "uid": "c", "category": "WallType", "type": null, "level": null, "name": "Muro 300" }]),
        "selection" => json!([10]),
        "all_params" => json!({
            "10": [{ "key": "Lunghezza", "label": "Length", "kind": "length", "value": 4.0, "text": "4000", "editable": false, "group": "Quote" }],
            "11": [{ "key": "Area", "label": "Area", "kind": "area", "value": 21.5, "text": "21.50 m²", "editable": false, "group": "Quote" },
                   { "key": "Numero", "label": "Number", "kind": "text", "value": "1", "text": "1", "editable": true, "group": "Dati" }],
            "20": [] }),
        "materials" | "views" | "sheets" | "files" => json!([]),
        _ => Value::Null,
    }
    .to_string())
}

#[test]
fn a_project_becomes_schema_v1() {
    let (bytes, name, n) = export_db::export(&host, "{}").unwrap();
    assert_eq!(name, "Casa.sqlite");
    let t = read_tables(&bytes);
    assert_eq!(t.iter().filter(|x| x.1 == "table").count(), n);
    let rows = |k: &str| t.iter().find(|x| x.0 == k).unwrap().2.clone();
    assert_eq!(rows("project")[0][0], Cell::Int(1));
    assert_eq!(rows("elements").len(), 3);
    let length = rows("param_values").into_iter().find(|r| r[1] == Cell::Text("Lunghezza".into())).unwrap();
    assert_eq!(length[3], Cell::Real(4000.0), "the project's millimetres");
    assert_eq!(rows("rooms")[0][1], Cell::Text("1".into()));
    if let Some(out) = std::env::var_os("EXPORT_DB_OUT") {
        std::fs::write(out, &bytes).unwrap();
    }
    let (si, _, _) = export_db::export(&host, r#"{"units":"si","scope":"selection"}"#).unwrap();
    let t = read_tables(&si);
    let rows = |k: &str| t.iter().find(|x| x.0 == k).unwrap().2.clone();
    assert_eq!(rows("elements").len(), 1, "the selection");
    assert!(rows("param_values").iter().any(|r| r[3] == Cell::Real(4.0)), "SI metres");
}
