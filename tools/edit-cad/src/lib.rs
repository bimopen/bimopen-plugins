// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `Edit CAD` as an external command plugin: a linked DWG or DXF opened in a mode where it is
//! cleaned (unused layers, merged layers, duplicates, Z, polylines, texts, layers, position);
//! `Finish edit` has the host write it back with a `.bak` copy and reload it.

pub mod clean;
pub mod layers;

use serde_json::{Value, json};

/// The cleaning commands: id, label, tip.
pub const CLEAN: &[(&str, &str, &str)] = &[
    ("cad-ru", "Purge unused", "Removes the layers no object is on (RU)"),
    ("cad-ul", "Merge layers", "Moves a layer's objects to another layer (UL)"),
    ("cad-dd", "Delete duplicates", "Deletes the lines lying on another one (DD)"),
    ("cad-z0", "Flatten", "Brings every object to Z 0 (Z0)"),
    ("cad-j", "Join into polylines", "Joins lines meeting end to end into polylines (J)"),
    ("cad-ts", "Texts", "Find and replace in the texts, their height (TS)"),
];

/// The drawing and modify commands: id, label, tip, the app's tool (by its label) and shape.
pub const DRAW: &[(&str, &str, &str, &str, &str)] = &[
    ("cad-l", "Line", "A line (L)", "Linea di dettaglio", "line"),
    ("cad-pl", "Polyline", "Lines in a chain (PL)", "Linea di dettaglio", "line"),
    ("cad-a", "Arc", "An arc by its ends and a point (A)", "Linea di dettaglio", "arc"),
    ("cad-c", "Circle", "A circle by its centre and a point (C)", "Linea di dettaglio", "circle"),
    ("cad-t", "Text", "A text (T)", "Testo", ""),
    ("cad-h", "Hatch", "A solid fill (H)", "Campitura", ""),
    ("cad-rec", "Rectangle", "A rectangle by two corners (REC)", "Linea di dettaglio", "rect"),
];

/// The modify commands: id, label, tip, the app's tool (by its label), engine command.
pub const MODIFY: &[(&str, &str, &str, &str, &str)] = &[
    ("cad-m", "Move", "Move (M)", "Sposta", ""),
    ("cad-co", "Copy", "Copy (CO)", "Copia", ""),
    ("cad-ro", "Rotate", "Rotate (RO)", "Ruota", ""),
    ("cad-mi", "Mirror", "Mirror (MI)", "Specchia su linea", ""),
    ("cad-sc", "Scale", "Scale (SC)", "strumento|Scala", ""),
    ("cad-tr", "Trim", "Trim (TR)", "Accorcia/Allunga", ""),
    ("cad-ex", "Extend", "Extend (EX)", "Accorcia/Allunga elemento singolo", ""),
    ("cad-o", "Offset", "Offset (O)", "Scostamento", ""),
    ("cad-br", "Break", "Break (BR)", "Dividi elemento", ""),
    ("cad-e", "Erase", "Erase the selection (E)", "", "delete"),
    ("cad-di", "Distance", "The distance between two points (DI)", "Misura tra due punti", ""),
    ("cad-u", "Undo", "Undoes the last edit of the drawing (U)", "", "undo"),
    ("cad-r", "Redo", "Redoes the edit undone (R)", "", "redo"),
];

