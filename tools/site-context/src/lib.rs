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

/// The public Overpass servers, tried in turn.
pub const SERVERS: [&str; 2] =
    ["https://overpass-api.de/api/interpreter", "https://overpass.kumi.systems/api/interpreter"];

/// The Overpass query (URL-encoded) of buildings and roads within `radius` m of `(lat, lon)`.
pub fn overpass_url(server: &str, lat: f64, lon: f64, radius: f64) -> String {
    let q = format!("[out:json][timeout:25];(way[\"building\"](around:{radius},{lat},{lon});way[\"highway\"](around:{radius},{lat},{lon}););out geom;");
    let enc: String = q
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("{server}?data={enc}")
}

/// A building's height (m): its `height` tag, else 3 m per `building:levels`, else 6 m.
fn height(tags: &Value) -> f64 {
    let num = |k: &str| tags[k].as_str().and_then(|s| s.trim_end_matches(" m").trim().parse::<f64>().ok());
    num("height").or_else(|| num("building:levels").map(|l| l * 3.0)).filter(|h| *h > 0.0).unwrap_or(6.0)
}

/// A road's width (m) by its OpenStreetMap class.
fn road_width(tags: &Value) -> f64 {
    if let Some(w) = tags["width"].as_str().and_then(|w| w.trim_end_matches(" m").parse::<f64>().ok()) {
        return w;
    }
    match tags["highway"].as_str().unwrap_or("") {
        "motorway" | "trunk" | "primary" => 10.0,
        "secondary" | "tertiary" => 8.0,
        "residential" | "unclassified" | "living_street" => 6.0,
        "service" => 4.0,
        "footway" | "path" | "cycleway" | "pedestrian" | "steps" => 2.0,
        _ => 5.0,
    }
}

/// The pieces of a polyline within `r` of the origin (a way leaving and re-entering the radius
/// gives several).
fn clip(pts: &[[f64; 2]], r: f64) -> Vec<Vec<[f64; 2]>> {
    let inside = |p: &[f64; 2]| (p[0] * p[0] + p[1] * p[1]).sqrt() <= r;
    let mut out = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        if inside(p) {
            cur.push(*p);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter().filter(|c| c.len() >= 2).collect()
}

/// Ways of one width joined end to end where they meet (OpenStreetMap splits a street at
/// every junction or change of tags).
fn join(mut ways: Vec<Vec<[f64; 2]>>) -> Vec<Vec<[f64; 2]>> {
    let same = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.05;
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    while let Some(mut w) = ways.pop() {
        loop {
            let (first, last) = (w[0], *w.last().unwrap());
            let Some(i) = ways.iter().position(|o| same(o[0], last) || same(*o.last().unwrap(), last) || same(o[0], first) || same(*o.last().unwrap(), first)) else { break };
            let mut o = ways.swap_remove(i);
            if same(o[0], last) {
                w.extend(o.into_iter().skip(1));
            } else if same(*o.last().unwrap(), last) {
                o.reverse();
                w.extend(o.into_iter().skip(1));
            } else if same(*o.last().unwrap(), first) {
                o.pop();
                o.extend(w);
                w = o;
            } else {
                o.reverse();
                o.pop();
                o.extend(w);
                w = o;
            }
        }
        out.push(w);
    }
    out
}

/// A polyline widened to a strip `w` wide: its outline, the joints mitred.
fn strip(pts: &[[f64; 2]], w: f64) -> Vec<[f64; 2]> {
    let n = pts.len();
    let normal = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        [-dy / l, dx / l]
    };
    let h = w / 2.0;
    let side = |s: f64| -> Vec<[f64; 2]> {
        (0..n)
            .map(|i| {
                let n0 = if i > 0 { normal(pts[i - 1], pts[i]) } else { normal(pts[0], pts[1]) };
                let n1 = if i + 1 < n { normal(pts[i], pts[i + 1]) } else { n0 };
                let m = [n0[0] + n1[0], n0[1] + n1[1]];
                let ml = (m[0] * m[0] + m[1] * m[1]).sqrt().max(1e-9);
                let cos = ((m[0] * n0[0] + m[1] * n0[1]) / ml).max(0.3);
                let k = s * h / cos / ml;
                [pts[i][0] + m[0] * k, pts[i][1] + m[1] * k]
            })
            .collect()
    };
    let mut out = side(1.0);
    out.extend(side(-1.0).into_iter().rev());
    out
}

