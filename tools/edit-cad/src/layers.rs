// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Layer and Properties palette of `Edit CAD` (the mockup's layerPanel, layerTable, lmgrWin
//! and objProps) and what its changes do to the drawing in the host's JSON form.

use serde_json::{Value, json};

/// Linetypes offered (the mockup's "Continuous, Dashed, Center").
pub const LINETYPES: &[&str] = &["Continuous", "DASHED", "CENTER"];
/// Lineweights offered, hundredths of a mm (-3: default).
pub const LINEWEIGHTS: &[i64] = &[-3, 13, 18, 25, 35, 50];
/// The colour a new layer takes (the mockup's grey).
pub const NEW_COLOR: [u8; 3] = [0x9a, 0xa3, 0xaf];

/// The palette's own state: the name filter, the manager's filter, the layers' «on» before Isolate.
#[derive(Default)]
pub struct Ui {
    pub filter: String,
    pub show: String,
    pub isolated: Option<Vec<bool>>,
}

/// The object counts per layer.
pub fn counts(d: &Value) -> Vec<usize> {
    let n = d["layers"].as_array().map_or(0, Vec::len);
    let mut c = vec![0; n];
    for it in d["items"].as_array().into_iter().flatten() {
        if let Some(x) = it["layer"].as_u64().and_then(|l| c.get_mut(l as usize)) {
            *x += 1;
        }
    }
    c
}

fn name(l: &Value) -> &str {
    l["name"].as_str().unwrap_or("")
}

fn idx(d: &Value, n: &str) -> Option<usize> {
    d["layers"].as_array()?.iter().position(|l| name(l) == n)
}

/// The current layer: the drawing's, else «0», else the first.
pub fn current(d: &Value) -> String {
    let c = d["current"].as_str().unwrap_or("");
    if idx(d, c).is_some() {
        return c.to_owned();
    }
    if idx(d, "0").is_some() { "0".into() } else { d["layers"][0]["name"].as_str().unwrap_or("0").to_owned() }
}

/// A lineweight as the palette writes it.
pub fn lw_label(w: i64) -> String {
    if w < 0 { "Default".into() } else { format!("{:.2} mm", w as f64 / 100.0) }
}

fn lw_value(s: &str) -> Option<i64> {
    LINEWEIGHTS.iter().copied().find(|w| lw_label(*w) == s)
}

/// The Layer view (layerPanel + layerTable): current layer and filters, the table, the buttons.
pub fn layer_view(d: &Value, ui: &Ui) -> Value {
    let cur = current(d);
    let cnt = counts(d);
    let ls = d["layers"].as_array().cloned().unwrap_or_default();
    let thawed: Vec<Value> = ls.iter().filter(|l| l["frozen"] != true).map(|l| json!(name(l))).collect();
    let f = ui.filter.to_lowercase();
    let rows: Vec<Value> = ls
        .iter()
        .enumerate()
        .filter(|(_, l)| f.is_empty() || name(l).to_lowercase().contains(&f))
        .filter(|(i, _)| match ui.show.as_str() {
            "Used" => cnt[*i] > 0,
            "Empty" => cnt[*i] == 0,
            _ => true,
        })
        .map(|(i, l)| {
            json!({ "id": name(l), "cells": {
                "cur": name(l) == cur, "name": name(l), "on": l["visible"] != false, "frozen": l["frozen"] == true, "locked": l["locked"] == true,
                "color": l["color"], "linetype": l["linetype"].as_str().unwrap_or("Continuous"), "lineweight": lw_label(l["lineweight"].as_i64().unwrap_or(-3)),
                "plot": l["plot"] != false, "n": cnt[i].to_string() } })
        })
        .collect();
    let used = cnt.iter().filter(|n| **n > 0).count();
    let col = |k: &str, label: &str, tip: &str, kind: &str| json!({ "key": k, "label": label, "tip": tip, "kind": kind });
    json!({
        "fields": [
            { "key": "current", "label": "Current layer", "kind": "choice", "value": cur, "choices": thawed },
            { "key": "filter", "label": "Filter", "kind": "text", "value": ui.filter },
            { "key": "show", "label": "Show", "kind": "choice", "value": if ui.show.is_empty() { "All" } else { ui.show.as_str() },
              "choices": [format!("All"), format!("Used"), format!("Empty")] }
        ],
        "columns": [
            col("cur", "St.", "Status (current)", "current"), col("name", "Name", "Name", "edit"), col("on", "On", "On / off", "toggle"),
            col("frozen", "Frz.", "Frozen", "toggle"), col("locked", "Lck.", "Locked", "toggle"), col("color", "Col.", "Colour", "color"),
            json!({ "key": "linetype", "label": "Linetype", "tip": "Linetype", "kind": "choice", "choices": LINETYPES }),
            json!({ "key": "lineweight", "label": "Weight", "tip": "Lineweight", "kind": "choice", "choices": LINEWEIGHTS.iter().map(|w| lw_label(*w)).collect::<Vec<_>>() }),
            col("plot", "Plot", "Plot", "toggle"), col("n", "N.", "Number of objects", "text")
        ],
        "rows": rows,
        "buttons": [
            { "id": "new", "label": "New layer" },
            { "id": "isolate", "label": "Isolate" },
            { "id": if ui.isolated.is_some() { "unisolate" } else { "allon" }, "label": if ui.isolated.is_some() { "End isolation" } else { "All on" } },
            { "id": "curobj", "label": "Current from object" },
            { "id": "select", "label": "Select objects" },
            { "id": "purge", "label": "Delete empty layers", "enabled": ls.iter().enumerate().any(|(i, l)| cnt[i] == 0 && name(l) != "0" && name(l) != cur) }
        ],
        "note": format!("Current: {cur} · {} layers · {used} used", ls.len())
    })
}

