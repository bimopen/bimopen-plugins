// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Component library» as an external command plugin, a port of the approved library page:
//! sources, search, sort, category and author lists, cards, types, plan symbol, 3D preview, load.

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct Library;

    fn catalog() -> Result<&'static (String, Vec<crate::Entry>), String> {
        static C: std::sync::OnceLock<(String, Vec<crate::Entry>)> = std::sync::OnceLock::new();
        if let Some(c) = C.get() {
            return Ok(c);
        }
        let src = crate::sources().into_iter().find(|s| document::fetch(&crate::join(s, "catalog.json")).is_ok()).unwrap_or_else(|| crate::CATALOG_URL.into());
        let bytes = document::fetch(&crate::join(&src, "catalog.json"))?;
        let entries = crate::parse_catalog(&String::from_utf8_lossy(&bytes))?;
        Ok(C.get_or_init(|| (src, entries)))
    }

    fn state() -> crate::Host {
        crate::Host { kept: document::kept_files(), loaded: crate::LOADED.lock().map(|l| l.clone()).unwrap_or_default() }
    }

    impl Guest for Library {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "component-library" {
                return Err(format!("unknown command {id}"));
            }
            let (src, entries) = catalog()?;
            let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
            let (e, ty) = crate::selected(entries, &a, &state()).ok_or("no component chosen")?;
            let file = crate::file_of(e, a["_lang"].as_str().unwrap_or("en"));
            let bytes = document::fetch(&crate::join(src, file))?;
            let path = document::keep_file(file.rsplit('/').next().unwrap_or(file), &bytes)?;
            let mut l = serde_json::json!({ "file": path });
            if let Some(t) = ty {
                l["types"] = serde_json::json!([t.name]);
            }
            if a["existing"] == "values" {
                l["overwrite_values"] = serde_json::json!(true);
            }
            document::run("loadcomponent", &l.to_string());
            if let Ok(mut s) = crate::LOADED.lock() {
                s.push(e.id.clone());
            }
            Ok(format!("«{} : {}» loaded", e.family, ty.map(|t| t.name.as_str()).unwrap_or("")))
        }
        fn preview(_id: String, args: String) -> String {
            match catalog() {
                Ok((src, entries)) => crate::preview(src, entries, &args, &state()),
                Err(e) => e,
            }
        }
    }
    export!(Library);
}

use serde_json::{Value, json};

/// The catalogue's address.
pub const CATALOG_URL: &str = "https://bimopen.it/";

/// Components loaded into the project in this session.
pub static LOADED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// Folders added with "Add folder…".
pub static FOLDERS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Where the catalogue is looked for, in order: `BIMOPEN_CATALOG`, then the site.
pub fn sources() -> Vec<String> {
    std::env::var("BIMOPEN_CATALOG").into_iter().chain([CATALOG_URL.to_owned()]).collect()
}

/// `rel` under `base` (a folder or a URL).
pub fn join(base: &str, rel: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), rel.trim_start_matches('/'))
}

/// A type row of a catalogue component.
#[derive(Clone, Debug, Default)]
#[allow(missing_docs, reason = "field names say it")]
pub struct TypeRow {
    pub name: String,
    pub w: Option<f64>,
    pub d: Option<f64>,
    pub h: Option<f64>,
}

/// A coloured part: its colour and triangles (9 coordinates each, z up).
pub type Part = ([u8; 3], Vec<[f64; 9]>);

/// A catalogue component.
#[derive(Clone, Debug, Default)]
#[allow(missing_docs, reason = "field names say it")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub family: String,
    pub cat: String,
    pub author: String,
    pub file: String,
    /// The file in each language.
    pub files: Vec<(String, String)>,
    pub types: Vec<TypeRow>,
    /// The first type's mesh: card thumbnail and plan symbol.
    pub parts: Vec<Part>,
    /// Keywords the catalogue itself gives.
    pub keywords: Vec<String>,
}

/// What the host knows: the downloaded files and the components loaded in this session.
#[derive(Default)]
pub struct Host {
    pub kept: Vec<String>,
    pub loaded: Vec<String>,
}

