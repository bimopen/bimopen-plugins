// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DWFx: the views as an XPS fixed document, one page per view at its scale, one named canvas
//! (layer) per CAD layer; texts as filled outlines.

use crate::views::{all, arc_points, drawn, layer};
use bimopen_geom::V2;
use bimopen_io::zip::{Entry, Method, write};
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;
use bimopen_regen::plan::Prim;
use std::fmt::Write;

/// XPS units (1/96 inch) per paper metre.
const PX: f64 = 96.0 / 0.0254;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A canvas name XPS accepts: a letter, then letters, digits and `_`.
fn canvas_name(s: &str) -> String {
    let n: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("L_{n}")
}

/// One page of a view: its XAML.
fn page(doc: &Document, v: &crate::views::View) -> (String, [f64; 3]) {
    let items: Vec<_> = drawn(&v.dl).collect();
    let (mut lo, mut hi) = (V2::new(f64::MAX, f64::MAX), V2::new(f64::MIN, f64::MIN));
    let mut grow = |p: V2| {
        lo = V2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = V2::new(hi.x.max(p.x), hi.y.max(p.y));
    };
    for it in &items {
        match &it.prim {
            Prim::Line(a, b) => {
                grow(*a);
                grow(*b)
            }
            Prim::Polyline { pts, .. } | Prim::Fill(pts) => pts.iter().for_each(|p| grow(*p)),
            Prim::Arc { c, r, .. } | Prim::Circle { c, r } => {
                grow(*c - V2::new(*r, *r));
                grow(*c + V2::new(*r, *r))
            }
            Prim::Text { p, .. } => grow(*p),
            Prim::Image { lo: a, hi: b, .. } => {
                grow(*a);
                grow(*b)
            }
        }
    }
    if lo.x > hi.x {
        (lo, hi) = (V2::ZERO, V2::new(1.0, 1.0));
    }
    let margin = 0.01 * v.scale;
    let k = PX / v.scale;
    let (w, h) = ((hi.x - lo.x + 2.0 * margin) * k, (hi.y - lo.y + 2.0 * margin) * k);
    let at = |p: V2| ((p.x - lo.x + margin) * k, (hi.y - p.y + margin) * k);
    let path = |pts: &[V2], closed: bool| {
        let mut d = String::new();
        for (i, p) in pts.iter().enumerate() {
            let (x, y) = at(*p);
            let _ = write!(d, "{}{x:.2},{y:.2} ", if i == 0 { "M " } else { "L " });
        }
        if closed {
            d.push('Z');
        }
        d
    };
    let mut layers: Vec<(String, String)> = Vec::new();
    for it in items {
        let (name, c) = layer(doc, &v.dl, it);
        let col = format!("#FF{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        let stroke = |d: String| format!("<Path Data=\"{d}\" Stroke=\"{col}\" StrokeThickness=\"0.75\" StrokeLineJoin=\"Round\" />");
        let fill = |d: String| format!("<Path Data=\"{d}\" Fill=\"{col}\" />");
        let x = match &it.prim {
            Prim::Line(a, b) => stroke(path(&[*a, *b], false)),
            Prim::Polyline { pts, closed } if pts.len() > 1 => stroke(path(pts, *closed)),
            Prim::Fill(pts) if pts.len() > 2 => fill(path(pts, true)),
            Prim::Arc { c, r, a0, a1 } => stroke(path(&arc_points(*c, *r, *a0, *a1), false)),
            Prim::Circle { c, r } => stroke(path(&arc_points(*c, *r, 0.0, std::f64::consts::TAU), true)),
            Prim::Text { p, height, text, align, angle, .. } => {
                let (s, co) = angle.sin_cos();
                let turn = |q: V2| {
                    let d = q - *p;
                    *p + V2::new(d.x * co - d.y * s, d.x * s + d.y * co)
                };
                let d: String = bimopen_regen::glyphs::outlines(text, *p, *height, *align)
                    .iter()
                    .map(|l| path(&l.iter().map(|q| turn(*q)).collect::<Vec<_>>(), true))
                    .collect();
                if d.is_empty() {
                    continue;
                }
                format!("<Path Data=\"F 1 {d}\" Fill=\"{col}\" />")
            }
            _ => continue,
        };
        match layers.iter_mut().find(|l| l.0 == name) {
            Some(l) => l.1.push_str(&x),
            None => layers.push((name, x)),
        }
    }
    let mut s = format!("<FixedPage xmlns=\"http://schemas.microsoft.com/xps/2005/06\" Width=\"{w:.0}\" Height=\"{h:.0}\" xml:lang=\"und\">");
    let _ = write!(s, "<Canvas Name=\"{}\">", canvas_name(&v.name));
    for (n, body) in layers {
        let _ = write!(s, "<Canvas Name=\"{}\">{body}</Canvas>", canvas_name(&n));
    }
    s.push_str("</Canvas></FixedPage>");
    // Page to view: x = px / k + x0, y = y1 - py / k (for markups read back).
    (s, [k, lo.x - margin, hi.y + margin])
}

/// The views of `eo` (every plan, section and sheet when it names none) as a DWFx.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let views = all(doc, eo);
    let mut entries = vec![
        Entry {
            name: "[Content_Types].xml".into(),
            bytes: concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
                "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
                "<Default Extension=\"fdseq\" ContentType=\"application/vnd.ms-package.xps-fixeddocumentsequence+xml\"/>",
                "<Default Extension=\"fdoc\" ContentType=\"application/vnd.ms-package.xps-fixeddocument+xml\"/>",
                "<Default Extension=\"fpage\" ContentType=\"application/vnd.ms-package.xps-fixedpage+xml\"/>",
                "<Default Extension=\"xml\" ContentType=\"application/xml\"/></Types>"
            )
            .into(),
        },
        Entry {
            name: "_rels/.rels".into(),
            bytes: concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
                "<Relationship Id=\"R0\" Type=\"http://schemas.microsoft.com/xps/2005/06/fixedrepresentation\" Target=\"/FixedDocumentSequence.fdseq\"/></Relationships>"
            )
            .into(),
        },
        Entry {
            name: "FixedDocumentSequence.fdseq".into(),
            bytes: "<FixedDocumentSequence xmlns=\"http://schemas.microsoft.com/xps/2005/06\"><DocumentReference Source=\"/Documents/1/FixedDocument.fdoc\"/></FixedDocumentSequence>".into(),
        },
    ];
    let mut fdoc = String::from("<FixedDocument xmlns=\"http://schemas.microsoft.com/xps/2005/06\">");
    let mut props = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Views>");
    for (i, v) in views.iter().enumerate() {
        let _ = write!(fdoc, "<PageContent Source=\"Pages/{}.fpage\"/>", i + 1);
        let (body, [k, x0, y1]) = page(doc, v);
        let _ = write!(props, "<View page=\"{}\" id=\"{}\" name=\"{}\" scale=\"{}\" k=\"{k}\" x0=\"{x0}\" y1=\"{y1}\"/>", i + 1, v.id.0, esc(&v.name), v.scale);
        entries.push(Entry { name: format!("Documents/1/Pages/{}.fpage", i + 1), bytes: body.into_bytes() });
    }
    fdoc.push_str("</FixedDocument>");
    props.push_str("</Views>");
    entries.push(Entry { name: "Documents/1/FixedDocument.fdoc".into(), bytes: fdoc.into_bytes() });
    entries.push(Entry { name: "Documents/1/Views.xml".into(), bytes: props.into_bytes() });
    Ok(write(&entries, Method::Deflated, 0)?)
}
