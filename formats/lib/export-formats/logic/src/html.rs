// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTML: the views as one web page, an index of the views and each view as a drawing (SVG).

use crate::views::all;
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;
use std::fmt::Write;

/// Text safe in HTML.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The page's head and title.
pub fn head(title: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{0}</title><style>body{{font-family:sans-serif;margin:24px}}nav a{{margin-right:12px}}svg{{max-width:100%;height:auto;border:1px solid #ccc}}table{{border-collapse:collapse}}td,th{{border:1px solid #bbb;padding:3px 8px;text-align:left}}td.n{{text-align:right}}</style></head><body><h1>{0}</h1>\n",
        esc(title)
    )
}

/// An SVG drawing without its XML declaration, to sit inside a page.
pub fn inline_svg(dl: &bimopen_regen::plan::DisplayList, scale: f64, title: &str) -> String {
    let s = bimopen_render::svg::plan_svg(dl, scale, title);
    match s.find("<svg") {
        Some(i) => s[i..].to_string(),
        None => s,
    }
}

/// The views of `eo` (every plan, section and sheet when it names none) as one HTML page.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let title = if doc.info.name.trim().is_empty() { "BIMopen" } else { doc.info.name.trim() };
    let views = all(doc, eo);
    let mut s = head(title);
    s.push_str("<nav>");
    for v in &views {
        let _ = write!(s, "<a href=\"#v{}\">{}</a>", v.id.0, esc(&v.name));
    }
    s.push_str("</nav>\n");
    for v in &views {
        let _ = writeln!(s, "<section id=\"v{}\"><h2>{}</h2>{}</section>", v.id.0, esc(&v.name), inline_svg(&v.dl, v.scale, &v.name));
    }
    s.push_str("</body></html>\n");
    Ok(s.into_bytes())
}