/// The looks of the selected objects: layer name, colour, linetype, lineweight (`None`: by layer).
pub type Look = (String, Option<[u8; 3]>, Option<String>, Option<i64>);

/// A line style's name back into its look (`CAD: <layer>[ | c=#rrggbb lt=X lw=N]`).
pub fn parse_style(s: &str) -> Option<Look> {
    let rest = s.strip_prefix("CAD: ")?;
    let (layer, own) = match rest.rsplit_once(" |") {
        Some((l, o)) => (l, o),
        None => (rest, ""),
    };
    let (mut c, mut t, mut w) = (None, None, None);
    for p in own.split_whitespace() {
        if let Some(h) = p.strip_prefix("c=#").filter(|h| h.len() == 6) {
            let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
            c = Some([b(0), b(2), b(4)]);
        } else if let Some(x) = p.strip_prefix("lt=") {
            t = Some(x.to_owned());
        } else if let Some(x) = p.strip_prefix("lw=") {
            w = x.parse().ok();
        }
    }
    Some((layer.to_owned(), c, t, w))
}

/// The Properties view (objProps): the drawing without a selection, else the selection's layer,
/// colour, linetype and lineweight, editable ("*varies*" when they differ).
pub fn props_view(d: &Value, file: &str, sel: &[Look]) -> Value {
    props_view_scaled(d, file, sel, 1.0)
}