/// The catalogue parsed from its `catalog.json`.
pub fn parse_catalog(text: &str) -> Result<Vec<Entry>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let comps = v.get("components").and_then(Value::as_array).ok_or("catalog.json: no components")?;
    Ok(comps
        .iter()
        .map(|c| {
            let types: Vec<&Value> = c["types"].as_array().into_iter().flatten().collect();
            Entry {
                id: s(c, "id"),
                name: s(c, "name"),
                family: s(c, "family"),
                cat: s(c, "categoryName"),
                author: s(c, "manufacturer"),
                file: s(c, "file"),
                files: c["files"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect(),
                types: types.iter().map(|t| TypeRow { name: s(t, "name"), w: t["width"].as_f64(), d: t["depth"].as_f64(), h: t["height"].as_f64() }).collect(),
                parts: types.first().map(|t| parts(t)).unwrap_or_default(),
                keywords: c["keywords"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .flat_map(|(_, w)| w.as_array().cloned().unwrap_or_default())
                    .filter_map(|w| w.as_str().map(str::to_owned))
                    .collect(),
            }
        })
        .collect())
}

fn parts(t: &Value) -> Vec<Part> {
    t["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let c = p["color"].as_array().map(|c| [0, 1, 2].map(|i| c.get(i).and_then(Value::as_u64).unwrap_or(200) as u8)).unwrap_or([200; 3]);
            let tris = p["tris"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_array()?.iter().filter_map(Value::as_f64).collect::<Vec<_>>().try_into().ok())
                .collect();
            (c, tris)
        })
        .collect()
}

/// `s` in lower case with a space around each word.
fn spaced(s: &str) -> String {
    format!(" {} ", s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
}

/// The names in every language of what `c` is, found by its name or category in any of them.
fn keywords(c: &Entry) -> Vec<&'static str> {
    static WORDS: std::sync::LazyLock<Vec<Vec<String>>> = std::sync::LazyLock::new(|| {
        let v: Value = serde_json::from_str(include_str!("library_keywords.json")).unwrap_or_default();
        serde_json::from_value(v["words"].clone()).unwrap_or_default()
    });
    let name = spaced(&format!("{} {}", c.name, c.cat));
    WORDS.iter().filter(|row| row.iter().any(|w| name.contains(&spaced(w)))).flatten().map(String::as_str).collect()
}

/// The component's file in UI language `lang` (the catalogue's default otherwise).
pub fn file_of<'a>(e: &'a Entry, lang: &str) -> &'a str {
    e.files.iter().find(|f| f.0 == lang).map_or(&e.file, |f| &f.1)
}

fn kept(e: &Entry, h: &Host) -> bool {
    let name = e.file.rsplit('/').next().unwrap_or(&e.file);
    h.kept.iter().any(|k| k.rsplit(['/', '\\']).next() == Some(name))
}

/// The page's `list()`: the source's pool and the components filtered and sorted.
pub fn list<'a>(entries: &'a [Entry], a: &Value, h: &Host) -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    let pool: Vec<&Entry> = entries.iter().filter(|c| a["source"] != "mine" || kept(c, h) || h.loaded.contains(&c.id)).collect();
    let (cat, auth, q) = (a["category"].as_str().unwrap_or(""), a["author"].as_str().unwrap_or(""), a["q"].as_str().unwrap_or("").to_lowercase());
    let mut r: Vec<&Entry> = pool
        .iter()
        .copied()
        .filter(|c| {
            (cat.is_empty() || c.cat == cat)
                && (auth.is_empty() || c.author == auth)
                && (q.is_empty() || {
                    let types: Vec<&str> = c.types.iter().map(|t| t.name.as_str()).collect();
                    format!("{} {} {} {}", c.name, c.cat, types.join(" "), keywords(c).join(" ") + " " + &c.keywords.join(" ")).to_lowercase().contains(&q)
                })
        })
        .collect();
    let key = |c: &Entry| match a["sort"].as_str().unwrap_or("name") {
        "cat" => format!("{}{}", c.cat, c.name),
        "types" => format!("{:03}{}", 99usize.saturating_sub(c.types.len()), c.name),
        _ => c.name.clone(),
    };
    r.sort_by_key(|c| key(c));
    (pool, r)
}

/// The page's `counts()`.
fn counts(arr: &[&Entry], f: impl Fn(&Entry) -> &str) -> Vec<(String, usize)> {
    let mut m = std::collections::BTreeMap::new();
    for c in arr {
        *m.entry(f(c).to_owned()).or_insert(0) += 1;
    }
    m.into_iter().collect()
}

