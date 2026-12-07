// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTML: the views as one web page, an index of the views and each view as a drawing (SVG).

use crate::View;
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
pub fn inline_svg(s: &str) -> String {
    match s.find("<svg") {
        Some(i) => s[i..].to_string(),
        None => s.to_string(),
    }
}

/// The views (each with the SVG the host drew) as one HTML page titled after the project `title`.
pub fn export(views: &[View], title: &str) -> Vec<u8> {
    let title = if title.trim().is_empty() { "BIMopen" } else { title.trim() };
    let mut s = head(title);
    s.push_str("<nav>");
    for v in views {
        let _ = write!(s, "<a href=\"#v{}\">{}</a>", v.id, esc(&v.name));
    }
    s.push_str("</nav>\n");
    for v in views {
        let _ = writeln!(s, "<section id=\"v{}\"><h2>{}</h2>{}</section>", v.id, esc(&v.name), inline_svg(&v.svg));
    }
    s.push_str("</body></html>\n");
    s.into_bytes()
}
