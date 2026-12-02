// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! «Component library» as an external command plugin: the online catalogue (or a local folder)
//! browsed by search, category, component and type; «Load into project» downloads the .bco
//! through the host and hands it to `loadcomponent`.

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

    impl Guest for Library {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id != "component-library" {
                return Err(format!("unknown command {id}"));
            }
            let (src, entries) = catalog()?;
            let (e, ty) = crate::chosen(entries, &args, &document::kept_files()).ok_or("no component chosen")?;
            let bytes = document::fetch(&crate::join(src, &e.file))?;
            let path = document::keep_file(e.file.rsplit('/').next().unwrap_or(&e.file), &bytes)?;
            let mut a = serde_json::json!({ "file": path });
            if let Some(t) = ty {
                a["types"] = serde_json::json!([t.name]);
            }
            document::run("loadcomponent", &a.to_string());
            Ok(e.name.clone())
        }
        fn preview(_id: String, args: String) -> String {
            match catalog() {
                Ok((src, entries)) => crate::preview(src, entries, &args, &document::kept_files()),
                Err(e) => e,
            }
        }
    }
    export!(Library);
}

use serde_json::{Value, json};

/// The catalogue's address.
pub const CATALOG_URL: &str = "https://bimopen.it/";
/// The local catalogue used while the online one is not published.
pub const LOCAL_CATALOG: &str = "bimopen-component";

/// Where the catalogue is looked for, in order: `BIMOPEN_CATALOG`, the local folder, the site.
pub fn sources() -> Vec<String> {
    std::env::var("BIMOPEN_CATALOG").into_iter().chain([LOCAL_CATALOG.to_owned(), CATALOG_URL.to_owned()]).collect()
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
    pub size: [f64; 3],
    /// The mesh's triangles (9 coordinates each, z up), for the plan symbol.
    pub tris: Vec<Vec<f64>>,
}

/// A catalogue component.
#[derive(Clone, Debug, Default)]
#[allow(missing_docs, reason = "field names say it")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub family: String,
    pub category: String,
    pub author: String,
    pub file: String,
    pub types: Vec<TypeRow>,
    /// Names and keywords in every UI language, all searched.
    pub keywords: Vec<String>,
}

/// The catalogue parsed from its `catalog.json`.
pub fn parse_catalog(text: &str) -> Result<Vec<Entry>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let f = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let comps = v.get("components").and_then(Value::as_array).ok_or("catalog.json: no components")?;
    Ok(comps
        .iter()
        .map(|c| Entry {
            id: s(c, "id"),
            name: s(c, "name"),
            family: s(c, "family"),
            category: s(c, "categoryName"),
            author: s(c, "manufacturer"),
            file: s(c, "file"),
            keywords: keywords(c),
            types: c
                .get("types")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|t| TypeRow {
                    name: s(t, "name"),
                    size: [f(t, "width"), f(t, "depth"), f(t, "height")],
                    tris: t["parts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .flat_map(|p| p["tris"].as_array().cloned().unwrap_or_default())
                        .filter_map(|t| Some(t.as_array()?.iter().filter_map(Value::as_f64).collect::<Vec<f64>>()).filter(|v| v.len() == 9))
                        .collect(),
                })
                .collect(),
        })
        .collect())
}

fn keywords(c: &Value) -> Vec<String> {
    static BUNDLED: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| serde_json::from_str(include_str!("library_keywords.json")).unwrap_or_default());
    let words = |v: Option<&Value>| -> Vec<String> {
        match v {
            Some(Value::Array(a)) => a.iter().filter_map(|w| w.as_str().map(str::to_lowercase)).collect(),
            Some(Value::Object(o)) => {
                o.values().flat_map(|w| w.as_array().cloned().unwrap_or_else(|| vec![w.clone()])).filter_map(|w| w.as_str().map(str::to_lowercase)).collect()
            }
            _ => Vec::new(),
        }
    };
    let mut k = words(c.get("keywords"));
    k.extend(words(c.get("id").and_then(Value::as_str).and_then(|id| BUNDLED.get(id))));
    k
}

