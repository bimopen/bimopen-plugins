// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Export for database» as an external command plugin: the open project, read through the
//! host's queries, written as a read-only SQLite file (schema v1) by a writer of its own.

pub mod sqlite;

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct ExportDb;

    impl Guest for ExportDb {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "export-db" {
                return Err(format!("unknown command {id}"));
            }
            let q = |w: &str, a: &str| document::query(w, a);
            let (bytes, name, n) = crate::export(&q, &args)?;
            document::save_file(&name, &bytes);
            Ok(crate::tr(&q, "{n} tables", n))
        }
        fn preview(_id: String, args: String) -> String {
            let o = crate::Options::from(&args);
            crate::tr(&|w: &str, a: &str| document::query(w, a), "{n} tables", crate::table_names(&o).len())
        }
    }
    export!(ExportDb);
}

use serde_json::{Value, json};
use sqlite::{Cell, Table};

/// `text` in the interface's language (the host's catalogues, from the plugin's `lang/*.ftl`),
/// `{n}` replaced.
pub fn tr(query: &dyn Fn(&str, &str) -> Result<String, String>, text: &str, n: usize) -> String {
    let t = query("tr", &json!({ "text": text }).to_string()).ok().and_then(|s| serde_json::from_str::<String>(&s).ok()).unwrap_or_else(|| text.to_owned());
    t.replace("{n}", &n.to_string())
}

/// The schema's version, in `project.schema_version`.
pub const SCHEMA_VERSION: i64 = 1;

/// The dialog's choices.
pub struct Options {
    labels: bool,
    si: bool,
    on: Value,
    scope: String,
}

impl Options {
    /// From the dialog's values.
    pub fn from(args: &str) -> Self {
        let a: Value = serde_json::from_str(args).unwrap_or(Value::Null);
        Options { labels: a["names"] != "keys", si: a["units"] == "si", scope: a["scope"].as_str().unwrap_or("all").to_owned(), on: a }
    }
    fn has(&self, k: &str) -> bool {
        self.on[k].as_bool().unwrap_or(!matches!(k, "previews" | "bboxes"))
    }
}

fn names() -> &'static [(&'static str, &'static str)] {
    &[
        ("project", ""),
        ("levels", "levels_rooms"),
        ("categories", ""),
        ("types", "elements"),
        ("elements", "elements"),
        ("param_defs", "params"),
        ("param_values", "params"),
        ("rooms", "levels_rooms"),
        ("materials", "materials"),
        ("views", "views_sheets"),
        ("sheets", "views_sheets"),
        ("components", "components"),
        ("external_refs", "external_refs"),
    ]
}

/// The tables the choices write.
pub fn table_names(o: &Options) -> Vec<&'static str> {
    names().iter().filter(|(_, k)| k.is_empty() || o.has(k)).map(|(n, _)| *n).collect()
}

/// The manifest: the command on File ➤ Export with the window of the mockup.
pub fn manifest() -> String {
    let b = |key: &str, label: &str, d: bool| json!({ "key": key, "label": label, "kind": "bool", "default": d });
    json!({
        "panel": { "label": "Export for database" },
        "commands": [{
            "id": "export-db", "icon": "icons/export-db.svg", "label": "Database (SQLite)…", "ok": "Export…", "place": "export",
            "tip": "The project as a read-only SQLite file, to query with any database tool",
            "dialog": [
                { "key": "format", "label": "Format", "kind": "choice", "default": "sqlite", "choices": [{ "value": "sqlite", "label": "SQLite (.sqlite)" }] },
                { "key": "names", "label": "Column names", "kind": "choice", "default": "labels", "choices": [
                    { "value": "labels", "label": "Stable keys (height, width…) + labels in the interface language" },
                    { "value": "keys", "label": "Stable keys only" }] },
                { "key": "units", "label": "Units", "kind": "choice", "default": "project", "choices": [
                    { "value": "project", "label": "The project's (mm, m², m³)" },
                    { "value": "si", "label": "SI units (m, m², m³, rad)" }] },
                { "label": "Content", "kind": "label" },
                b("elements", "Elements and types", true), b("params", "Parameters and values", true), b("formulas", "Formulas (text and value)", true),
                b("levels_rooms", "Levels and rooms", true), b("materials", "Materials", true), b("views_sheets", "Views and sheets", true),
                b("components", "Components", true), b("external_refs", "External references", true), b("previews", "Previews (PNG)", false),
                b("bboxes", "3D bounding boxes", false),
                { "key": "scope", "label": "Elements", "kind": "choice", "default": "all", "choices": [
                    { "value": "all", "label": "Entire project" }, { "value": "selection", "label": "Selection only" }, { "value": "view", "label": "Visible in active view" }] },
                { "label": "The file is a read-only snapshot: changes made in the database do not come back to the project.", "kind": "label" }
            ]
        }]
    })
    .to_string()
}