/// As [`props_view`], with the drawing's scale for the Units row.
pub fn props_view_scaled(d: &Value, file: &str, sel: &[Look], scale: f64) -> Value {
    let layers: Vec<Value> = d["layers"].as_array().into_iter().flatten().map(|l| json!(name(l))).collect();
    if sel.is_empty() {
        return json!({ "title": file, "subtitle": "2D drawing · no selection",
            "fields": [
                { "key": "-", "label": "Units", "kind": "info", "value": format!("m (from the file) × {scale}") },
                { "key": "-", "label": "Objects", "kind": "info", "value": d["items"].as_array().map_or(0, Vec::len).to_string() },
                { "key": "-", "label": "Layers", "kind": "info", "value": layers.len().to_string() },
                { "key": "-", "label": "Current layer", "kind": "info", "value": current(d) }],
            "note": "Click an object to see its properties. The BIM model underneath is not picked." });
    }
    let one = |f: &dyn Fn(&Look) -> String| {
        let v: std::collections::BTreeSet<String> = sel.iter().map(f).collect();
        if v.len() == 1 { v.into_iter().next().unwrap_or_default() } else { "*varies*".into() }
    };
    let layer = one(&|l| l.0.clone());
    let lt = one(&|l| l.2.clone().unwrap_or_else(|| "ByLayer".into()));
    let lw = one(&|l| l.3.map_or_else(|| "ByLayer".into(), lw_label));
    let col = one(&|l| l.1.map_or_else(|| "ByLayer".into(), |c| format!("{c:?}")));
    let with_varies = |v: &str, mut c: Vec<Value>| {
        if v == "*varies*" {
            c.insert(0, json!("*varies*"));
        }
        c
    };
    let lts = with_varies(&lt, std::iter::once(json!("ByLayer")).chain(LINETYPES.iter().map(|t| json!(t))).collect());
    let lws = with_varies(&lw, std::iter::once(json!("ByLayer")).chain(LINEWEIGHTS.iter().map(|w| json!(lw_label(*w)))).collect());
    let swatch = sel.iter().find_map(|l| l.1).map(|c| json!(c)).unwrap_or_else(|| {
        let i = idx(d, &sel[0].0).unwrap_or(0);
        d["layers"][i]["color"].clone()
    });
    json!({
        "title": if sel.len() > 1 { format!("{} objects", sel.len()) } else { "Object".into() },
        "subtitle": if sel.len() > 1 { "multiple selection".to_owned() } else { format!("on layer {}", sel[0].0) },
        "fields": [
            { "key": "layer", "label": "Layer", "kind": "choice", "value": layer, "choices": with_varies(&layer, layers) },
            { "key": "color", "label": "Colour", "kind": "color", "value": swatch },
            { "key": "colorby", "label": "Colour by layer", "kind": "bool", "value": col == "ByLayer" },
            { "key": "linetype", "label": "Linetype", "kind": "choice", "value": lt, "choices": lts },
            { "key": "lineweight", "label": "Lineweight", "kind": "choice", "value": lw, "choices": lws }]
    })
}

/// A Properties change as the host's `restyle {field, value}`; `None` for "*varies*" or a no-op.
pub fn restyle(field: &str, v: &Value) -> Option<(String, Value)> {
    if v.as_str() == Some("*varies*") {
        return None;
    }
    Some(match field {
        "layer" => ("layer".into(), v.clone()),
        "color" => ("color".into(), v.clone()),
        "colorby" => ("color".into(), if v == true { json!("ByLayer") } else { return None }),
        "linetype" => ("linetype".into(), v.clone()),
        "lineweight" => (
            "lineweight".into(),
            match v.as_str() {
                Some("ByLayer") => json!("ByLayer"),
                Some(s) => json!(lw_value(s)?),
                None => return None,
            },
        ),
        _ => return None,
    })
}

