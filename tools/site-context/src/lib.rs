// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Surrounding context»: the buildings (as masses) and roads (as model lines) around the
//! project, read from OpenStreetMap (© OpenStreetMap contributors, ODbL); the attribution is
//! kept in the project on every element made and shown when the command ends.

use serde_json::{Value, json};

/// The attribution OpenStreetMap's licence asks for.
pub const ATTRIBUTION: &str = "© OpenStreetMap contributors";

/// Metres per degree of latitude.
const M_LAT: f64 = 110_540.0;
/// Metres per degree of longitude at the equator.
const M_LON: f64 = 111_320.0;

/// The Overpass query of buildings and roads within `radius` m of `(lat, lon)`.
pub fn overpass_url(lat: f64, lon: f64, radius: f64) -> String {
    format!(
        "https://overpass-api.de/api/interpreter?data=[out:json][timeout:25];(way[\"building\"](around:{radius},{lat},{lon});way[\"highway\"](around:{radius},{lat},{lon}););out%20geom;"
    )
}

/// A building's height (m): its `height` tag, else 3 m per `building:levels`, else 6 m.
fn height(tags: &Value) -> f64 {
    let num = |k: &str| tags[k].as_str().and_then(|s| s.trim_end_matches(" m").trim().parse::<f64>().ok());
    num("height").or_else(|| num("building:levels").map(|l| l * 3.0)).filter(|h| *h > 0.0).unwrap_or(6.0)
}

/// The engine commands that make the context of an Overpass JSON answer, around `(lat, lon)`
/// at the project's origin: `(command, args)`.
pub fn commands(osm: &str, lat: f64, lon: f64) -> Result<Vec<(String, Value)>, String> {
    let v: Value = serde_json::from_str(osm).map_err(|e| format!("OpenStreetMap: {e}"))?;
    let k = lat.to_radians().cos();
    let local = |p: &Value| -> Option<[f64; 2]> { Some([(p["lon"].as_f64()? - lon) * M_LON * k, (p["lat"].as_f64()? - lat) * M_LAT]) };
    let mut out = Vec::new();
    for e in v["elements"].as_array().into_iter().flatten().filter(|e| e["type"] == "way") {
        let mut pts: Vec<[f64; 2]> = e["geometry"].as_array().into_iter().flatten().filter_map(local).collect();
        let tags = &e["tags"];
        if tags.get("building").is_some() {
            if pts.len() > 3 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() < 3 {
                continue;
            }
            let name = format!("{} {ATTRIBUTION}", tags["name"].as_str().unwrap_or("OSM"));
            out.push(("mass".into(), json!({ "name": name, "forms": [{ "kind": "extrusion", "profile": pts, "height": height(tags) }] })));
        } else if tags.get("highway").is_some() && pts.len() >= 2 {
            out.push(("modelline".into(), json!({ "points": pts })));
        }
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;
    use serde_json::Value;

    struct Context;

    impl Guest for Context {
        fn manifest() -> String {
            r#"{"commands":[{"id":"context","job":true,"label":"Surrounding context","tip":"Buildings and roads around the project from OpenStreetMap (© OpenStreetMap contributors)","ok":"OK",
                "dialog":[{"key":"radius","label":"Radius","kind":"number","default":200},{"key":"source","label":"Source (optional)","kind":"text","default":"","placeholder":"Empty: OpenStreetMap around the project location; or a file or a URL"}]}]}"#
                .into()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "context" {
                return Err(format!("unknown command {id}"));
            }
            let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
            let loc: Value = serde_json::from_str(&document::query("location", "{}")?).map_err(|e| e.to_string())?;
            let (lat, lon) = (loc["latitude"].as_f64().unwrap_or(0.0), loc["longitude"].as_f64().unwrap_or(0.0));
            let radius = a["radius"].as_f64().unwrap_or(200.0).clamp(10.0, 2000.0);
            // A recorded answer (a file or URL given), else the live query.
            let src = a["source"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_owned).unwrap_or_else(|| super::overpass_url(lat, lon, radius));
            let tr = |t: &str| -> String {
                document::query("tr", &serde_json::json!({ "text": t }).to_string()).ok().and_then(|v| serde_json::from_str::<String>(&v).ok()).unwrap_or_else(|| t.to_owned())
            };
            if lat == 0.0 && lon == 0.0 && a["source"].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err(tr("The project has no location: set it in Location"));
            }
            let bytes = document::fetch(&src).map_err(|e| format!("{}: {e}", tr("No network or no answer from OpenStreetMap")))?;
            let cmds = super::commands(&String::from_utf8_lossy(&bytes), lat, lon)?;
            if cmds.is_empty() {
                return Err(tr("OpenStreetMap has no buildings or roads within the radius"));
            }
            let buildings = cmds.iter().filter(|c| c.0 == "mass").count();
            let roads = cmds.len() - buildings;
            for (c, args) in cmds {
                document::run(&c, &args.to_string());
            }
            Ok(format!("{} — {}", tr("{n} buildings, {m} roads added").replace("{n}", &buildings.to_string()).replace("{m}", &roads.to_string()), super::ATTRIBUTION))
        }
        fn preview(_id: String, _args: String) -> String {
            super::ATTRIBUTION.into()
        }
    }

    export!(Context);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_recorded_answer_makes_masses_and_lines_with_the_attribution() {
        let osm = include_str!("../tests/osm-sample.json");
        let c = super::commands(osm, 41.9, 12.5).unwrap();
        assert!(c.iter().any(|(k, a)| k == "mass" && a["name"].as_str().unwrap().contains(super::ATTRIBUTION)));
        assert!(c.iter().any(|(k, _)| k == "modelline"));
    }
}