/// The selected component (the first listed when the chosen one is filtered out) and type.
pub fn selected<'a>(entries: &'a [Entry], a: &Value, h: &Host) -> Option<(&'a Entry, Option<&'a TypeRow>)> {
    let (_, r) = list(entries, a, h);
    let c = r.iter().find(|c| a["sel"] == c.id.as_str()).or(r.first())?;
    let i = a["type"].as_u64().unwrap_or(0) as usize;
    Some((c, c.types.get(i).or(c.types.first())))
}

fn parts_json(p: &[Part]) -> Value {
    Value::Array(p.iter().map(|(c, t)| json!({ "c": c, "t": t })).collect())
}

fn file_name(f: &str) -> &str {
    f.rsplit('/').next().unwrap_or(f)
}

/// The dialog's dynamic parts, asked with `{"choices": key}`; `{"action": …}` for its buttons.
pub fn preview(src: &str, entries: &[Entry], args: &str, h: &Host) -> String {
    let a: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    match a["action"].as_str() {
        Some("refresh") => return json!({ "t": "Catalogue up to date · {n} components", "args": { "n": entries.len() } }).to_string(),
        Some("add-folder") => {
            if let (Some(f), Ok(mut v)) = (a["folder"].as_str(), FOLDERS.lock()) {
                v.push(f.to_owned());
            }
            return String::new();
        }
        _ => {}
    }
    let (pool, r) = list(entries, &a, h);
    let sel = selected(entries, &a, h);
    let mine = a["source"] == "mine";
    match a["choices"].as_str() {
        // The page's `side()`.
        Some("side") => {
            let li = |lab: &str, n: usize, on: bool, k: &str, v: &str| json!({ "label": lab, "count": n, "on": on, "set": { k: v } });
            let mut rows = Vec::new();
            if mine {
                rows.push(json!({ "heading": "Folders" }));
                rows.push(json!({ "label": "Project components", "count": pool.len(), "on": true }));
                for f in FOLDERS.lock().map(|v| v.clone()).unwrap_or_default() {
                    rows.push(json!({ "label": f, "count": 0 }));
                }
                rows.push(json!({ "button": "add-folder", "label": "Add folder…", "pick": "folder" }));
            }
            let (cat, auth) = (a["category"].as_str().unwrap_or(""), a["author"].as_str().unwrap_or(""));
            rows.push(json!({ "heading": "Category" }));
            rows.push(li("All categories", pool.len(), cat.is_empty(), "category", ""));
            rows.extend(counts(&pool, |c| &c.cat).into_iter().map(|(k, n)| li(&k, n, cat == k, "category", &k)));
            rows.push(json!({ "heading": "Author" }));
            rows.push(li("All authors", pool.len(), auth.is_empty(), "author", ""));
            rows.extend(counts(&pool, |c| &c.author).into_iter().map(|(k, n)| li(&k, n, auth == k, "author", &k)));
            if !mine {
                rows.push(json!({ "note": "Online catalogue of parametric components. A component is downloaded only when it is loaded." }));
                rows.push(json!({ "button": "refresh", "label": "Refresh" }));
            }
            Value::Array(rows).to_string()
        }
        Some("count") => json!({ "text": { "t": "{n} components", "args": { "n": r.len() } }, "weak": true }).to_string(),
        // The page's cards.
        Some("sel") => {
            if r.is_empty() {
                let e = if mine { "No components in your folders yet. Load one from the catalogue." } else { "No component matches." };
                return json!([{ "empty": e }]).to_string();
            }
            Value::Array(
                r.iter()
                    .map(|c| {
                        let n = c.types.len();
                        json!({
                            "value": c.id, "title": c.family, "tip": c.name,
                            "subtitle": { "t": if n > 1 { "{cat} · {n} types" } else { "{cat} · {n} type" }, "args": { "cat": c.cat, "n": n } },
                            "badge": if h.loaded.contains(&c.id) { "✓ in project" } else { "" },
                            "thumb": true
                        })
                    })
                    .collect(),
            )
            .to_string()
        }
        Some("sel:thumb") => entries.iter().find(|c| a["value"] == c.id.as_str()).map_or("null".into(), |c| parts_json(&c.parts).to_string()),
        // The page's `detail()`.
        Some("head") => match sel {
            Some((c, _)) => json!([{ "text": c.name, "strong": true }, { "text": format!("{} · {}", c.cat, c.author), "weak": true }]).to_string(),
            None => "[]".into(),
        },
        Some("plan") => sel.map_or("null".into(), |(c, _)| json!({ "parts": parts_json(&c.parts) }).to_string()),
        Some("type") => match sel {
            Some((c, _)) => {
                let f = |v: Option<f64>| v.map(|v| format!("{:.0}", v * 100.0)).unwrap_or_default();
                let on = a["type"].as_u64().unwrap_or(0) as usize;
                let mut rows = vec![json!({ "heading": { "t": "Types ({n})", "args": { "n": c.types.len() } } })];
                rows.extend(c.types.iter().enumerate().map(|(i, t)| {
                    json!({ "label": t.name, "note": format!("{}×{}×{} cm", f(t.w), f(t.d), f(t.h)), "on": i == on, "set": { "type": i }, "boxed": true })
                }));
                Value::Array(rows).to_string()
            }
            None => "[]".into(),
        },
        Some("status") => match sel {
            Some((c, _)) if h.loaded.contains(&c.id) => json!({ "text": "Already in the project: loading again offers to overwrite the types.", "weak": true }).to_string(),
            Some((c, _)) => json!({ "text": { "t": "{file} · downloaded when loaded", "args": { "file": file_name(&c.file) } }, "weak": true }).to_string(),
            None => json!({ "text": "" }).to_string(),
        },
        // Before loading again a component already in the project: the existing dialog's choice.
        Some("confirm") => match sel {
            Some((c, _)) if h.loaded.contains(&c.id) => json!({
                "title": { "t": "Component already in the project — {name}", "args": { "name": c.family } },
                "key": "existing",
                "buttons": [{ "label": "Overwrite the existing version", "value": "overwrite" }, { "label": "Overwrite the existing version and its parameter values", "value": "values" }]
            })
            .to_string(),
            _ => "null".into(),
        },
        // The 3D preview: the file where it is already on this computer.
        Some("preview") => match sel {
            Some((c, t)) => {
                let local = !src.starts_with("http://") && !src.starts_with("https://");
                let name = file_name(&c.file);
                let file = match h.kept.iter().find(|k| k.rsplit(['/', '\\']).next() == Some(name)) {
                    Some(k) => k.clone(),
                    None if local => join(src, file_of(c, a["_lang"].as_str().unwrap_or("en"))),
                    None => String::new(),
                };
                json!({ "file": file, "type": t.map(|t| t.name.as_str()).unwrap_or(""), "controls": true, "help": "Drag to orbit · Shift or middle button to pan · wheel to zoom" }).to_string()
            }
            None => "null".into(),
        },
        _ => "[]".into(),
    }
}

