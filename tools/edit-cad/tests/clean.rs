// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The cleaning commands on a small drawing in the host's JSON form.

use edit_cad::clean;
use serde_json::json;

fn line(l: u64, a: (f64, f64), b: (f64, f64)) -> serde_json::Value {
    json!({ "layer": l, "shape": "curve", "curve": { "shape": "line", "a": { "x": a.0, "y": a.1 }, "b": { "x": b.0, "y": b.1 } } })
}

#[test]
fn the_cleaning_commands() {
    let mut d = json!({
        "layers": [{ "name": "0" }, { "name": "A-WALL" }, { "name": "VUOTO" }, { "name": "B" }],
        "items": [line(1, (0.0, 0.0), (1.0, 0.0)), line(1, (1.0, 0.0), (0.0, 0.0)), line(1, (1.0, 0.0), (1.0, 1.0)),
                  { "layer": 3, "shape": "text", "at": { "x": 0, "y": 0 }, "height": 0.2, "angle": 0, "text": "PIANO", "z": [0.9] }]
    });
    assert_eq!(clean::duplicates(&d, 0.0005), vec![1]);
    assert_eq!(clean::delete_duplicates(&mut d, 0.0005), 1);
    assert_eq!(clean::flatten(&mut d), 1);
    assert_eq!(clean::purge_layers(&mut d), 1, "VUOTO");
    assert_eq!(clean::merge_layers(&mut d, "B", "A-WALL"), 1);
    assert_eq!(d["layers"].as_array().unwrap().len(), 2);
    assert_eq!(clean::join_polylines(&mut d, 0.0005), 1);
    assert_eq!(clean::texts(&mut d, "PIANO", "PT", Some(0.25)), 1);
    assert_eq!(clean::layer_visible(&mut d, "A-WALL", false), 1);
    assert!(d["items"].as_array().unwrap().iter().any(|i| i["shape"] == "polyline"));
}

#[test]
fn stretch_moves_the_ends_inside_the_window() {
    let mut d = json!({ "layers": [{ "name": "0" }], "items": [line(0, (0.0, 0.0), (2.0, 0.0))] });
    let cad = json!({ "origin": { "x": 10.0, "y": 0.0 }, "angle": 0.0, "scale": 1.0 });
    assert_eq!(clean::stretch(&mut d, &cad, (11.5, -1.0), (13.0, 1.0), (1.0, 0.0)), 1);
    assert_eq!(d["items"][0]["curve"]["b"]["x"], 3.0);
    assert_eq!(d["items"][0]["curve"]["a"]["x"], 0.0);
    let mut z = json!({ "layers": [{ "name": "0" }], "items": [{ "layer": 0, "shape": "text", "at": { "x": 0, "y": 0 }, "height": 0.2, "angle": 0, "text": "A", "z": [1.0] }] });
    assert_eq!(clean::flatten_on(&mut z, false), 0, "texts kept");
    assert_eq!(clean::flatten_on(&mut z, true), 1);
    let mut j = json!({ "layers": [{ "name": "0" }, { "name": "B" }], "items": [line(0, (0.0, 0.0), (1.0, 0.0)), line(1, (1.0, 0.0), (1.0, 1.0))] });
    assert_eq!(clean::join_polylines_on(&mut j.clone(), 0.0005, true), 0, "two layers apart");
    assert!(clean::join_polylines_on(&mut j, 0.0005, false) > 0, "joined across layers");
}