/// A Layer view change on the drawing (`lt`, `setcur`, `newlayer`, `isoff`, `liso`, `ldel`,
/// rename): the message, or an error the user reads. `sel_layers`: the selection's layers.
pub fn apply(d: &mut Value, ui: &mut Ui, a: &Value, sel_layers: &[String]) -> Result<String, String> {
    let cur = current(d);
    if let Some(f) = a["field"].as_str() {
        let v = &a["value"];
        return match f {
            "current" => set_current(d, v.as_str().unwrap_or("")),
            "filter" => {
                ui.filter = v.as_str().unwrap_or("").to_owned();
                Ok(String::new())
            }
            "show" => {
                ui.show = v.as_str().unwrap_or("All").to_owned();
                Ok(String::new())
            }
            _ => Err(format!("unknown field {f}")),
        };
    }
    if let Some(b) = a["button"].as_str() {
        let ls = d["layers"].as_array_mut().ok_or("no layers")?;
        return match b {
            "new" => {
                let mut i = 1;
                while ls.iter().any(|l| name(l) == format!("LAYER{i}")) {
                    i += 1;
                }
                let n = format!("LAYER{i}");
                ls.push(json!({ "name": n, "color": NEW_COLOR, "visible": true, "frozen": false, "locked": false, "linetype": "Continuous", "lineweight": -3, "plot": true }));
                d["current"] = json!(n);
                Ok(format!("New layer {n} (current)"))
            }
            "allon" | "unisolate" => {
                match ui.isolated.take().filter(|_| b == "unisolate") {
                    Some(prev) => ls.iter_mut().zip(prev).for_each(|(l, on)| l["visible"] = json!(on)),
                    None => ls.iter_mut().for_each(|l| l["visible"] = json!(true)),
                }
                Ok("All layers on".into())
            }
            "isolate" => {
                if sel_layers.is_empty() {
                    return Err("Select the objects of the layers to isolate".into());
                }
                ui.isolated = Some(ls.iter().map(|l| l["visible"] != false).collect());
                for l in ls.iter_mut() {
                    let on = sel_layers.iter().any(|s| s == name(l));
                    l["visible"] = json!(on);
                }
                if !sel_layers.contains(&cur) {
                    d["current"] = json!(sel_layers[0]);
                }
                Ok(format!("Isolated: {}", sel_layers.join(", ")))
            }
            "curobj" => match sel_layers.first() {
                Some(l) => set_current(d, l),
                None => Err("Select an object".into()),
            },
            "purge" => {
                let cnt = counts(d);
                let keep: Vec<bool> =
                    d["layers"].as_array().into_iter().flatten().enumerate().map(|(i, l)| cnt[i] > 0 || name(l) == "0" || name(l) == cur).collect();
                let n = keep.iter().filter(|k| !**k).count();
                remove_layers(d, &keep);
                Ok(format!("{n} empty layers deleted"))
            }
            _ => Err(format!("unknown button {b}")),
        };
    }
    let row = a["row"].as_str().unwrap_or("");
    let i = idx(d, row).ok_or_else(|| format!("no layer {row}"))?;
    let v = &a["value"];
    let l = &mut d["layers"][i];
    match a["key"].as_str().unwrap_or("") {
        "cur" => return set_current(d, row),
        "on" => l["visible"] = v.clone(),
        "frozen" => {
            if row == cur && v == true {
                return Err("The current layer cannot be frozen".into());
            }
            l["frozen"] = v.clone();
        }
        "locked" => l["locked"] = v.clone(),
        "plot" => l["plot"] = v.clone(),
        "color" => l["color"] = v.clone(),
        "linetype" => l["linetype"] = v.clone(),
        "lineweight" => l["lineweight"] = json!(lw_value(v.as_str().unwrap_or("")).unwrap_or(-3)),
        "name" => {
            let nn = v.as_str().unwrap_or("").trim().to_uppercase().split_whitespace().collect::<Vec<_>>().join("_");
            if nn.is_empty() {
                // A name cleared: the layer deleted, when empty, not «0» and not current.
                if counts(d)[i] > 0 || row == "0" || row == cur {
                    return Err("Only empty layers that are not current are deleted".into());
                }
                let keep: Vec<bool> = (0..counts(d).len()).map(|j| j != i).collect();
                remove_layers(d, &keep);
                return Ok(format!("Layer {row} deleted"));
            }
            if idx(d, &nn).is_some() {
                return Err(format!("Layer {nn} exists"));
            }
            d["layers"][i]["name"] = json!(nn);
            if cur == row {
                d["current"] = json!(nn);
            }
            return Ok(format!("Layer {row} renamed to {nn}"));
        }
        k => return Err(format!("unknown column {k}")),
    }
    Ok(String::new())
}

fn set_current(d: &mut Value, n: &str) -> Result<String, String> {
    let i = idx(d, n).ok_or_else(|| format!("no layer {n}"))?;
    if d["layers"][i]["frozen"] == true {
        return Err("A frozen layer cannot be current".into());
    }
    d["current"] = json!(n);
    Ok(format!("Current layer: {n}"))
}

/// Removes the layers not kept, renumbering the objects' layer indices.
pub fn remove_layers(d: &mut Value, keep: &[bool]) {
    let mut map = Vec::new();
    let mut k = 0u64;
    for on in keep {
        map.push(k);
        if *on {
            k += 1;
        }
    }
    if let Some(ls) = d["layers"].as_array_mut() {
        let mut i = 0;
        ls.retain(|_| {
            i += 1;
            keep[i - 1]
        });
    }
    for it in d["items"].as_array_mut().into_iter().flatten() {
        if let Some(l) = it["layer"].as_u64() {
            it["layer"] = json!(map.get(l as usize).copied().unwrap_or(0));
        }
    }
}

/// The line styles of locked layers (not picked).
pub fn locked_styles(d: &Value) -> Vec<String> {
    d["layers"].as_array().into_iter().flatten().filter(|l| l["locked"] == true).map(|l| format!("CAD: {}", name(l))).collect()
}