/// The manifest: the command, its mode, the mode's panels and aliases.
pub fn manifest() -> String {
    let mut commands = vec![
        json!({ "id": "edit-cad", "icon": "icons/edit-cad.svg", "label": "Edit CAD", "place": "selection", "mode": "cad", "needs_selected": "drawing", "needs_tip": "Select an imported or linked DWG or DXF",
                "tip": "Opens the selected linked DWG or DXF in a 2D editing environment: layers, duplicates, Z values, polylines, texts, position" }),
        json!({ "id": "cad-finish", "icon": "icons/cad-finish.svg", "label": "Finish edit", "ends_mode": true, "tip": "Saves the file with a .bak copy and reloads the link" }),
        json!({ "id": "cad-cancel", "icon": "icons/cad-cancel.svg", "label": "Cancel edit", "ends_mode": true, "tip": "Discards every change to the drawing" }),
        json!({ "id": "cad-la", "icon": "icons/cad-la.svg", "label": "Layer", "tip": "Layer properties: on, freeze, lock, colour, linetype, lineweight, current (LA)" }),
        json!({ "id": "cad-al", "icon": "icons/cad-al.svg", "label": "Align to project", "tip": "Moves and rotates the drawing onto the project (AL)", "ok": "Apply", "dialog": [
            { "key": "x", "label": "Move X (m)", "kind": "number", "default": 0.0 },
            { "key": "y", "label": "Move Y (m)", "kind": "number", "default": 0.0 },
            { "key": "rotate", "label": "Rotate (°)", "kind": "number", "default": 0.0 }] }),
        json!({ "id": "cad-s", "icon": "icons/cad-s.svg", "label": "Stretch", "tip": "Moves the ends inside a crossing window, the lines follow (S)", "ok": "Apply", "dialog": [
            { "key": "x1", "label": "Window X1 (m)", "kind": "number", "default": 0.0 }, { "key": "y1", "label": "Window Y1 (m)", "kind": "number", "default": 0.0 },
            { "key": "x2", "label": "Window X2 (m)", "kind": "number", "default": 1.0 }, { "key": "y2", "label": "Window Y2 (m)", "kind": "number", "default": 1.0 },
            { "key": "dx", "label": "Move X (m)", "kind": "number", "default": 0.0 }, { "key": "dy", "label": "Move Y (m)", "kind": "number", "default": 0.0 }] }),
        json!({ "id": "cad-id", "icon": "icons/cad-id.svg", "label": "ID point", "tip": "The X and Y of a point picked in the drawing (ID)", "pick": true }),
        json!({ "id": "cad-all", "icon": "icons/cad-all.svg", "label": "Select all", "tip": "Selects every object of the drawing not on a locked layer" }),
        json!({ "id": "cad-liso", "icon": "icons/cad-liso.svg", "label": "Isolate", "tip": "Only the selected objects' layers stay on" }),
        json!({ "id": "cad-isoff", "icon": "icons/cad-isoff.svg", "label": "All on", "tip": "Every layer on" }),
        json!({ "id": "cad-lcurobj", "icon": "icons/cad-lcurobj.svg", "label": "Current from object", "tip": "The selected object's layer becomes current" }),
        json!({ "id": "cad-props", "icon": "icons/cad-props.svg", "label": "Properties", "tip": "Colour, linetype and lineweight of the selection", "ok": "Apply", "dialog": [
            { "key": "color", "label": "Colour", "kind": "choice", "choices": [{ "value": "-", "label": "(unchanged)" }, { "value": "ByLayer", "label": "ByLayer" }, { "value": [255, 69, 69], "label": "Red" }, { "value": [255, 225, 77], "label": "Yellow" },
              { "value": [77, 220, 106], "label": "Green" }, { "value": [79, 227, 255], "label": "Cyan" }, { "value": [90, 134, 255], "label": "Blue" }, { "value": [255, 85, 255], "label": "Magenta" }, { "value": [242, 242, 242], "label": "White" }], "default": "-" },
            { "key": "linetype", "label": "Linetype", "kind": "choice", "choices": [{ "value": "-", "label": "(unchanged)" }, { "value": "ByLayer", "label": "ByLayer" }, { "value": "Continuous", "label": "Continuous" }, { "value": "DASHED", "label": "DASHED" }, { "value": "CENTER", "label": "CENTER" }], "default": "-" },
            { "key": "lineweight", "label": "Lineweight", "kind": "choice", "choices": [{ "value": "-", "label": "(unchanged)" }, { "value": "ByLayer", "label": "ByLayer" }, { "value": "0.13 mm", "label": "0.13 mm" }, { "value": "0.18 mm", "label": "0.18 mm" }, { "value": "0.25 mm", "label": "0.25 mm" }, { "value": "0.35 mm", "label": "0.35 mm" }, { "value": "0.50 mm", "label": "0.50 mm" }], "default": "-" }] }),
        json!({ "id": "cad-x", "icon": "icons/cad-x.svg", "label": "Explode blocks", "tip": "Blocks become their objects (X)", "ok": "Apply", "dialog": [{ "label": "Explode blocks", "kind": "label" }] }),
    ];
    for (id, label, tip, tool, shape) in DRAW {
        commands.push(
            json!({ "id": id, "icon": format!("icons/{id}.svg"), "label": label, "tip": tip, "tool": tool, "shape": shape, "line_style_prefix": "CAD: " }),
        );
    }
    for (id, label, tip, tool, engine) in MODIFY {
        let mut c = json!({ "id": id, "icon": format!("icons/{id}.svg"), "label": label, "tip": tip });
        if tool.is_empty() {
            c["engine"] = json!(engine)
        } else {
            c["tool"] = json!(tool)
        }
        commands.push(c);
    }
    for (id, label, tip) in CLEAN {
        let dialog = match *id {
            "cad-ul" => json!([{ "key": "source", "label": "Layers to merge", "kind": "choice", "choices_from": true },
                               { "key": "target", "label": "Target layer", "kind": "choice", "choices_from": true }]),
            "cad-ts" => json!([{ "key": "find", "label": "Find", "kind": "text", "default": "" },
                               { "key": "replace", "label": "Replace with", "kind": "text", "default": "" },
                               { "key": "height", "label": "Text height (mm)", "kind": "text", "default": "" }]),
            "cad-dd" => json!([{ "key": "tolerance", "label": "Tolerance (mm)", "kind": "number", "default": 0.5 }]),
            "cad-z0" => json!([{ "key": "texts", "label": "Also blocks and texts", "kind": "bool", "default": true }]),
            "cad-j" => json!([{ "key": "tolerance", "label": "Tolerance (cm)", "kind": "number", "default": 0.05 },
                              { "key": "same_layer", "label": "Only lines of the same layer", "kind": "bool", "default": true }]),
            _ => json!([{ "label": label, "kind": "label" }]),
        };
        commands.push(json!({ "id": id, "icon": format!("icons/{id}.svg"), "label": label, "tip": tip, "ok": "Apply", "dialog": dialog }));
    }
    let ids = |v: &[&str]| v.iter().map(|s| json!(s)).collect::<Vec<_>>();
    let aliases: serde_json::Map<String, Value> = [
        ("L", "cad-l"),
        ("PL", "cad-pl"),
        ("A", "cad-a"),
        ("C", "cad-c"),
        ("T", "cad-t"),
        ("H", "cad-h"),
        ("M", "cad-m"),
        ("CO", "cad-co"),
        ("RO", "cad-ro"),
        ("MI", "cad-mi"),
        ("SC", "cad-sc"),
        ("S", "cad-s"),
        ("TR", "cad-tr"),
        ("EX", "cad-ex"),
        ("O", "cad-o"),
        ("BR", "cad-br"),
        ("E", "cad-e"),
        ("REC", "cad-rec"),
        ("DI", "cad-di"),
        ("ID", "cad-id"),
        ("U", "cad-u"),
        ("R", "cad-r"),
        ("RU", "cad-ru"),
        ("UL", "cad-ul"),
        ("X", "cad-x"),
        ("DD", "cad-dd"),
        ("Z0", "cad-z0"),
        ("J", "cad-j"),
        ("AL", "cad-al"),
        ("TS", "cad-ts"),
        ("LA", "cad-la"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), json!(v)))
    .collect();
    json!({
        "panel": { "label": "Edit CAD" },
        "commands": commands,
        "modes": [{ "id": "cad", "title": "Edit CAD", "label": "Edit CAD — L PL A C T H · M CO RO MI SC TR EX O BR E · RU UL X DD Z0 J AL TS · LA",
            "sync": { "command": "cadedit", "args": { "action": "sync" } },
            "status_from": "cad-la",
            "aliases": aliases,
            "keys": { "F3": "snaps", "F7": "grid", "F8": "ortho", "F9": "linear", "F10": "angular", "F11": "tracking" },
            "look": { "background": [24, 27, 33], "grid": [72, 80, 92], "step": 1.0, "crosshair": true, "axes": true, "dynamic_input": true },
            "tint": { "keep_style_prefix": "CAD: ", "rest": [175, 175, 175], "unpickable_from": "cad-la" },
            "palette": { "command": "cad-la", "views": [{ "key": "layer", "label": "Layer" }, { "key": "props", "label": "Properties" }] },
            "panels": [
            { "label": "Edit CAD", "always": true, "commands": ids(&["cad-finish", "cad-cancel"]) },
            { "label": "Layer", "always": true, "commands": ids(&["cad-la", "cad-liso", "cad-isoff", "cad-lcurobj"]) },
            { "label": "Properties", "always": true, "commands": ids(&["cad-props"]) },
            { "label": "Utilities", "always": true, "commands": ids(&["cad-di", "cad-id", "cad-all", "cad-u", "cad-r"]) }],
            "tabs": [
            { "label": "Draw", "panels": [{ "label": "Draw", "commands": DRAW.iter().map(|c| json!(c.0)).collect::<Vec<_>>() }] },
            { "label": "Modify", "panels": [{ "label": "Modify", "commands": MODIFY.iter().filter(|c| !["cad-di", "cad-u", "cad-r"].contains(&c.0)).map(|c| json!(c.0)).chain([json!("cad-s")]).collect::<Vec<_>>() }] },
            { "label": "Clean", "panels": [
                { "label": "Clean", "commands": CLEAN.iter().map(|c| json!(c.0)).chain([json!("cad-x")]).collect::<Vec<_>>() },
                { "label": "Position", "commands": ids(&["cad-al"]) }] }] }]
    })
    .to_string()
}

