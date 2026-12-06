// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DGN (2D, version 7 elements): the chosen view's lines, line strings, shapes and texts, one
//! level per CAD layer, colours in the file's own colour table; master unit metre, sub unit
//! millimetre, 10 positional units per millimetre.

use crate::views::{arc_points, chosen, drawn, layer};
use bimopen_geom::V2;
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;
use bimopen_regen::plan::Prim;

/// Positional units per metre.
const UOR: f64 = 10_000.0;

/// A 32-bit integer in the file's word order (high word first, each word little-endian).
fn i32w(v: i32) -> [u8; 4] {
    let b = v.to_le_bytes();
    [b[2], b[3], b[0], b[1]]
}

fn uor(p: V2) -> (i32, i32) {
    ((p.x * UOR).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32, (p.y * UOR).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32)
}

/// An element: type, level, colour and its body after the 36 header bytes.
fn element(ty: u8, level: u8, color: u8, pts: &[(i32, i32)], body: &[u8]) -> Vec<u8> {
    let mut e = vec![0u8; 36];
    e.extend_from_slice(body);
    if e.len() % 2 == 1 {
        e.push(0);
    }
    let words = e.len() / 2;
    e[0] = level.clamp(1, 63);
    e[1] = ty;
    e[2..4].copy_from_slice(&((words - 2) as u16).to_le_bytes());
    let (mut lo, mut hi) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
    for p in pts {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    }
    if pts.is_empty() {
        (lo, hi) = ((0, 0), (0, 0));
    }
    for (i, v) in [lo.0, lo.1, 0, hi.0, hi.1, 0].into_iter().enumerate() {
        e[4 + i * 4..8 + i * 4].copy_from_slice(&i32w(v ^ i32::MIN));
    }
    e[30..32].copy_from_slice(&((words - 16) as u16).to_le_bytes());
    e[35] = color;
    e
}

fn points(pts: &[(i32, i32)]) -> Vec<u8> {
    pts.iter().flat_map(|p| i32w(p.0).into_iter().chain(i32w(p.1))).collect()
}

/// The design file's control block: 2D, metres and millimetres.
fn tcb() -> Vec<u8> {
    let mut e = vec![0u8; 1536];
    e[0] = 8;
    e[1] = 9;
    e[2..4].copy_from_slice(&766u16.to_le_bytes());
    e[1112..1116].copy_from_slice(&i32w(1000));
    e[1116..1120].copy_from_slice(&i32w(10));
    e[1120..1122].copy_from_slice(b"m ");
    e[1122..1124].copy_from_slice(b"mm");
    e
}

/// The colour table element: index 0 the background, then `colors`.
fn color_table(colors: &[[u8; 3]]) -> Vec<u8> {
    let mut body = vec![0u8; 2 + 256 * 3];
    body[2..5].copy_from_slice(&[255, 255, 255]);
    for (i, c) in colors.iter().take(254).enumerate() {
        body[2 + (i + 1) * 3..5 + (i + 1) * 3].copy_from_slice(c);
    }
    element(5, 1, 0, &[], &body)
}

/// The chosen view as a DGN.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let v = chosen(doc, eo)?;
    let mut levels: Vec<String> = Vec::new();
    let mut colors: Vec<[u8; 3]> = Vec::new();
    let mut els: Vec<Vec<u8>> = Vec::new();
    for it in drawn(&v.dl) {
        let (name, c) = layer(doc, &v.dl, it);
        let level = match levels.iter().position(|l| *l == name) {
            Some(i) => i,
            None => {
                levels.push(name);
                levels.len() - 1
            }
        } % 63
            + 1;
        let color = match colors.iter().position(|x| *x == c) {
            Some(i) => i + 1,
            None if colors.len() < 254 => {
                colors.push(c);
                colors.len()
            }
            None => 1,
        } as u8;
        let mut strings = |pts: Vec<V2>, closed: bool| {
            let mut p: Vec<(i32, i32)> = pts.into_iter().map(uor).collect();
            if closed && p.len() > 2 && p.first() != p.last() {
                p.push(p[0]);
            }
            if p.len() == 2 {
                els.push(element(3, level as u8, color, &p, &points(&p)));
                return;
            }
            // At most 101 vertices an element; long strings go on in the next one.
            let mut a = 0;
            while a + 1 < p.len() {
                let b = (a + 101).min(p.len());
                let part = &p[a..b];
                let mut body = (part.len() as u16).to_le_bytes().to_vec();
                body.extend(points(part));
                els.push(element(if closed && a == 0 && b == p.len() { 6 } else { 4 }, level as u8, color, part, &body));
                a = b - 1;
            }
        };
        match &it.prim {
            Prim::Line(a, b) => strings(vec![*a, *b], false),
            Prim::Polyline { pts, closed } => strings(pts.clone(), *closed),
            Prim::Fill(pts) => strings(pts.clone(), true),
            Prim::Arc { c, r, a0, a1 } => strings(arc_points(*c, *r, *a0, *a1), false),
            Prim::Circle { c, r } => strings(arc_points(*c, *r, 0.0, std::f64::consts::TAU), true),
            Prim::Text { p, height, text, angle, .. } => {
                let chars: Vec<u8> = text.chars().take(255).map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
                if chars.is_empty() {
                    continue;
                }
                let o = uor(*p);
                let mult = (height * UOR * 1000.0 / 6.0).round() as i32;
                let mut body = vec![0u8, 0];
                body.extend(i32w(mult));
                body.extend(i32w(mult));
                body.extend(i32w((angle.to_degrees() * 360_000.0).round() as i32));
                body.extend(points(&[o]));
                body.push(chars.len() as u8);
                body.push(0);
                body.extend(&chars);
                els.push(element(17, level as u8, color, &[o], &body));
            }
            Prim::Image { .. } => {}
        }
    }
    let mut out = tcb();
    out.extend(color_table(&colors));
    els.into_iter().for_each(|e| out.extend(e));
    out.extend_from_slice(&[0xFF, 0xFF]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_element_has_its_type_size_and_points() {
        let p = [(10, 20), (-30, 40)];
        let e = element(3, 2, 5, &p, &points(&p));
        assert_eq!((e[0], e[1], e.len()), (2, 3, 52));
        assert_eq!(u16::from_le_bytes([e[2], e[3]]) as usize, e.len() / 2 - 2);
        assert_eq!(&e[36..40], &i32w(10));
        assert_eq!(i32w(0x0102_0304), [0x02, 0x01, 0x04, 0x03]);
    }
}
