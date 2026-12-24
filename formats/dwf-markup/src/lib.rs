// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Import DWF markup»: the markups drawn on a DWFx the application exported (canvases named
//! `Markup…`) come back as text notes and revision clouds on their sheets and views; «Save DWF
//! markup» writes them, as edited in the project, back into a copy of the file.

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
                let pts: Vec<[f64; 2]> = n.as_chunks::<2>().0.iter().map(|c| at(c[0], c[1])).collect();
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

/// A markup of the project to write back: a note or a cloud in a view (model or paper metres).
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A text note: its view, where it is and its text.
    Note { view: u64, at: [f64; 2], text: String },
    /// A revision cloud: its view and its outline.
    Cloud { view: u64, points: Vec<[f64; 2]> },
}

/// The mark an element's data stands for (a text note or a revision cloud in a view).
pub fn mark_of(e: &Value) -> Option<Mark> {
    fn find<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a serde_json::Map<String, Value>> {
        match v {
            Value::Object(m) if keys.iter().all(|k| m.contains_key(*k)) => Some(m),
            Value::Object(m) => m.values().find_map(|x| find(x, keys)),
            Value::Array(a) => a.iter().find_map(|x| find(x, keys)),
            _ => None,
        }
    }
    let xy = |v: &Value| Some([v.get("x")?.as_f64()?, v.get("y")?.as_f64()?]);
    if let Some(m) = find(e, &["loops", "view", "revision"]) {
        let points: Vec<[f64; 2]> = m["loops"].as_array()?.first()?.as_array()?.iter().filter_map(xy).collect();
        return Some(Mark::Cloud { view: m["view"].as_u64()?, points });
    }
    // A note: its own view, else its level's plan (a plan has its level's id); its text plain or
    // as rich text.
    let m = find(e, &["at", "element"]).filter(|m| m["element"] == "TextNote")?;
    let view = m.get("view").and_then(Value::as_u64).or_else(|| m.get("level")?.as_u64())?;
    let text = match m.get("text").and_then(Value::as_str) {
        Some(t) => t.to_string(),
        None => rtf_plain(m.get("rtf")?.as_str()?),
    };
    Some(Mark::Note { view, at: xy(&m["at"])?, text })
}

/// The plain text of rich text: control words and groups' braces dropped, paragraphs as new lines.
pub fn rtf_plain(rtf: &str) -> String {
    let mut out = String::new();
    let mut it = rtf.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' | '}' => {}
            '\\' => match it.peek() {
                Some('\\' | '{' | '}') => out.push(it.next().unwrap_or_default()),
                _ => {
                    let mut word = String::new();
                    while let Some(c) = it.peek().copied().filter(|c| c.is_ascii_alphanumeric() || *c == '-') {
                        word.push(c);
                        it.next();
                    }
                    if it.peek() == Some(&' ') {
                        it.next();
                    }
                    if word == "par" || word == "line" {
                        out.push('\n');
                    }
                }
            },
            c => out.push(c),
        }
    }
    out.trim_end_matches('\n').trim().to_string()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// DWFx `bytes` with each page's markups replaced by `marks` of its view: the round trip of the
