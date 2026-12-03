// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Layer and Properties palette on a small drawing in the host's JSON form.

use edit_cad::layers::{self, Ui};
use serde_json::json;

fn drawing() -> serde_json::Value {
    json!({ "layers": [{ "name": "0" }, { "name": "MURI", "color": [255, 255, 255] }, { "name": "VUOTO" }],
            "items": [{ "layer": 1, "shape": "text", "at": { "x": 0, "y": 0 }, "height": 0.2, "angle": 0, "text": "A" }] })
}

#[test]
fn layer_table_and_its_changes() {
    let mut d = drawing();
    let mut ui = Ui::default();
    let v = layers::layer_view(&d, &ui);
    assert_eq!(v["rows"].as_array().unwrap().len(), 3);
    assert_eq!(v["rows"][1]["cells"]["n"], "1");
    let cell = |k: &str, row: &str, val| json!({ "view": "layer", "row": row, "key": k, "value": val });
    for (k, val) in [
        ("on", json!(false)),
        ("frozen", json!(true)),
        ("locked", json!(true)),
        ("plot", json!(false)),
        ("color", json!([1, 2, 3])),
        ("linetype", json!("DASHED")),
    ] {
        layers::apply(&mut d, &mut ui, &cell(k, "VUOTO", val), &[]).unwrap();
    }
    layers::apply(&mut d, &mut ui, &cell("lineweight", "VUOTO", json!("0.35 mm")), &[]).unwrap();
    let l = &d["layers"][2];
    assert_eq!((l["visible"].clone(), l["frozen"].clone(), l["locked"].clone(), l["plot"].clone()), (json!(false), json!(true), json!(true), json!(false)));
    assert_eq!((l["linetype"].clone(), l["lineweight"].clone(), l["color"].clone()), (json!("DASHED"), json!(35), json!([1, 2, 3])));
    assert!(layers::apply(&mut d, &mut ui, &cell("cur", "VUOTO", json!(true)), &[]).is_err(), "frozen cannot be current");
    layers::apply(&mut d, &mut ui, &cell("cur", "MURI", json!(true)), &[]).unwrap();
    assert!(layers::apply(&mut d, &mut ui, &cell("frozen", "MURI", json!(true)), &[]).is_err(), "current cannot be frozen");
    layers::apply(&mut d, &mut ui, &cell("name", "MURI", json!("muri est")), &[]).unwrap();
    assert_eq!(layers::current(&d), "MURI_EST");
    assert_eq!(layers::locked_styles(&d), vec!["CAD: VUOTO".to_owned()]);
    let b = |id: &str| json!({ "view": "layer", "button": id });
    layers::apply(&mut d, &mut ui, &b("new"), &[]).unwrap();
    assert_eq!(layers::current(&d), "LAYER1");
    layers::apply(&mut d, &mut ui, &b("isolate"), &["MURI_EST".into()]).unwrap();
    assert_eq!(d["layers"].as_array().unwrap().iter().filter(|l| l["visible"] != false).count(), 1);
    layers::apply(&mut d, &mut ui, &b("unisolate"), &[]).unwrap();
    assert_eq!(d["layers"][0]["visible"], true);
    layers::apply(&mut d, &mut ui, &b("purge"), &[]).unwrap();
    assert_eq!(d["layers"].as_array().unwrap().len(), 2, "0 and the current MURI_EST (set by Isolate) stay");
    assert_eq!(d["items"][0]["layer"], 1);
    layers::apply(&mut d, &mut ui, &b("new"), &[]).unwrap();
    layers::apply(&mut d, &mut ui, &cell("cur", "0", json!(true)), &[]).unwrap();
    layers::apply(&mut d, &mut ui, &cell("name", "LAYER1", json!("")), &[]).unwrap();
    assert!(layers::apply(&mut d, &mut ui, &cell("name", "MURI_EST", json!("")), &[]).is_err(), "a used layer stays");
    assert_eq!(d["layers"].as_array().unwrap().len(), 2, "the empty one deleted by clearing its name");
    layers::apply(&mut d, &mut ui, &json!({ "view": "layer", "field": "filter", "value": "mur" }), &[]).unwrap();
    assert_eq!(layers::layer_view(&d, &ui)["rows"].as_array().unwrap().len(), 1);
}

#[test]
fn properties_of_the_selection() {
    let d = drawing();
    assert_eq!(layers::parse_style("CAD: MURI | c=#ff0000 lt=CENTER lw=50"), Some(("MURI".into(), Some([255, 0, 0]), Some("CENTER".into()), Some(50))));
    let one = layers::props_view(&d, "x.dxf", &[("MURI".into(), None, None, None)]);
    assert_eq!(one["fields"][0]["value"], "MURI");
    assert_eq!(one["fields"][3]["value"], "ByLayer");
    let two = layers::props_view(&d, "x.dxf", &[("MURI".into(), None, None, None), ("0".into(), None, Some("DASHED".into()), Some(25))]);
    assert_eq!(two["fields"][0]["value"], "*varies*");
    assert_eq!(two["fields"][4]["value"], "*varies*");
    assert_eq!(layers::restyle("lineweight", &json!("0.25 mm")), Some(("lineweight".into(), json!(25))));
    assert_eq!(layers::restyle("layer", &json!("*varies*")), None);
    let none = layers::props_view(&d, "x.dxf", &[]);
    assert_eq!((none["fields"][0]["label"].clone(), none["fields"][1]["value"].clone()), (json!("Units"), json!("1")));
}