/// `text` in the interface's language (the host's catalogues, from `lang/*.ftl`), `{n}` replaced.
pub fn tr(query: Query, text: &str, n: usize) -> String {
    let t = query("tr", &json!({ "text": text }).to_string()).ok().and_then(|s| serde_json::from_str::<String>(&s).ok()).unwrap_or_else(|| text.to_owned());
    t.replace("{n}", &n.to_string())
}

/// The host's answers.
pub type Query<'a> = &'a dyn Fn(&str, &str) -> Result<String, String>;

fn q(query: Query, what: &str, args: Value) -> Result<Value, String> {
    serde_json::from_str(&query(what, &args.to_string())?).map_err(|e| e.to_string())
}

/// The drawing being edited (set when the edit begins).
static EDITING: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

/// Remembers (or forgets) the drawing being edited.
pub fn set_editing(id: Option<u64>) {
    *EDITING.lock().unwrap_or_else(|e| e.into_inner()) = id;
}

/// The linked drawing being edited, else the one selected: its id and its data.
pub fn selected(query: Query) -> Result<(u64, Value), String> {
    let editing = *EDITING.lock().unwrap_or_else(|e| e.into_inner());
    let sel = q(query, "selection", json!({}))?;
    let ids: Vec<u64> = editing.into_iter().chain(sel.as_array().into_iter().flatten().filter_map(Value::as_u64)).collect();
    for id in ids {
        let e = q(query, "element", json!({ "id": id }))?;
        if e.get("drawing").is_some() {
            return Ok((id, e));
        }
    }
    Err("select a linked CAD file".into())
}