fn q(query: &dyn Fn(&str, &str) -> Result<String, String>, what: &str, args: Value) -> Result<Value, String> {
    serde_json::from_str(&query(what, &args.to_string())?).map_err(|e| e.to_string())
}

fn cell(v: &Value) -> Cell {
    match v {
        Value::Null => Cell::Null,
        Value::Bool(b) => Cell::Int(i64::from(*b)),
        Value::Number(n) => n.as_i64().map(Cell::Int).unwrap_or_else(|| Cell::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => Cell::Text(s.clone()),
        other => Cell::Text(other.to_string()),
    }
}

/// A value's number in the units chosen: the stored one is SI; the project's symbol scales it.
fn number(v: &Value, unit: &str, si: bool) -> Cell {
    let Some(x) = v.as_f64() else { return Cell::Null };
    let k = if si { 1.0 } else { match unit { "mm" => 1000.0, "cm" => 100.0, "dm" => 10.0, _ => 1.0 } };
    Cell::Real(x * k)
}

/// The file's bytes, its suggested name and the number of tables, from the project the queries read.
pub fn export(query: &dyn Fn(&str, &str) -> Result<String, String>, args: &str) -> Result<(Vec<u8>, String, usize), String> {
    let o = Options::from(args);
    let info = q(query, "info", json!({}))?;
    let units = q(query, "units", json!({}))?;
    let all = q(query, "elements", json!({}))?;
    let mut elements: Vec<Value> = all.as_array().cloned().unwrap_or_default();
    match o.scope.as_str() {
        "selection" => {
            let sel = q(query, "selection", json!({}))?;
            elements.retain(|e| sel.as_array().is_some_and(|s| s.contains(&e["id"])));
        }
        "view" => {
            let v = q(query, "visible", json!({})).unwrap_or(Value::Null);
            if let Some(ids) = v.as_array() {
                elements.retain(|e| ids.contains(&e["id"]));
            }
        }
        _ => {}
    }
    let types: Vec<u64> = elements.iter().filter_map(|e| e["type"].as_u64()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let table = |name: &str, cols: &str, rows: Vec<Vec<Cell>>| Table { name: name.into(), sql: format!("CREATE TABLE {name} ({cols})"), rows };
    let lu = units["length"].as_str().unwrap_or("m").to_owned();
    let unit_text = if o.si { "m, m², m³, rad".to_owned() } else { format!("{lu}, {}, {}", units["area"].as_str().unwrap_or("m²"), units["volume"].as_str().unwrap_or("m³")) };
    let preview = if o.has("previews") {
        q(query, "preview", json!({})).ok().and_then(|h| h.as_str().map(|s| (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect::<Vec<u8>>()))
    } else {
        None
    };
    let s = |v: &Value| cell(v);
    let mut tables = vec![table(
        "project",
        "schema_version INTEGER, name TEXT, number TEXT, client TEXT, address TEXT, units TEXT, location TEXT, preview BLOB",
        vec![vec![Cell::Int(SCHEMA_VERSION), s(&info["name"]), s(&info["number"]), s(&info["client"]), s(&info["address"]), Cell::Text(unit_text), s(&info["building"]), preview.map_or(Cell::Null, Cell::Blob)]],
    )];
    let by_id: std::collections::HashMap<u64, &Value> = all.as_array().into_iter().flatten().filter_map(|e| Some((e["id"].as_u64()?, e))).collect();
    if o.has("levels_rooms") {
        let rows = q(query, "levels", json!({}))?.as_array().into_iter().flatten().map(|l| vec![s(&l["id"]), s(&l["name"]), s(&l["elevation"])]).collect();
        tables.push(table("levels", "id INTEGER, name TEXT, elevation REAL", rows));
    }
    let mut cats: Vec<String> = elements.iter().filter_map(|e| e["category"].as_str().map(str::to_owned)).collect();
    cats.sort();
    cats.dedup();
    tables.push(table("categories", "key TEXT, label TEXT", cats.into_iter().map(|c| vec![Cell::Text(c), Cell::Null]).collect()));
    if o.has("elements") {
        let rows = types.iter().filter_map(|t| by_id.get(t)).map(|e| vec![s(&e["id"]), s(&e["uid"]), s(&e["name"]), s(&e["category"])]).collect();
        tables.push(table("types", "id INTEGER, uid TEXT, name TEXT, category TEXT", rows));
        let boxes = if o.has("bboxes") { q(query, "bboxes", json!({}))? } else { Value::Null };
        let rows = elements
            .iter()
            .map(|e| {
                let b = &boxes[e["id"].to_string()];
                let mut r = vec![s(&e["id"]), s(&e["uid"]), s(&e["category"]), s(&e["type"]), s(&e["level"]), s(&e["name"])];
                r.extend((0..6).map(|k| s(&b[k])));
                r
            })
            .collect();
        tables.push(table(
            "elements",
            "id INTEGER, uid TEXT, category TEXT, type_id INTEGER, level_id INTEGER, name TEXT, min_x REAL, min_y REAL, min_z REAL, max_x REAL, max_y REAL, max_z REAL",
            rows,
        ));
    }
    let owners: Vec<u64> = elements.iter().filter_map(|e| e["id"].as_u64()).chain(types.iter().copied()).collect();
    let params = if o.has("params") || o.has("levels_rooms") { q(query, "all_params", json!({ "ids": owners }))? } else { Value::Null };
    let area_u = units["area"].as_str().unwrap_or("m²").to_owned();
    let vol_u = units["volume"].as_str().unwrap_or("m³").to_owned();
    let unit_of = |p: &Value| -> String {
        match p["kind"].as_str() {
            Some("length") => if o.si { "m".into() } else { lu.clone() },
            Some("area") => if o.si { "m²".into() } else { area_u.clone() },
            Some("volume") => if o.si { "m³".into() } else { vol_u.clone() },
            _ => String::new(),
        }
    };
    let num_of = |p: &Value| -> Cell {
        match p["kind"].as_str() {
            Some("length") => number(&p["value"], &lu, o.si),
            Some("area" | "volume" | "number") => cell(&p["value"]),
            Some("bool") => cell(&p["value"]),
            Some("ref") => cell(&p["value"]["id"]),
            _ => Cell::Null,
        }
    };
    if o.has("params") {
        let mut defs: std::collections::BTreeMap<(String, bool), Vec<Cell>> = Default::default();
        let mut values = Vec::new();
        for id in &owners {
            let is_type = types.contains(id);
            for p in params[id.to_string()].as_array().into_iter().flatten() {
                let key = p["key"].as_str().unwrap_or("").to_owned();
                defs.entry((key.clone(), is_type)).or_insert_with(|| {
                    vec![Cell::Text(key.clone()), if o.labels { s(&p["label"]) } else { Cell::Null }, Cell::Null, Cell::Text(unit_of(p)), Cell::Text(if is_type { "type" } else { "instance" }.into()), Cell::Text(if p["editable"] == true { "input" } else { "computed" }.into()), s(&p["group"])]
                });
                values.push(vec![Cell::Int(*id as i64), Cell::Text(key), s(&p["text"]), num_of(p), Cell::Null]);
            }
        }
        tables.push(table("param_defs", "key TEXT, label TEXT, value_type TEXT, unit TEXT, scope TEXT, role TEXT, grp TEXT", defs.into_values().collect()));
        tables.push(table("param_values", "owner_id INTEGER, key TEXT, value TEXT, number REAL, formula TEXT", values));
    }
    if o.has("levels_rooms") {
        let rows = elements
            .iter()
            .filter(|e| e["category"] == "Room")
            .map(|e| {
                let ps = &params[e["id"].to_string()];
                let get = |k: &str| ps.as_array().into_iter().flatten().find(|p| p["key"] == k).cloned().unwrap_or(Value::Null);
                vec![s(&e["id"]), s(&get("Numero")["text"]), s(&get("Nome")["text"]), s(&e["level"]), num_of(&get("Area")), num_of(&get("Perimetro")), num_of(&get("Volume"))]
            })
            .collect();
        tables.push(table("rooms", "id INTEGER, number TEXT, name TEXT, level_id INTEGER, area REAL, perimeter REAL, volume REAL", rows));
    }
    if o.has("materials") {
        let rows = q(query, "materials", json!({}))?
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| {
                let c: Vec<u64> = m["color"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
                vec![s(&m["id"]), s(&m["name"]), Cell::Text(c.iter().fold("#".to_owned(), |a, x| format!("{a}{x:02x}")))]
            })
            .collect();
        tables.push(table("materials", "id INTEGER, name TEXT, color TEXT", rows));
    }
    if o.has("views_sheets") {
        let rows = q(query, "views", json!({}))?.as_array().into_iter().flatten().map(|v| vec![s(&v["id"]), s(&v["name"]), s(&v["kind"]), s(&v["scale"])]).collect();
        tables.push(table("views", "id INTEGER, name TEXT, kind TEXT, scale INTEGER", rows));
        let rows = q(query, "sheets", json!({}))?.as_array().into_iter().flatten().map(|v| vec![s(&v["id"]), s(&v["number"]), s(&v["name"])]).collect();
        tables.push(table("sheets", "id INTEGER, number TEXT, name TEXT", rows));
    }
    if o.has("components") {
        let mut fam: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for t in &types {
            if let Some(e) = by_id.get(t) {
                fam.entry(e["category"].as_str().unwrap_or("").to_owned()).or_default().push(e["name"].as_str().unwrap_or("").to_owned());
            }
        }
        let rows = fam.into_iter().map(|(f, mut ts)| {
            ts.sort();
            vec![Cell::Text(f), Cell::Null, Cell::Text(ts.join(", "))]
        });
        tables.push(table("components", "family TEXT, version TEXT, types TEXT", rows.collect()));
    }
    if o.has("external_refs") {
        let rows = q(query, "files", json!({}))?.as_array().into_iter().flatten().map(|f| vec![s(&f["path"]), s(&f["kind"])]).collect();
        tables.push(table("external_refs", "path TEXT, kind TEXT", rows));
    }
    let mut views = Vec::new();
    if o.has("elements") && o.has("params") {
        views.push(("v_doors".to_owned(), "CREATE VIEW v_doors AS SELECT e.id, e.name, t.name AS type, l.name AS level, (SELECT number FROM param_values WHERE owner_id = e.type_id AND key = 'Larghezza') AS width FROM elements e LEFT JOIN types t ON t.id = e.type_id LEFT JOIN levels l ON l.id = e.level_id WHERE e.category = 'Door'".to_owned()));
        views.push(("v_quantities".to_owned(), "CREATE VIEW v_quantities AS SELECT e.category, t.name AS type, COUNT(*) AS count FROM elements e LEFT JOIN types t ON t.id = e.type_id GROUP BY e.category, t.name ORDER BY e.category, t.name".to_owned()));
    }
    let stem = info["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Project").trim().to_owned();
    let n = tables.len();
    Ok((sqlite::write(&tables, &views), format!("{stem}.sqlite"), n))
}
