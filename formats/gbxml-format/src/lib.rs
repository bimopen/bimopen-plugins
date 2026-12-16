// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! gbXML as an external command plugin: the energy model (the host's `data` query
//! `energy_model`) or, when there is none, the rooms as spaces with their bounding surfaces.

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct Gbxml;

    impl Guest for Gbxml {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id == "gbxml-import" {
                let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
                let path = a["path"].as_str().ok_or("no file")?;
                let model = crate::read(&document::read_file(path)?)?;
                document::run("energyimport", &serde_json::json!({ "model": model }).to_string());
                return Ok("gbXML".into());
            }
            if id != "gbxml-export" {
                return Err(format!("unknown command {id}"));
            }
            let q = |w: &str, a: &str| document::query(w, a);
            let bytes = crate::export(&q)?;
            document::save_file("model.xml", &bytes);
            Ok("gbXML".into())
        }
        fn preview(_id: String, _args: String) -> String {
            String::new()
        }
    }
    export!(Gbxml);
}

use bimopen_geom::{V2, V3};
use serde_json::{Value, json};
use std::fmt::Write;

/// The plugin's command and format.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "gbXML" },
        "formats": [{ "name": "gbXML", "extensions": ["xml", "gbxml"], "import": "gbxml-import", "export": "gbxml-export" }],
        "commands": [
            { "id": "gbxml-export", "label": "gbXML…", "place": "export", "tip": "The energy model, or the rooms, as gbXML for energy analysis" },
            { "id": "gbxml-import", "label": "gbXML import", "place": "none", "tip": "" }
        ]
    })
    .to_string()
}

fn length_factor(unit: &str) -> f64 {
    match unit {
        "Feet" => 0.3048,
        "Inches" => 0.0254,
        "Millimeters" => 0.001,
        "Centimeters" => 0.01,
        "Kilometers" => 1000.0,
        "Miles" => 1609.344,
        "Yards" => 0.9144,
        _ => 1.0,
    }
}

fn power_factor(unit: &str) -> f64 {
    match unit {
        "KiloWatt" | "Kilowatt" => 1000.0,
        "BtuPerHour" => 0.29307107,
        "KBtuPerHour" => 293.07107,
        "Ton" | "TonsRefrigeration" => 3516.8528,
        _ => 1.0,
    }
}

fn child<'a, 'b>(n: roxmltree::Node<'a, 'b>, name: &str) -> Option<roxmltree::Node<'a, 'b>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name)
}

fn text_f64(n: Option<roxmltree::Node>) -> Option<f64> {
    n.and_then(|n| n.text()).and_then(|t| t.trim().parse().ok())
}