/// What a command does to the drawing (`apply`) or would do (its count): the new drawing and the
/// move/turn for the host, the number of objects involved.
pub fn act(id: &str, args: &Value, e: &Value) -> Result<(Value, Value, usize), String> {
    let mut d = e["drawing"].clone();
    let mut extra = json!({});
    let n = match id {
        "cad-ru" => clean::purge_layers(&mut d),
        "cad-ul" => clean::merge_layers(&mut d, args["source"].as_str().unwrap_or(""), args["target"].as_str().unwrap_or("")),
        "cad-dd" => clean::delete_duplicates(&mut d, args["tolerance"].as_f64().unwrap_or(0.5) / 1000.0),
        "cad-z0" => clean::flatten_on(&mut d, args["texts"].as_bool().unwrap_or(true)),
        "cad-j" => clean::join_polylines_on(&mut d, args["tolerance"].as_f64().unwrap_or(0.05) / 100.0, args["same_layer"].as_bool().unwrap_or(true)),
        "cad-ts" => clean::texts(
            &mut d,
            args["find"].as_str().unwrap_or(""),
            args["replace"].as_str().unwrap_or(""),
            args["height"].as_str().and_then(|h| h.trim().parse::<f64>().ok()).map(|h| h / 1000.0),
        ),
        "cad-la" => clean::layer_visible(&mut d, args["layer"].as_str().unwrap_or(""), args["visible"].as_bool().unwrap_or(false)),
        "cad-x" => 0,
        "cad-s" => {
            // The window and the move are in the project's metres: back into the file's frame.
            let num = |k: &str| args[k].as_f64().unwrap_or(0.0);
            clean::stretch(&mut d, e, (num("x1"), num("y1")), (num("x2"), num("y2")), (num("dx"), num("dy")))
        }
        "cad-al" => {
            extra = json!({ "move": [args["x"].as_f64().unwrap_or(0.0), args["y"].as_f64().unwrap_or(0.0)], "rotate": args["rotate"].as_f64().unwrap_or(0.0) });
            1
        }
        other => return Err(format!("unknown command {other}")),
    };
    Ok((d, extra, n))
}

