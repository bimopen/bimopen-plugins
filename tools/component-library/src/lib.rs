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
            let (e, ty) = crate::chosen(entries, &args).ok_or("no component chosen")?;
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
                Ok((src, entries)) => crate::preview(src, entries, &args),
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
            types: c.get("types").and_then(Value::as_array).into_iter().flatten().map(|t| TypeRow { name: s(t, "name"), size: [f(t, "width"), f(t, "depth"), f(t, "height")] }).collect(),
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

/// The components the search and the category leave.
pub fn shown<'a>(entries: &'a [Entry], a: &Value) -> Vec<&'a Entry> {
    let q = a["search"].as_str().unwrap_or("").to_lowercase();
    let cat = a["category"].as_str().unwrap_or("");
    entries
        .iter()
        .filter(|e| cat.is_empty() || e.category == cat)
        .filter(|e| q.is_empty() || [&e.name, &e.family, &e.category, &e.author].iter().any(|s| s.to_lowercase().contains(&q)) || e.keywords.iter().any(|k| k.contains(&q)))
        .collect()
}

/// The chosen component (the first shown when none) and its type.
pub fn chosen<'a>(entries: &'a [Entry], args: &str) -> Option<(&'a Entry, Option<&'a TypeRow>)> {
    let a: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let list = shown(entries, &a);
    let e = list.iter().find(|e| a["component"] == e.id.as_str()).or(list.first())?;
    let ty = e.types.iter().find(|t| a["type"] == t.name.as_str()).or(e.types.first());
    Some((e, ty))
}

/// The preview line, or the choices of a field when asked with `{"choices": key}`.
pub fn preview(src: &str, entries: &[Entry], args: &str) -> String {
    let a: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let opt = |v: &str, l: &str| json!({ "value": v, "label": l });
    match a["choices"].as_str() {
        Some("category") => {
            let mut cats: Vec<&str> = entries.iter().map(|e| e.category.as_str()).collect();
            cats.sort_unstable();
            cats.dedup();
            let list: Vec<Value> = std::iter::once(opt("", "All")).chain(cats.into_iter().map(|c| opt(c, c))).collect();
            Value::Array(list).to_string()
        }
        Some("component") => Value::Array(shown(entries, &a).into_iter().map(|e| opt(&e.id, &format!("{} ({})", e.name, e.family))).collect()).to_string(),
        Some("type") => match chosen(entries, args) {
            Some((e, _)) => Value::Array(e.types.iter().map(|t| opt(&t.name, &t.name)).collect()).to_string(),
            None => "[]".into(),
        },
        // The 3D preview: the file where it is already on this computer (a catalogue folder).
        Some("preview") => match chosen(entries, args) {
            Some((e, t)) => {
                let local = !src.starts_with("http://") && !src.starts_with("https://");
                let file = if local { join(src, &e.file) } else { String::new() };
                json!({ "file": file, "type": t.map(|t| t.name.as_str()).unwrap_or(""), "style": a["style"].as_str().unwrap_or("solid") }).to_string()
            }
            None => "null".into(),
        },
        Some(_) => "[]".into(),
        None => match chosen(entries, args) {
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
                { "key": "search", "label": "Search", "kind": "text", "default": "" },
                { "key": "category", "label": "Category", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "component", "label": "Component", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "type", "label": "Type", "kind": "choice", "choices_from": true, "default": "" },
                { "key": "style", "label": "Graphic Style", "kind": "choice", "default": "solid",
                  "choices": [{ "value": "solid", "label": "Solid" }, { "value": "realistic", "label": "Realistic" }] },
                { "key": "preview", "label": "Preview", "kind": "model-preview", "choices_from": true }
            ]
        }],
        "translations": include_str!("translations.json").parse::<Value>().unwrap_or(Value::Null)
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    const CAT: &str = r#"{"components":[{"id":"basket-1","name":"Woven","categoryName":"Baskets","file":"b.bco","types":[{"name":"A","width":1}]},{"id":"d","name":"Door","categoryName":"Doors","file":"d.bco","types":[{"name":"90"},{"name":"80"}]}]}"#;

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
        assert!(super::preview("/cat", &c, r#"{"choices":"category"}"#).contains("Doors"));
        assert_eq!(super::preview("/cat", &c, r#"{"choices":"component","search":"door"}"#).matches("value").count(), 1);
        assert_eq!(super::preview("/cat", &c, r#"{"choices":"type","component":"d"}"#).matches("value").count(), 2);
        assert!(super::preview("/cat", &c, r#"{"component":"d","type":"80"}"#).starts_with("Door · Doors"));
        assert!(super::preview("/cat", &c, r#"{"choices":"preview","component":"d","type":"80"}"#).contains(r#""file":"/cat/d.bco""#));
        assert!(super::preview("https://x/", &c, r#"{"choices":"preview","component":"d"}"#).contains(r#""file":"""#));
    }
}
