// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Import DWF markup»: the markups drawn on a DWFx the application exported (canvases named
//! `Markup…`) come back as text notes and revision clouds on their sheets and views.

use serde_json::{Value, json};
use std::io::Read;

/// An attribute's value in an XML tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    Some(&tag[i..i + tag[i..].find('"')?])
}

fn num(tag: &str, name: &str) -> Option<f64> {
    attr(tag, name)?.parse().ok()
}

/// The tags named `name` in `xml`, each up to its `>`.
fn tags<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name} ");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let t = &rest[i..];
        let end = t.find('>').unwrap_or(t.len());
        out.push(&t[..end]);
        rest = &t[end..];
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The commands that bring back the markups of DWFx `bytes`: `text` and `revisioncloud`, each
/// in the view or sheet its page shows.
pub fn commands(bytes: &[u8]) -> Result<Vec<(String, Value)>, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut read = |name: &str| -> Option<String> {
        let mut s = String::new();
        zip.by_name(name).ok()?.read_to_string(&mut s).ok()?;
        Some(s)
    };
    let views = read("Documents/1/Views.xml").ok_or("not a DWFx exported by the application")?;
    let mut out = Vec::new();
    for v in tags(&views, "View") {
        let (Some(page), Some(id), Some(k), Some(x0), Some(y1)) = (attr(v, "page"), num(v, "id"), num(v, "k"), num(v, "x0"), num(v, "y1")) else { continue };
        let Some(fpage) = read(&format!("Documents/1/Pages/{page}.fpage")) else { continue };
        let at = |px: f64, py: f64| [px / k + x0, y1 - py / k];
        // Each markup canvas: up to its end.
        let lower = fpage.to_ascii_lowercase();
        let mut from = 0;
        while let Some(i) = lower[from..].find("<canvas name=\"markup").map(|i| i + from) {
            let end = lower[i..].find("</canvas>").map(|e| e + i).unwrap_or(fpage.len());
            let body = &fpage[i..end];
            for g in tags(body, "Glyphs") {
                let (Some(text), Some(x), Some(y)) = (attr(g, "UnicodeString"), num(g, "OriginX"), num(g, "OriginY")) else { continue };
                out.push(("text".to_string(), json!({ "view": id as u64, "at": at(x, y), "text": unescape(text) })));
            }
            for p in tags(body, "Path") {
                let Some(d) = attr(p, "Data") else { continue };
                let n: Vec<f64> = d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|t| t.parse().ok()).collect();
                let pts: Vec<[f64; 2]> = n.chunks_exact(2).map(|c| at(c[0], c[1])).collect();
                if pts.len() < 2 {
                    continue;
                }
                let lo = pts.iter().fold([f64::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
                let hi = pts.iter().fold([f64::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
                out.push(("revisioncloud".to_string(), json!({ "view": id as u64, "points": [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]] })));
            }
            from = end.max(i + 1);
        }
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;
    use serde_json::Value;

    struct Markup;

    impl Guest for Markup {
        fn manifest() -> String {
            r#"{"panel":{"label":"DWF markup"},"commands":[{"id":"dwfmarkup","place":"ribbon:Collega e importa","label":"Import DWF markup","tip":"The comments and clouds drawn on an exported DWFx, back on their sheets and views","ok":"OK",
                "dialog":[{"key":"file","label":"DWFx file","kind":"file"}]}]}"#
                .into()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "dwfmarkup" {
                return Err(format!("unknown command {id}"));
            }
            let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
            let tr = |t: &str| -> String {
                document::query("tr", &serde_json::json!({ "text": t }).to_string()).ok().and_then(|v| serde_json::from_str::<String>(&v).ok()).unwrap_or_else(|| t.to_owned())
            };
            let path = a["file"].as_str().filter(|s| !s.trim().is_empty()).ok_or_else(|| tr("Choose the DWFx file"))?;
            let bytes = document::fetch(path)?;
            let cmds = super::commands(&bytes)?;
            if cmds.is_empty() {
                return Err(tr("The file has no markups"));
            }
            let n = cmds.len();
            for (c, args) in cmds {
                document::run(&c, &args.to_string());
            }
            Ok(tr("{n} markups imported").replace("{n}", &n.to_string()))
        }
        fn preview(_id: String, _args: String) -> String {
            String::new()
        }
    }

    export!(Markup);
}