/// The looks of the selected lines (their line styles `CAD: …`).
pub fn selection_looks(query: Query) -> Vec<layers::Look> {
    let sel = q(query, "selection", json!({})).unwrap_or_default();
    sel.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter_map(|id| {
            let e = q(query, "element", json!({ "id": id })).ok()?;
            let st = find_u64(&e, "line_style")?;
            let s = q(query, "element", json!({ "id": st })).ok()?;
            layers::parse_style(find_str(&s, "name")?)
        })
        .collect()
}

/// The first value under `key` anywhere in `v` (element data are wrapped by kind).
fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        _ => None,
    }
}
fn find_u64(v: &Value, key: &str) -> Option<u64> {
    find(v, key)?.as_u64()
}
fn find_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    find(v, key)?.as_str()
}

/// ID point's line: the point's X and Y in metres (the mockup's "X = … Y = …").
pub fn point_id(x: f64, y: f64) -> String {
    format!("X = {x:.3}   Y = {y:.3}   Z = 0.000")
}

/// The palette's state.
pub static UI: std::sync::Mutex<Option<layers::Ui>> = std::sync::Mutex::new(None);

/// The palette's preview: the view asked (`palette`), or the locked layers' styles (`unpickable`).
pub fn palette_preview(query: Query, a: &Value, e: &Value) -> Option<String> {
    let d = &e["drawing"];
    if a.get("unpickable").is_some() {
        return Some(json!(layers::locked_styles(d)).to_string());
    }
    let view = a.get("palette").and_then(Value::as_str).or(a.get("status").map(|_| ""))?;
    let sel = selection_looks(query);
    let mut g = UI.lock().unwrap_or_else(|e| e.into_inner());
    let ui = g.get_or_insert_with(Default::default);
    if a.get("status").is_some() {
        return Some(json!(format!("{} {} · {}", tr(query, "Layer:", 0), layers::current(d), tr(query, "Selection: {n}", sel.len()))).to_string());
    }
    let mut v = if view == "props" {
        layers::props_view_scaled(d, e["name"].as_str().unwrap_or(""), &sel, e["scale"].as_f64().unwrap_or(1.0))
    } else {
        layers::layer_view(d, ui)
    };
    v["counts"] = json!({ "props": sel.len() });
    for k in ["title", "subtitle", "note"] {
        if let Some(t) = v[k].as_str().map(str::to_owned) {
            v[k] = json!(tr(query, &t, 0));
        }
    }
    Some(v.to_string())
}

/// A palette change: the new drawing for the host's `set`, or a `restyle` of the selection.
pub enum Change {
    Select(String),
    Drawing(Value, String),
    Restyle(String, Value),
    Nothing(String),
}

pub fn palette_change(query: Query, a: &Value, e: &Value) -> Result<Change, String> {
    if a["view"] == "props" {
        let f = a["field"].as_str().unwrap_or("");
        return Ok(match layers::restyle(f, &a["value"]) {
            Some((k, v)) => Change::Restyle(k, v),
            None => Change::Nothing(String::new()),
        });
    }
    if a["button"] == "select" {
        return Ok(Change::Select(layers::current(&e["drawing"])));
    }
    let mut d = e["drawing"].clone();
    let before = d.clone();
    let sel: Vec<String> = selection_looks(query).into_iter().map(|l| l.0).collect();
    let mut g = UI.lock().unwrap_or_else(|e| e.into_inner());
    let msg = layers::apply(&mut d, g.get_or_insert_with(Default::default), a, &sel)?;
    Ok(if d == before { Change::Nothing(msg) } else { Change::Drawing(d, msg) })
}

