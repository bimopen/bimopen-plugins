// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Views and sheets as PDF, one page each, drawn from the host's `drawings` query with `pdf`:
//! fills first, then lines (an ordered list in its order), light pens, text as glyph contours.

use crate::View;
use bimopen_geom::V2;
use bimopen_kernel::display::{Pen, Prim};
use bimopen_pdf_write::{PT_PER_M, Page, n};
use serde_json::Value;

fn pts(v: &Value) -> Vec<V2> {
    v.as_array().into_iter().flatten().map(|q| V2::new(q[0].as_f64().unwrap_or(0.0), q[1].as_f64().unwrap_or(0.0))).collect()
}

/// A view's page.
pub fn page(v: &View) -> Page {
    let paper = v.paper.unwrap_or(V2::new(0.42, 0.297));
    let mut page = Page::new(paper.x * 1000.0, paper.y * 1000.0);
    let passes: &[u8] = if v.dl.ordered { &[2] } else { &[0, 1] };
    for &pass in passes {
        for (it, m) in v.dl.items.iter().zip(&v.meta) {
            let is_fill = matches!(it.prim, Prim::Fill(_) | Prim::Text { .. });
            if (pass != 2 && (pass == 0) != is_fill) || matches!(it.pen, Pen::Hit | Pen::Region) {
                continue;
            }
            let p = &m.pdf;
            let c: Vec<f64> = (0..3).map(|i| p["rgba"][i].as_f64().unwrap_or(0.0) / 255.0).collect();
            let w = p["width"].as_f64().unwrap_or(0.0).max(0.05) / 1000.0 * PT_PER_M;
            let dash: Vec<String> = p["dash"].as_array().into_iter().flatten().map(|d| n(d.as_f64().unwrap_or(0.0) / 1000.0 * PT_PER_M)).collect();
            let dash = if dash.is_empty() { "[] 0 d".to_string() } else { format!("[{}] 0 d", dash.join(" ")) };
            page.op(&format!("{} {} {} RG {} {} {} rg {} w {}\n", n(c[0]), n(c[1]), n(c[2]), n(c[0]), n(c[1]), n(c[2]), n(w), dash));
            match &it.prim {
                Prim::Image { lo, hi, .. } => {
                    use base64::Engine as _;
                    let im = &p["image"];
                    if let (Some(iw), Some(ih), Some(Ok(rgb))) = (
                        im[0].as_u64(),
                        im[1].as_u64(),
                        im[2].as_str().map(|s| base64::engine::general_purpose::STANDARD.decode(s)),
                    ) {
                        page.image(iw as u32, ih as u32, rgb, *lo, *hi);
                    }
                }
                Prim::Line(a, b) => {
                    page.path(&[*a, *b], false);
                    page.op("S\n");
                }
                Prim::Polyline { pts, closed } => {
                    page.path(pts, *closed);
                    page.op("S\n");
                }
                Prim::Fill(pts) => {
                    page.path(pts, true);
                    page.op("f\n");
                }
                Prim::Circle { .. } | Prim::Arc { .. } => {
                    let closed = matches!(it.prim, Prim::Circle { .. });
                    page.path(&pts(&p["shape"][0]), closed);
                    page.op("S\n");
                }
                Prim::Text { .. } => {
                    for contour in p["shape"].as_array().into_iter().flatten() {
                        page.path(&pts(contour), true);
                    }
                    page.op("f\n");
                }
            }
        }
    }
    page
}

/// The PDF file of the views, titled.
pub fn export(views: &[View], title: &str) -> Vec<u8> {
    bimopen_pdf_write::document(&views.iter().map(page).collect::<Vec<_>>(), title)
}

/// The PDF of the pages a print makes (the host's `print`: each page a view on its paper, or an
/// image over it).
pub fn print(p: &Value) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let mut pages = Vec::new();
    for pg in p["pages"].as_array().ok_or("no pages")? {
        let im = &pg["image"];
        if im.is_array() {
            let paper = pts(&serde_json::json!([pg["paper"]]))[0];
            let mut page = Page::new(paper.x * 1000.0, paper.y * 1000.0);
            let rgb = base64::engine::general_purpose::STANDARD.decode(im[2].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
            let at = pts(&serde_json::json!([im[3], im[4]]));
            page.image(im[0].as_u64().unwrap_or(0) as u32, im[1].as_u64().unwrap_or(0) as u32, rgb, at[0], at[1]);
            pages.push(page);
        } else {
            pages.push(page(&crate::view(pg)?));
        }
    }
    Ok(bimopen_pdf_write::document(&pages, p["title"].as_str().unwrap_or("")))
}