/// The downloaded copy of `e` among the kept files.
pub fn kept_copy<'a>(e: &Entry, kept: &'a [String]) -> Option<&'a String> {
    let name = e.file.rsplit('/').next().unwrap_or(&e.file);
    kept.iter().find(|k| k.rsplit(['/', '\\']).next() == Some(name))
}

/// The components of the chosen source: the catalogue, or «My folders» (those downloaded).
fn of_source<'a>(entries: &'a [Entry], a: &Value, kept: &[String]) -> Vec<&'a Entry> {
    entries.iter().filter(|e| a["source"] != "mine" || kept_copy(e, kept).is_some()).collect()
}

/// The components the source, search, category and author leave.
pub fn shown<'a>(entries: &'a [Entry], a: &Value, kept: &[String]) -> Vec<&'a Entry> {
    let q = a["search"].as_str().unwrap_or("").to_lowercase();
    let cat = a["category"].as_str().unwrap_or("");
    let author = a["author"].as_str().unwrap_or("");
    of_source(entries, a, kept)
        .into_iter()
        .filter(|e| cat.is_empty() || e.category == cat)
        .filter(|e| author.is_empty() || e.author == author)
        .filter(|e| q.is_empty() || [&e.name, &e.family, &e.category, &e.author].iter().any(|s| s.to_lowercase().contains(&q)) || e.keywords.iter().any(|k| k.contains(&q)))
        .collect()
}

/// The chosen component (the first shown when none) and its type.
pub fn chosen<'a>(entries: &'a [Entry], args: &str, kept: &[String]) -> Option<(&'a Entry, Option<&'a TypeRow>)> {
    let a: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let list = shown(entries, &a, kept);
    let e = list.iter().find(|e| a["component"] == e.id.as_str()).or(list.first())?;
    let ty = e.types.iter().find(|t| a["type"] == t.name.as_str()).or(e.types.first());
    Some((e, ty))
}

/// The preview line, or the choices of a field when asked with `{"choices": key}`.
pub fn preview(src: &str, entries: &[Entry], args: &str, kept: &[String]) -> String {
    let a: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let opt = |v: &str, l: &str| json!({ "value": v, "label": l });
    match a["choices"].as_str() {
        // Categories and authors of the source, with how many components each has.
        Some(k @ ("category" | "author")) => {
            let list = of_source(entries, &a, kept);
            let key = |e: &Entry| if k == "category" { e.category.clone() } else { e.author.clone() };
            let mut names: Vec<String> = list.iter().map(|e| key(e)).collect();
            names.sort_unstable();
            names.dedup();
            let all = json!({ "value": "", "label": "All", "count": list.len() });
            let rows = names.into_iter().map(|n| json!({ "value": n, "label": format!("{n}  ({})", list.iter().filter(|e| key(e) == n).count()) }));
            Value::Array(std::iter::once(all).chain(rows).collect()).to_string()
        }
        Some("component") => Value::Array(shown(entries, &a, kept).into_iter().map(|e| opt(&e.id, &format!("{} ({})", e.name, e.family))).collect()).to_string(),
        Some("plan") => match chosen(entries, args, kept) {
            Some((_, Some(t))) => json!({ "tris": t.tris }).to_string(),
            _ => "null".into(),
        },
        Some("type") => match chosen(entries, args, kept) {
            Some((e, _)) => Value::Array(e.types.iter().map(|t| opt(&t.name, &t.name)).collect()).to_string(),
            None => "[]".into(),
        },
        // The 3D preview: the file where it is already on this computer (a catalogue folder).
        Some("preview") => match chosen(entries, args, kept) {
            Some((e, t)) => {
                let local = !src.starts_with("http://") && !src.starts_with("https://");
                let file = match kept_copy(e, kept) {
                    Some(k) => k.clone(),
                    None if local => join(src, &e.file),
                    None => String::new(),
                };
                json!({ "file": file, "type": t.map(|t| t.name.as_str()).unwrap_or(""), "style": a["style"].as_str().unwrap_or("solid") }).to_string()
            }
            None => "null".into(),
        },
        Some(_) => "[]".into(),
        None => match chosen(entries, args, kept) {
            Some((e, t)) => {
                let size = t.map(|t| format!(" · {:.2} × {:.2} × {:.2} m", t.size[0], t.size[1], t.size[2])).unwrap_or_default();
                format!("{} · {} · {}{size}", e.name, e.category, e.author)
            }
            None => format!("0 / {}", entries.len()),
        },
    }
}