/// Reads a gbXML file into the model the host's `energyimport` takes: `spaces` (id, name,
/// area m², volume m³, loads W) and `surfaces` (`type`, `spaces`, `pts` in metres).
pub fn read(bytes: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if root.tag_name().name() != "gbXML" {
        return Err("gbXML".into());
    }
    let lf = length_factor(root.attribute("lengthUnit").unwrap_or("Meters"));
    let af = match root.attribute("areaUnit").unwrap_or("SquareMeters") {
        "SquareFeet" => 0.09290304,
        "SquareInches" => 0.00064516,
        "SquareMillimeters" => 1e-6,
        "SquareCentimeters" => 1e-4,
        _ => 1.0,
    };
    let vf = match root.attribute("volumeUnit").unwrap_or("CubicMeters") {
        "CubicFeet" => 0.028316846592,
        "CubicInches" => 1.6387064e-5,
        "CubicMillimeters" => 1e-9,
        "CubicCentimeters" => 1e-6,
        _ => 1.0,
    };
    let (mut spaces, mut surfaces) = (vec![], vec![]);
    for n in root.descendants().filter(|n| n.is_element()) {
        match n.tag_name().name() {
            "Space" => {
                let mut loads: Option<(f64, f64)> = None;
                for r in n.children().filter(|c| c.is_element() && c.tag_name().name() == "Results") {
                    let ty = r.attribute("resultsType").unwrap_or("").to_lowercase();
                    let pf = power_factor(r.attribute("unit").unwrap_or("Watt"));
                    let Some(v) = text_f64(child(r, "Value")) else { continue };
                    let l = loads.get_or_insert((0.0, 0.0));
                    if ty.contains("heat") {
                        l.0 = v * pf;
                    } else if ty.contains("cool") {
                        l.1 = v * pf;
                    }
                }
                spaces.push(json!({
                    "id": n.attribute("id").unwrap_or(""),
                    "name": child(n, "Name").and_then(|c| c.text()).unwrap_or("").trim(),
                    "area": text_f64(child(n, "Area")).map(|a| a * af),
                    "volume": text_f64(child(n, "Volume")).map(|v| v * vf),
                    "loads": loads.map(|(h, c)| json!({ "heating": h, "cooling": c })),
                }));
            }
            "Surface" => {
                let Some(kind) = n.attribute("surfaceType") else { continue };
                let ids: Vec<&str> =
                    n.children().filter(|c| c.is_element() && c.tag_name().name() == "AdjacentSpaceId").filter_map(|c| c.attribute("spaceIdRef")).collect();
                let pts: Vec<[f64; 3]> = child(n, "PlanarGeometry")
                    .and_then(|g| child(g, "PolyLoop"))
                    .map(|l| {
                        l.children()
                            .filter(|c| c.is_element() && c.tag_name().name() == "CartesianPoint")
                            .filter_map(|p| {
                                let c: Vec<f64> =
                                    p.children().filter(|c| c.is_element() && c.tag_name().name() == "Coordinate").filter_map(|c| text_f64(Some(c))).collect();
                                (c.len() >= 3).then(|| [c[0] * lf, c[1] * lf, c[2] * lf])
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if pts.len() >= 3 {
                    surfaces.push(json!({ "type": kind, "spaces": ids, "pts": pts }));
                }
            }
            _ => {}
        }
    }
    Ok(json!({ "spaces": spaces, "surfaces": surfaces }))
}

/// A host query: what, arguments → JSON.
pub type Query<'a> = &'a dyn Fn(&str, &str) -> Result<String, String>;

fn ask(q: Query, what: &str, args: Value) -> Result<Value, String> {
    serde_json::from_str(&q(what, &args.to_string())?).map_err(|e| e.to_string())
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn poly(s: &mut String, pts: &[V3]) {
    s.push_str("<PolyLoop>");
    for p in pts {
        let _ = write!(
            s,
            "<CartesianPoint><Coordinate>{:.4}</Coordinate><Coordinate>{:.4}</Coordinate><Coordinate>{:.4}</Coordinate></CartesianPoint>",
            p.x, p.y, p.z
        );
    }
    s.push_str("</PolyLoop>");
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn v2s(v: &Value) -> Vec<V2> {
    v.as_array().into_iter().flatten().map(|p| V2::new(f(&p[0]), f(&p[1]))).collect()
}

fn v3s(v: &Value) -> Vec<V3> {
    v.as_array().into_iter().flatten().map(|p| V3::new(f(&p[0]), f(&p[1]), f(&p[2]))).collect()
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gbXML xmlns=\"http://www.gbxml.org/schema\" version=\"0.37\" temperatureUnit=\"C\" lengthUnit=\"Meters\" areaUnit=\"SquareMeters\" volumeUnit=\"CubicMeters\" useSIUnitsForResults=\"true\">\n";

/// The project as gbXML, read through the host's queries.
pub fn export(q: Query) -> Result<Vec<u8>, String> {
    let info = ask(q, "info", json!({}))?;
    let name = info["name"].as_str().unwrap_or("").trim().to_string();
    let name = if name.is_empty() { "BIMopen".to_string() } else { name };
    let levels = ask(q, "levels", json!({}))?;
    let model = ask(q, "data", json!({ "what": "energy_model" }))?;
    let mut s = String::from(HEAD);
    let storeys = |s: &mut String| {
        for l in levels.as_array().into_iter().flatten() {
            let _ = writeln!(
                s,
                "<BuildingStorey id=\"st-{}\"><Name>{}</Name><Level>{:.4}</Level></BuildingStorey>",
                l["id"],
                esc(l["name"].as_str().unwrap_or("")),
                f(&l["elevation"])
            );
        }
    };
    if let Some(m) = model.as_array().and_then(|a| a.first()).filter(|m| m["spaces"].as_array().is_some_and(|a| !a.is_empty())) {
        energy(&mut s, m, &name, storeys);
    } else {
        rooms(q, &mut s, &levels, &name, storeys)?;
    }
    Ok(s.into_bytes())
}

/// The energy model: a Space per analytical space with its shell, a Surface per surface with the
/// openings lying in its plane.
fn energy(s: &mut String, m: &Value, name: &str, storeys: impl Fn(&mut String)) {
    let spaces = m["spaces"].as_array().cloned().unwrap_or_default();
    let all = m["surfaces"].as_array().cloned().unwrap_or_default();
    let total: f64 = spaces.iter().map(|sp| f(&sp["area"])).sum();
    let _ = writeln!(s, "<Campus id=\"campus\"><Name>{}</Name><Location><Name>{}</Name></Location>", esc(name), esc(name));
    let _ = writeln!(s, "<Building id=\"building\" buildingType=\"Unknown\"><Name>{}</Name><Area>{total:.3}</Area>", esc(name));
    storeys(s);
    for sp in &spaces {
        let _ = write!(
            s,
            "<Space id=\"sp-{}\" buildingStoreyIdRef=\"st-{}\" conditionType=\"{}\"><Name>{}</Name><Area>{:.3}</Area><Volume>{:.3}</Volume><PlanarGeometry>",
            sp["id"],
            sp["level"],
            if sp["conditioned"].as_bool() == Some(true) { "HeatedAndCooled" } else { "Unconditioned" },
            esc(sp["name"].as_str().unwrap_or("")),
            f(&sp["area"]),
            f(&sp["volume"])
        );
        let z0 = f(&sp["z0"]);
        poly(s, &v2s(&sp["outline"]).iter().map(|p| V3::new(p.x, p.y, z0)).collect::<Vec<_>>());
        let _ = write!(s, "</PlanarGeometry><ShellGeometry id=\"sh-{}\"><ClosedShell>", sp["id"]);
        for fc in all.iter().filter(|fc| fc["space"] == sp["id"] && fc["opening"].as_bool() != Some(true)) {
            poly(s, &v3s(&fc["pts"]));
        }
        s.push_str("</ClosedShell></ShellGeometry></Space>\n");
    }
    s.push_str("</Building>\n");
    // Newell's normal of a surface (zero when degenerate).
    let normal = |pts: &[V3]| -> V3 {
        let n = pts.len();
        let mut s = V3::new(0.0, 0.0, 0.0);
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            s = s + V3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
        }
        let l = (s.x * s.x + s.y * s.y + s.z * s.z).sqrt();
        if l < 1e-12 { V3::new(0.0, 0.0, 0.0) } else { s * (1.0 / l) }
    };
    for fc in all.iter().filter(|fc| fc["opening"].as_bool() != Some(true)) {
        let pts = v3s(&fc["pts"]);
        let _ = write!(s, "<Surface id=\"su-{}\" surfaceType=\"{}\">", fc["id"], fc["type"].as_str().unwrap_or(""));
        for sp in [&fc["space"], &fc["adjacent"]].into_iter().filter(|v| !v.is_null()) {
            let _ = write!(s, "<AdjacentSpaceId spaceIdRef=\"sp-{sp}\"/>");
        }
        s.push_str("<PlanarGeometry>");
        poly(s, &pts);
        s.push_str("</PlanarGeometry>");
        let n = normal(&pts);
        let o0 = pts.first().copied().unwrap_or(V3::new(0.0, 0.0, 0.0));
        for o in all.iter().filter(|o| o["opening"].as_bool() == Some(true) && o["space"] == fc["space"]) {
            let op = v3s(&o["pts"]);
            if n.len() > 1e-9 && op.iter().all(|p| (*p - o0).dot(n).abs() < 0.05) {
                let _ = write!(s, "<Opening id=\"op-{}\" openingType=\"OperableWindow\"><PlanarGeometry>", o["id"]);
                poly(s, &op);
                s.push_str("</PlanarGeometry></Opening>");
            }
        }
        s.push_str("</Surface>\n");
    }
    s.push_str("</Campus>\n<DocumentHistory><ProgramInfo id=\"bimopen\"><ProductName>BIMopen</ProductName></ProgramInfo></DocumentHistory>\n</gbXML>\n");
}

fn key(a: V2) -> (i64, i64) {
    ((a.x * 1000.0).round() as i64, (a.y * 1000.0).round() as i64)
}

/// A surface: type, the spaces it bounds and its corners.
struct Surface {
    kind: &'static str,
    spaces: Vec<String>,
    pts: Vec<V3>,
}

/// No energy model: rooms as spaces (zones by department), their boundaries as surfaces typed by
/// what lies on each side.
fn rooms(q: Query, s: &mut String, levels: &Value, name: &str, storeys: impl Fn(&mut String)) -> Result<(), String> {
    let rooms: Vec<Value> =
        ask(q, "data", json!({ "what": "room_volumes" }))?.as_array().and_then(|a| a.first()).and_then(Value::as_array).cloned().unwrap_or_default();
    let lowest = levels.as_array().and_then(|a| a.first()).map(|l| l["id"].clone());
    let sid = |r: &Value| format!("sp-{}", r["id"]);
    let mut walls: Vec<Surface> = Vec::new();
    /// An edge of a room in plan (mm) and its bottom height (mm).
    type EdgeKey = ((i64, i64), (i64, i64), i64);
    let mut edge_at: std::collections::HashMap<EdgeKey, usize> = std::collections::HashMap::new();
    let mut surfaces: Vec<Surface> = Vec::new();
    for r in &rooms {
        let (z0, z1) = (f(&r["z0"]), f(&r["z1"]));
        let outer = v2s(&r["outer"]);
        let holes: Vec<Vec<V2>> = r["holes"].as_array().into_iter().flatten().map(v2s).collect();
        for lp in std::iter::once(&outer).chain(&holes) {
            let n = lp.len();
            for i in 0..n {
                let (a, b) = (lp[i], lp[(i + 1) % n]);
                if a.dist(b) < 1e-6 {
                    continue;
                }
                let z = (z0 * 1000.0).round() as i64;
                if let Some(&w) = edge_at.get(&(key(b), key(a), z)) {
                    walls[w].kind = "InteriorWall";
                    walls[w].spaces.push(sid(r));
                    continue;
                }
                edge_at.insert((key(a), key(b), z), walls.len());
                walls.push(Surface {
                    kind: "ExteriorWall",
                    spaces: vec![sid(r)],
                    pts: vec![V3::new(a.x, a.y, z0), V3::new(b.x, b.y, z0), V3::new(b.x, b.y, z1), V3::new(a.x, a.y, z1)],
                });
            }
        }
        let above = rooms.iter().any(|o| o["id"] != r["id"] && f(&o["z0"]) >= z1 - 0.01 && f(&o["z0"]) <= z1 + 1.0);
        let floor: Vec<V3> = outer.iter().rev().map(|p| V3::new(p.x, p.y, z0)).collect();
        let top: Vec<V3> = outer.iter().map(|p| V3::new(p.x, p.y, z1)).collect();
        let on_grade = Some(&r["level"]) == lowest.as_ref();
        surfaces.push(Surface { kind: if on_grade { "SlabOnGrade" } else { "InteriorFloor" }, spaces: vec![sid(r)], pts: floor });
        surfaces.push(Surface { kind: if above { "Ceiling" } else { "Roof" }, spaces: vec![sid(r)], pts: top });
    }
    // A wall bounding one room takes its type's «Function»: underground or interior.
    for w in walls.iter_mut().filter(|w| w.spaces.len() == 1) {
        let mid = ((w.pts[0] + w.pts[1]) * 0.5).xy();
        let fun = ask(q, "data", json!({ "what": "wall_function", "point": [mid.x, mid.y], "max": 0.4 }))?;
        match fun.as_array().and_then(|a| a.first()).and_then(Value::as_str) {
            Some("Foundation" | "Retaining") => w.kind = "UndergroundWall",
            Some("Interior" | "Core") => w.kind = "InteriorWall",
            _ => {}
        }
    }
    surfaces.extend(walls);
    let total: f64 = rooms.iter().map(|r| f(&r["area"])).sum();
    let _ = writeln!(s, "<Campus id=\"campus\"><Name>{}</Name><Location><Name>{}</Name></Location>", esc(name), esc(name));
    let _ = writeln!(s, "<Building id=\"building\" buildingType=\"Unknown\"><Name>{}</Name><Area>{total:.3}</Area>", esc(name));
    storeys(s);
    let mut zones: Vec<String> = Vec::new();
    for r in &rooms {
        let dept = r["department"].as_str().unwrap_or("").to_string();
        let zone = (!dept.trim().is_empty()).then(|| {
            if !zones.contains(&dept) {
                zones.push(dept.clone());
            }
            format!(" zoneIdRef=\"zn-{}\"", zones.iter().position(|z| *z == dept).unwrap_or(0))
        });
        let _ = write!(
            s,
            "<Space id=\"{}\" buildingStoreyIdRef=\"st-{}\"{}><Name>{}</Name><Number>{}</Number><Area>{:.3}</Area><Volume>{:.3}</Volume><PlanarGeometry>",
            sid(r),
            r["level"],
            zone.unwrap_or_default(),
            esc(r["name"].as_str().unwrap_or("")),
            esc(r["number"].as_str().unwrap_or("")),
            f(&r["area"]),
            f(&r["volume"])
        );
        let z0 = f(&r["z0"]);
        poly(s, &v2s(&r["outer"]).iter().map(|p| V3::new(p.x, p.y, z0)).collect::<Vec<_>>());
        s.push_str("</PlanarGeometry><ShellGeometry id=\"sh-");
        let _ = write!(s, "{}\"><ClosedShell>", r["id"]);
        for fc in surfaces.iter().filter(|fc| fc.spaces.contains(&sid(r))) {
            poly(s, &fc.pts);
        }
        s.push_str("</ClosedShell></ShellGeometry></Space>\n");
    }
    s.push_str("</Building>\n");
    for (i, fc) in surfaces.iter().enumerate() {
        let _ = write!(s, "<Surface id=\"su-{}\" surfaceType=\"{}\">", i + 1, fc.kind);
        for sp in &fc.spaces {
            let _ = write!(s, "<AdjacentSpaceId spaceIdRef=\"{sp}\"/>");
        }
        s.push_str("<PlanarGeometry>");
        poly(s, &fc.pts);
        s.push_str("</PlanarGeometry></Surface>\n");
    }
    s.push_str("</Campus>\n");
    for (i, z) in zones.iter().enumerate() {
        let _ = writeln!(s, "<Zone id=\"zn-{i}\"><Name>{}</Name></Zone>", esc(z));
    }
    s.push_str("<DocumentHistory><CreatedBy programId=\"bimopen\" date=\"2026-01-01T00:00:00\"/><ProgramInfo id=\"bimopen\"><ProductName>BIMopen</ProductName></ProgramInfo></DocumentHistory>\n</gbXML>\n");
    Ok(())
}