/// The layers of the drawing, as a dialog's choices.
pub fn layer_choices(e: &Value) -> String {
    json!(
        e["drawing"]["layers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| json!({ "value": l["name"], "label": l["name"], "on": l["visible"] != false }))
            .collect::<Vec<_>>()
    )
    .to_string()
}

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;
    use serde_json::{Value, json};

    struct EditCad;

    fn query(w: &str, a: &str) -> Result<String, String> {
        document::query(w, a)
    }

    impl Guest for EditCad {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            // Finish and Cancel always reach the host: it knows the edit going on.
            if id == "cad-finish" || id == "cad-cancel" {
                crate::set_editing(None);
                document::run("cadedit", &json!({ "action": if id == "cad-finish" { "end" } else { "cancel" } }).to_string());
                return Ok(String::new());
            }
            let (cad, e) = crate::selected(&query)?;
            let edit = |action: &str| document::run("cadedit", &json!({ "id": cad, "action": action }).to_string());
            match id.as_str() {
                "edit-cad" => {
                    crate::set_editing(Some(cad));
                    document::run("cadedit", &json!({ "id": cad, "action": "begin", "explode": true }).to_string());
                }
                "cad-finish" | "cad-cancel" => {
                    crate::set_editing(None);
                    edit(if id == "cad-finish" { "end" } else { "cancel" })
                }
                "cad-id" => {
                    let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
                    return Ok(crate::point_id(a["x"].as_f64().unwrap_or(0.0), a["y"].as_f64().unwrap_or(0.0)));
                }
                "cad-all" => {
                    document::run("cadedit", &json!({ "id": cad, "action": "select" }).to_string());
                    return Ok(String::new());
                }
                "cad-props" => {
                    let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
                    for f in ["color", "linetype", "lineweight"].into_iter().filter(|f| a[*f] != "-") {
                        if let Some((field, value)) = crate::layers::restyle(f, &a[f]) {
                            document::run("cadedit", &json!({ "id": cad, "action": "restyle", "field": field, "value": value }).to_string());
                        }
                    }
                    return Ok(String::new());
                }
                "cad-la" | "cad-liso" | "cad-isoff" | "cad-lcurobj" => {
                    let mut a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
                    if id != "cad-la" {
                        a = json!({ "view": "layer", "button": match id.as_str() { "cad-liso" => "isolate", "cad-isoff" => "allon", _ => "curobj" } });
                    }
                    return match crate::palette_change(&query, &a, &e)? {
                        crate::Change::Drawing(d, msg) => {
                            document::run("cadedit", &json!({ "id": cad, "action": "set", "drawing": d }).to_string());
                            Ok(msg)
                        }
                        crate::Change::Restyle(field, value) => {
                            document::run("cadedit", &json!({ "id": cad, "action": "restyle", "field": field, "value": value }).to_string());
                            Ok(String::new())
                        }
                        crate::Change::Nothing(msg) => Ok(msg),
                        crate::Change::Select(layer) => {
                            document::run("cadedit", &json!({ "id": cad, "action": "select", "layer": layer }).to_string());
                            Ok(String::new())
                        }
                    };
                }
                _ => {
                    let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
                    let (d, extra, n) = crate::act(&id, &a, &e)?;
                    let mut set = json!({ "id": cad, "action": "set", "drawing": d });
                    for (k, v) in extra.as_object().into_iter().flatten() {
                        set[k] = v.clone();
                    }
                    document::run("cadedit", &set.to_string());
                    return Ok(format!("{n}"));
                }
            }
            Ok(e["name"].as_str().unwrap_or("").to_owned())
        }
        fn preview(id: String, args: String) -> String {
            let Ok((_, e)) = crate::selected(&query) else { return String::new() };
            let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
            if let Some(p) = crate::palette_preview(&query, &a, &e) {
                return p;
            }
            if a.get("choices").is_some() {
                return crate::layer_choices(&e);
            }
            crate::act(&id, &a, &e).map(|r| crate::tr(&query, "Objects involved: {n}", r.2)).unwrap_or_default()
        }
    }
    export!(EditCad);
}