/// The plugin's manifest: one command on «Insert», its dialog of the app's widgets.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Component library" },
        "commands": [{
            "id": "component-library",
            "label": "Component library",
            "tip": "Browse the component catalogue and load a type into the project",
            "place": "ribbon:Collega e importa",
            "ok": "Load into project",
            "dialog": [
                { "key": "source", "label": "Source", "kind": "choice", "default": "catalogue",
                  "choices": [{ "value": "catalogue", "label": "BIMopen catalogue" }, { "value": "mine", "label": "My folders" }] },
                { "key": "search", "label": "Search", "kind": "text", "default": "" },
                { "key": "category", "label": "Category", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "author", "label": "Author", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "component", "label": "Component", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "type", "label": "Type", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "style", "label": "Graphic Style", "kind": "choice", "default": "solid",
                  "choices": [{ "value": "solid", "label": "Solid" }, { "value": "realistic", "label": "Realistic" }] },
                { "key": "preview", "label": "Preview", "kind": "model-preview", "choices_from": true },
                { "key": "plan", "label": "Plan symbol", "kind": "plan-symbol", "choices_from": true }
            ]
        }],
        "translations": include_str!("translations.json").parse::<Value>().unwrap_or(Value::Null)
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    const CAT: &str = r#"{"components":[{"id":"basket-1","name":"Woven","categoryName":"Baskets","file":"b.bco","types":[{"name":"A","width":1,"parts":[{"tris":[[0,0,0,1,0,0,1,1,0]]}]}]},{"id":"d","name":"Door","categoryName":"Doors","file":"d.bco","types":[{"name":"90"},{"name":"80"}]}]}"#;

    #[test]
    fn a_catalogue_item_is_found_by_its_name_in_any_language() {
        let c = super::parse_catalog(CAT).unwrap();
        for w in ["basket", "korb", "cestino", "バスケット", "корзина", "سلة"] {
            assert!(c[0].keywords.iter().any(|k| k.contains(w)), "{w}");
        }
    }

    #[test]
    fn choices_follow_the_search_and_the_component() {
        let c = super::parse_catalog(CAT).unwrap();
        assert!(super::preview("/cat", &c, r#"{"choices":"category"}"#, &[]).contains("Doors"));
        assert_eq!(super::preview("/cat", &c, r#"{"choices":"component","search":"door"}"#, &[]).matches("value").count(), 1);
        assert_eq!(super::preview("/cat", &c, r#"{"choices":"type","component":"d"}"#, &[]).matches("value").count(), 2);
        assert!(super::preview("/cat", &c, r#"{"component":"d","type":"80"}"#, &[]).starts_with("Door · Doors"));
        assert!(super::preview("/cat", &c, r#"{"choices":"preview","component":"d","type":"80"}"#, &[]).contains(r#""file":"/cat/d.bco""#));
        assert!(super::preview("https://x/", &c, r#"{"choices":"preview","component":"d"}"#, &[]).contains(r#""file":"""#));
        // Counts, «My folders» and the downloaded copy.
        assert!(super::preview("/cat", &c, r#"{"choices":"category"}"#, &[]).contains("Doors  (1)"));
        let kept = ["/home/u/.cache/bimopen/components/d.bco".to_owned()];
        assert_eq!(super::preview("/cat", &c, r#"{"choices":"component","source":"mine"}"#, &kept).matches("value").count(), 1);
        assert!(super::preview("https://x/", &c, r#"{"choices":"preview","component":"d"}"#, &kept).contains("/home/u/.cache"));
        assert!(super::preview("/cat", &c, r#"{"choices":"plan","component":"basket-1"}"#, &[]).contains("tris"));
    }
}
