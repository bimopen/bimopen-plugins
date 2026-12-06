// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Alignment from civil data»: the horizontal alignments of a LandXML file as chains of model
//! lines, placed from the first alignment's start (or the file's own coordinates).

use serde_json::{Value, json};

/// One alignment: its name and its plan points (x east, y north, m).
#[derive(Debug, PartialEq)]
pub struct Alignment {
    pub name: String,
    pub points: Vec<[f64; 2]>,
    /// The vertical profile's (station, elevation) points.
    pub profile: Vec<[f64; 2]>,
}

/// "N E [Z]" as (x east, y north).
fn ne(s: &str) -> Option<[f64; 2]> {
    let v: Vec<f64> = s.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    (v.len() >= 2).then(|| [v[1], v[0]])
}

/// An arc from `a` to `b` around `c`, `cw` clockwise, in steps of at most 5°.
fn arc(a: [f64; 2], c: [f64; 2], b: [f64; 2], cw: bool) -> Vec<[f64; 2]> {
    let r = (a[0] - c[0]).hypot(a[1] - c[1]);
    let (t0, t1) = ((a[1] - c[1]).atan2(a[0] - c[0]), (b[1] - c[1]).atan2(b[0] - c[0]));
    let tau = std::f64::consts::TAU;
    let mut d = t1 - t0;
    if cw {
        d = -((-d).rem_euclid(tau));
    } else {
        d = d.rem_euclid(tau);
    }
    let n = ((d.abs() / 5f64.to_radians()).ceil() as usize).max(1);
    (1..=n).map(|i| {
        let t = t0 + d * i as f64 / n as f64;
        [c[0] + r * t.cos(), c[1] + r * t.sin()]
    }).collect()
}

/// A spiral from `a` through its tangents' meeting point `pi` to `b`: a quadratic curve.
fn spiral(a: [f64; 2], pi: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
    (1..=8).map(|i| {
        let t = i as f64 / 8.0;
        let u = 1.0 - t;
        [u * u * a[0] + 2.0 * u * t * pi[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * pi[1] + t * t * b[1]]
    }).collect()
}

/// The alignments of a LandXML document.
pub fn alignments(xml: &str) -> Result<Vec<Alignment>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    let text = |n: roxmltree::Node, tag: &str| n.children().find(|c| c.tag_name().name() == tag).and_then(|c| c.text()).and_then(ne);
    let mut out = Vec::new();
    for al in doc.descendants().filter(|n| n.tag_name().name() == "Alignment") {
        let mut pts: Vec<[f64; 2]> = Vec::new();
        for g in al.descendants().filter(|n| n.tag_name().name() == "CoordGeom").flat_map(|n| n.children().filter(|c| c.is_element())) {
            let (Some(a), Some(b)) = (text(g, "Start"), text(g, "End")) else { continue };
            if pts.is_empty() {
                pts.push(a);
            }
            match g.tag_name().name() {
                "Curve" => match text(g, "Center") {
                    Some(c) => pts.extend(arc(a, c, b, g.attribute("rot") == Some("cw"))),
                    None => pts.push(b),
                },
                "Spiral" => match text(g, "PI") {
                    Some(pi) => pts.extend(spiral(a, pi, b)),
                    None => pts.push(b),
                },
                _ => pts.push(b),
            }
        }
        let profile = al
            .descendants()
            .filter(|n| matches!(n.tag_name().name(), "PVI" | "ParaCurve" | "CircCurve"))
            .filter_map(|n| n.text())
            .filter_map(|s| {
                let v: Vec<f64> = s.split_whitespace().filter_map(|t| t.parse().ok()).collect();
                (v.len() >= 2).then(|| [v[0], v[1]])
            })
            .collect();
        if pts.len() >= 2 {
            out.push(Alignment { name: al.attribute("name").unwrap_or("").to_owned(), points: pts, profile });
        }
    }
    Ok(out)
}

/// The commands that draw `als`, moved by `-origin`: one model line chain each.
pub fn commands(als: &[Alignment], origin: [f64; 2]) -> Vec<(String, Value)> {
    als.iter()
        .map(|a| {
            let pts: Vec<[f64; 2]> = a.points.iter().map(|p| [p[0] - origin[0], p[1] - origin[1]]).collect();
            ("modelline".to_owned(), json!({ "points": pts }))
        })
        .collect()
}

/// A chain's length in plan (m).
pub fn length(pts: &[[f64; 2]]) -> f64 {
    pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;
    use serde_json::Value;

    struct Alignment;

    impl Guest for Alignment {
        fn manifest() -> String {
            r#"{"commands":[{"id":"alignment","place":"item-after:pad","label":"Alignment from civil data","tip":"The horizontal alignments of a LandXML file as model lines","ok":"OK",
                "dialog":[{"key":"source","label":"LandXML file","kind":"text","default":"","placeholder":"A .xml file or a URL"},{"key":"original","label":"Keep the file's coordinates","kind":"bool","default":false}]}]}"#
                .into()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "alignment" {
                return Err(format!("unknown command {id}"));
            }
            let tr = |t: &str| -> String {
                document::query("tr", &serde_json::json!({ "text": t }).to_string()).ok().and_then(|v| serde_json::from_str::<String>(&v).ok()).unwrap_or_else(|| t.to_owned())
            };
            let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
            let src = a["source"].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| tr("Choose a LandXML file"))?;
            let bytes = document::fetch(src)?;
            let als = super::alignments(&String::from_utf8_lossy(&bytes))?;
            if als.is_empty() {
                return Err(tr("The file has no alignments"));
            }
            let origin = if a["original"].as_bool() == Some(true) { [0.0, 0.0] } else { als[0].points[0] };
            for (c, args) in super::commands(&als, origin) {
                document::run(&c, &args.to_string());
            }
            let total: f64 = als.iter().map(|a| super::length(&a.points)).sum();
            Ok(tr("{n} alignments, {m} m").replace("{n}", &als.len().to_string()).replace("{m}", &format!("{total:.1}")))
        }
        fn preview(_id: String, _args: String) -> String {
            "LandXML".into()
        }
    }

    export!(Alignment);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_recorded_file_gives_its_alignment_with_line_curve_and_spiral() {
        let a = super::alignments(include_str!("../tests/sample.xml")).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].name, "Asse 1");
        assert_eq!(a[0].points[0], [2000.0, 1000.0], "north/east read as y/x");
        let len = super::length(&a[0].points);
        assert!((len - 135.7).abs() < 4.0, "{len}");
        assert_eq!(a[0].profile.len(), 2);
        let c = super::commands(&a, a[0].points[0]);
        assert_eq!(c[0].1["points"][0], serde_json::json!([0.0, 0.0]));
    }
}