/// The engine commands that make the context of an Overpass JSON answer, around `(lat, lon)`
/// at the project's origin, within `radius` m: buildings as masses as tall as OpenStreetMap
/// says, roads as floors as wide as their class; masses then shown.
pub fn commands(osm: &str, lat: f64, lon: f64, radius: f64) -> Result<Vec<(String, Value)>, String> {
    let v: Value = serde_json::from_str(osm).map_err(|e| format!("OpenStreetMap: {e}"))?;
    let k = lat.to_radians().cos();
    let local = |p: &Value| -> Option<[f64; 2]> { Some([(p["lon"].as_f64()? - lon) * M_LON * k, (p["lat"].as_f64()? - lat) * M_LAT]) };
    let mut out = Vec::new();
    let mut buildings = 0;
    // Roads by width (cm), joined before they are widened.
    let mut roads: std::collections::BTreeMap<u32, Vec<Vec<[f64; 2]>>> = std::collections::BTreeMap::new();
    for e in v["elements"].as_array().into_iter().flatten().filter(|e| e["type"] == "way") {
        let mut pts: Vec<[f64; 2]> = e["geometry"].as_array().into_iter().flatten().filter_map(local).collect();
        let tags = &e["tags"];
        if tags.get("building").is_some() {
            if pts.len() > 3 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() < 3 || !pts.iter().any(|p| (p[0] * p[0] + p[1] * p[1]).sqrt() <= radius) {
                continue;
            }
            buildings += 1;
            // Mass names are unique: each building numbered.
            let name = format!("{} {buildings} {ATTRIBUTION}", tags["name"].as_str().unwrap_or("OSM"));
            out.push(("mass".into(), json!({ "name": name, "forms": [{ "kind": "extrusion", "profile": pts, "height": height(tags) }] })));
        } else if tags.get("highway").is_some() {
            roads.entry((road_width(tags) * 100.0).round() as u32).or_default().push(pts);
        }
    }
    for (w, ways) in roads {
        for way in join(ways) {
            for piece in clip(&way, radius) {
                out.push(("floor".into(), json!({ "points": strip(&piece, f64::from(w) / 100.0) })));
            }
        }
    }
    if buildings > 0 {
        out.push(("showmass".into(), json!({ "on": true })));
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
            r#"{"commands":[{"id":"context","place":"item-after:pad","job":true,"label":"Surrounding context","tip":"Buildings and roads around the project from OpenStreetMap (© OpenStreetMap contributors)","ok":"OK",
                "dialog":[{"key":"location","label":"Location…","kind":"app","open":"sun-settings"},{"key":"radius","label":"Radius","kind":"number","default":200},{"key":"source","label":"Source (optional)","kind":"text","default":"","placeholder":"Empty: OpenStreetMap around the project location; or a file or a URL"}]}]}"#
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
            let given = a["source"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_owned);
            let tr = |t: &str| -> String {
                document::query("tr", &serde_json::json!({ "text": t }).to_string()).ok().and_then(|v| serde_json::from_str::<String>(&v).ok()).unwrap_or_else(|| t.to_owned())
            };
            if lat == 0.0 && lon == 0.0 && a["source"].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err(tr("The project has no location: set it in Location"));
            }
            let urls: Vec<String> = match given {
                Some(g) => vec![g],
                None => super::SERVERS.iter().map(|s| super::overpass_url(s, lat, lon, radius)).collect(),
            };
            let mut last = String::new();
            let mut bytes = None;
            for u in &urls {
                bimopen::plugin::host::log(&format!("site-context: GET {u}"));
                match document::fetch(u) {
                    // A server busy answers with a page, not data: the next one is tried.
                    Ok(b) if b.trim_ascii_start().starts_with(b"{") => {
                        bimopen::plugin::host::log(&format!("site-context: {} bytes", b.len()));
                        bytes = Some(b);
                        break;
                    }
                    Ok(b) => last = String::from_utf8_lossy(&b[..b.len().min(200)]).into_owned(),
                    Err(e) => last = e,
                }
            }
            let bytes = bytes.ok_or_else(|| format!("{}: {last}", tr("No network or no answer from OpenStreetMap")))?;
            let cmds = super::commands(&String::from_utf8_lossy(&bytes), lat, lon, radius)?;
            if cmds.is_empty() {
                return Err(tr("OpenStreetMap has no buildings or roads within the radius"));
            }
            let buildings = cmds.iter().filter(|c| c.0 == "mass").count();
            let roads = cmds.iter().filter(|c| c.0 == "floor").count();
            for (c, args) in cmds {
                document::run(&c, &args.to_string());
            }
            Ok(format!("{} — {}", tr("{n} buildings, {m} roads added").replace("{n}", &buildings.to_string()).replace("{m}", &roads.to_string()), super::ATTRIBUTION))
        }
        /// The project's location the context is read around (the sun settings' Location).
        fn preview(_id: String, _args: String) -> String {
            let loc: Value = document::query("location", "{}").ok().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or(Value::Null);
            let (lat, lon) = (loc["latitude"].as_f64().unwrap_or(0.0), loc["longitude"].as_f64().unwrap_or(0.0));
            format!("{} {:.4}, {:.4} — {}", loc["city"].as_str().unwrap_or(""), lat, lon, super::ATTRIBUTION)
        }
    }

    export!(Context);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_recorded_answer_makes_masses_and_lines_with_the_attribution() {
        let osm = include_str!("../tests/osm-sample.json");
        let c = super::commands(osm, 41.9, 12.5, 200.0).unwrap();
        assert!(c.iter().any(|(k, a)| k == "mass" && a["name"].as_str().unwrap().contains(super::ATTRIBUTION)));
        assert!(c.iter().any(|(k, a)| k == "floor" && a["points"].as_array().unwrap().len() >= 6), "a road strip");
        assert!(c.iter().any(|(k, _)| k == "showmass"));
    }
}

#[cfg(test)]
mod url_tests {
    #[test]
    fn the_query_is_url_encoded() {
        let u = super::overpass_url(super::SERVERS[0], 39.22, 9.12, 200.0);
        assert!(u.starts_with("https://overpass-api.de/api/interpreter?data=%5Bout%3Ajson%5D") && !u.contains('"') && !u.contains(' '), "{u}");
    }
}

#[cfg(test)]
mod cagliari {
    /// A real answer around Cagliari (39.2238 N, 9.1217 E, 150 m), © OpenStreetMap contributors.
    #[test]
    fn a_real_answer_gives_buildings_and_road_surfaces() {
        let c = super::commands(include_str!("../tests/osm-cagliari.json"), 39.2238, 9.1217, 150.0).unwrap();
        let masses = c.iter().filter(|x| x.0 == "mass").count();
        let roads = c.iter().filter(|x| x.0 == "floor").count();
        assert!(masses > 5 && roads > 3, "{masses} buildings, {roads} roads");
        for (k, a) in &c {
            if k == "floor" {
                assert!(a["points"].as_array().unwrap().iter().all(|p| p[0].as_f64().unwrap().hypot(p[1].as_f64().unwrap()) < 170.0), "clipped");
            }
        }
    }
}