/// markups edited in the project.
pub fn write_back(bytes: &[u8], marks: &[Mark]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let mut b = Vec::new();
        f.read_to_end(&mut b).map_err(|e| e.to_string())?;
        files.push((f.name().to_string(), b));
    }
    let views = files.iter().find(|f| f.0 == "Documents/1/Views.xml").map(|f| String::from_utf8_lossy(&f.1).into_owned()).ok_or("not a DWFx exported by the application")?;
    for v in tags(&views, "View") {
        let (Some(page), Some(id), Some(k), Some(x0), Some(y1)) = (attr(v, "page"), num(v, "id"), num(v, "k"), num(v, "x0"), num(v, "y1")) else { continue };
        let name = format!("Documents/1/Pages/{page}.fpage");
        let Some(f) = files.iter_mut().find(|f| f.0 == name) else { continue };
        let px = |p: [f64; 2]| ((p[0] - x0) * k, (y1 - p[1]) * k);
        let mut canvas = String::from("<Canvas Name=\"Markup1\">");
        for m in marks {
            match m {
                Mark::Note { view, at, text } if *view == id as u64 => {
                    let (x, y) = px(*at);
                    canvas += &format!("<Glyphs OriginX=\"{x}\" OriginY=\"{y}\" UnicodeString=\"{}\" />", escape(text));
                }
                Mark::Cloud { view, points } if *view == id as u64 && points.len() >= 2 => {
                    let d: Vec<String> = points.iter().map(|p| px(*p)).map(|(x, y)| format!("{x},{y}")).collect();
                    canvas += &format!("<Path Data=\"M {} Z\" />", d.join(" L "));
                }
                _ => {}
            }
        }
        canvas += "</Canvas>";
        // The page without its old markup canvases, the new one before its end.
        let mut page_xml = String::from_utf8_lossy(&f.1).into_owned();
        while let Some(i) = page_xml.to_ascii_lowercase().find("<canvas name=\"markup") {
            let end = page_xml[i..].find("</Canvas>").map(|e| i + e + "</Canvas>".len()).unwrap_or(page_xml.len());
            page_xml.replace_range(i..end, "");
        }
        let at = page_xml.rfind("</FixedPage>").unwrap_or(page_xml.len());
        page_xml.insert_str(at, &canvas);
        f.1 = page_xml.into_bytes();
    }
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o: zip::write::SimpleFileOptions = Default::default();
    for (name, b) in files {
        out.start_file(name, o).map_err(|e| e.to_string())?;
        out.write_all(&b).map_err(|e| e.to_string())?;
    }
    Ok(out.finish().map_err(|e| e.to_string())?.into_inner())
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
            r#"{"panel":{"label":"Markup DWF"},"commands":[{"id":"dwfmarkup","place":"ribbon:Collega e importa","label":"Import DWF markup","tip":"The comments and clouds drawn on an exported DWFx, back on their sheets and views","ok":"OK",
                "dialog":[{"key":"file","label":"DWFx file","kind":"file"}]},
                {"id":"dwfmarkupsave","place":"ribbon:Collega e importa","label":"Save DWF markup","tip":"The comments and clouds of the views, edited in the project, written back into a copy of the DWFx","ok":"OK",
                "dialog":[{"key":"file","label":"DWFx file","kind":"file"}]}]}"#
                .into()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
            let tr = |t: &str| -> String {
                document::query("tr", &serde_json::json!({ "text": t }).to_string()).ok().and_then(|v| serde_json::from_str::<String>(&v).ok()).unwrap_or_else(|| t.to_owned())
            };
            let path = a["file"].as_str().filter(|s| !s.trim().is_empty()).ok_or_else(|| tr("Choose the DWFx file"))?;
            let bytes = document::fetch(path)?;
            if id == "dwfmarkupsave" {
                // The notes and clouds of the project, back in a copy of the file.
                let all: Value = serde_json::from_str(&document::query("elements", "{}")?).unwrap_or(Value::Null);
                let marks: Vec<super::Mark> = all
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| matches!(e["category"].as_str(), Some("TextNote") | Some("RevisionCloud")))
                    .filter_map(|e| document::query("element", &serde_json::json!({ "id": e["id"] }).to_string()).ok())
                    .filter_map(|j| super::mark_of(&serde_json::from_str(&j).ok()?))
                    .collect();
                let out = super::write_back(&bytes, &marks)?;
                let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("markup.dwfx").to_string();
                document::save_file(&name, &out);
                return Ok(tr("{n} markups saved").replace("{n}", &marks.len().to_string()));
            }
            if id != "dwfmarkup" {
                return Err(format!("unknown command {id}"));
            }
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