/// The plugin's manifest: «Component library» beside «Load component», its dialog laid out as
/// the page (top bar, side lists, cards, detail column, status line).
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Component library" },
        "commands": [{
            "id": "component-library",
            "label": "Component library",
            "tip": "Browse the component catalogue and load a type into the project",
            "place": "item-after:loadfam",
            "ok": "Load into project",
            "cancel": "Close",
            "confirm": true,
            "then": { "command": "component" },
            "layout": {
                "size": [1200, 760],
                "top": ["source", "q"],
                "top_right": ["sort"],
                "columns": [{ "width": 210, "keys": ["side"] }, { "keys": ["count", "sel"] }, { "width": 340, "keys": ["preview", "head", "plan", "type"] }],
                "status": "status"
            },
            "dialog": [
                { "key": "source", "kind": "segmented", "default": "cat", "clears": ["category", "author"],
                  "choices": [{ "value": "mine", "label": "My folders" }, { "value": "cat", "label": "BIMopen catalogue" }] },
                { "key": "q", "kind": "text", "placeholder": "Search component or type (any language)", "default": "" },
                { "key": "sort", "label": "Sort by", "kind": "choice", "default": "name",
                  "choices": [{ "value": "name", "label": "Name" }, { "value": "cat", "label": "Category" }, { "value": "types", "label": "Number of types" }] },
                { "key": "category", "kind": "hidden", "default": "" },
                { "key": "author", "kind": "hidden", "default": "" },
                { "key": "side", "kind": "list", "choices_from": true },
                { "key": "count", "kind": "text-out", "choices_from": true },
                { "key": "sel", "kind": "cards", "choices_from": true, "clears": ["type"], "default": "" },
                { "key": "preview", "kind": "model-preview", "choices_from": true },
                { "key": "head", "kind": "text-out", "choices_from": true },
                { "key": "plan", "label": "Plan symbol", "kind": "plan-symbol", "choices_from": true },
                { "key": "type", "kind": "list", "choices_from": true, "default": 0 },
                { "key": "status", "kind": "text-out", "choices_from": true }
            ]
        }],
        "translations": include_str!("translations.json").parse::<Value>().unwrap_or(Value::Null)
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    const CAT: &str = r#"{"components":[{"id":"basket-1","name":"Woven basket","family":"Woven","categoryName":"Baskets","manufacturer":"Studio","file":"c/b.bco","files":{"it":"c/it/b.bco"},"types":[{"name":"A","width":0.4,"depth":0.3,"height":0.2,"parts":[{"color":[1,2,3,255],"tris":[[0,0,0,1,0,0,1,1,0]]}]}]},{"id":"d","name":"Door","family":"Door","categoryName":"Doors","manufacturer":"X","file":"c/d.bco","types":[{"name":"90"},{"name":"80"}]}]}"#;

    fn p(a: &str, h: &Host) -> String {
        preview("/cat", &parse_catalog(CAT).unwrap(), a, h)
    }

    #[test]
    fn search_finds_a_component_by_its_keyword_in_any_language() {
        for w in ["basket", "korb", "cestino", "バスケット", "корзина", "سلة"] {
            assert!(p(&format!(r#"{{"choices":"sel","q":"{w}"}}"#), &Host::default()).contains("basket-1"), "{w}");
        }
        assert!(p(r#"{"choices":"sel","q":"80"}"#, &Host::default()).contains(r#""value":"d""#));
        assert!(p(r#"{"choices":"sel","q":"zzz"}"#, &Host::default()).contains("No component matches."));
    }

    #[test]
    fn side_lists_count_and_filter() {
        let h = Host::default();
        let s = p(r#"{"choices":"side"}"#, &h);
        assert!(s.contains(r#""label":"All categories""#) && s.contains(r#""label":"Doors""#) && s.contains("Refresh"));
        assert_eq!(p(r#"{"choices":"count","category":"Doors"}"#, &h), r#"{"text":{"args":{"n":1},"t":"{n} components"},"weak":true}"#);
        assert!(p(r#"{"choices":"count","author":"Studio"}"#, &h).contains(r#""n":1"#));
        // Sort by number of types puts the door first.
        let t = p(r#"{"choices":"sel","sort":"types"}"#, &h);
        assert!(t.find(r#""d""#) < t.find("basket-1"));
    }

    #[test]
    fn my_folders_detail_types_and_load_state() {
        let h = Host { kept: vec!["/k/d.bco".into()], loaded: vec!["d".into()] };
        let m = p(r#"{"choices":"sel","source":"mine"}"#, &h);
        assert!(m.contains("✓ in project") && !m.contains("basket-1"));
        assert!(p(r#"{"choices":"side","source":"mine"}"#, &h).contains("Add folder…"));
        assert!(p(r#"{"choices":"sel","source":"mine"}"#, &Host::default()).contains("No components in your folders yet"));
        assert!(p(r#"{"choices":"type","sel":"d","type":1}"#, &h).contains(r#""n":2"#));
        assert!(p(r#"{"choices":"type","sel":"basket-1"}"#, &h).contains("40×30×20 cm"));
        assert!(p(r#"{"choices":"status","sel":"d"}"#, &h).contains("Already in the project"));
        assert!(p(r#"{"choices":"status","sel":"basket-1"}"#, &h).contains(r#""file":"b.bco""#));
        assert!(p(r#"{"choices":"confirm","sel":"d"}"#, &h).contains("overwrite"));
        assert_eq!(p(r#"{"choices":"confirm","sel":"basket-1"}"#, &h), "null");
        assert!(p(r#"{"choices":"preview","sel":"basket-1","_lang":"it"}"#, &h).contains("/cat/c/it/b.bco"));
        assert!(p(r#"{"choices":"preview","sel":"d"}"#, &h).contains("/k/d.bco"));
        assert!(p(r#"{"choices":"sel:thumb","value":"basket-1"}"#, &h).contains(r#""c":[1,2,3]"#));
    }
}
