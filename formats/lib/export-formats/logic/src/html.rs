// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The web-page pieces of the room/area report and the gbXML: escaping, the head, a drawing inline.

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
