// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DWG and DXF: the chosen sheet, section or plan (or a 3D view's parts) with the export settings.

use crate::View;
use bimopen_dxf_write::{CadFormat, CadLayerOf, CadSettings, Solid, WriteOptions, write, write_3d};
use bimopen_geom::V2;
use bimopen_kernel::display::{Item, Prim};
use serde_json::Value;

/// A 2D view as DWG or DXF (`ext`): `o` the export's options (its `args`: the settings, `only`,
/// `window`), `map` the project's export layers, `shared` the shared coordinates (dx, dy, angle).
pub fn export(ext: &str, mut v: View, o: &Value, map: Option<&Value>, shared: Option<(V2, f64)>) -> Result<Vec<u8>, String> {
    let format = CadFormat::from_extension(ext).ok_or_else(|| format!(".{ext}"))?;
    let cad = CadSettings::from_args(&o["args"]);
    let plan = o["sheets"].as_array().is_none_or(|s| s.is_empty()) && o["section"].is_null();
    // Part of the view: only the elements chosen.
    let keep: Vec<bool> =
        v.dl.items
            .iter()
            .map(|it| {
                let only = o["args"]["only"].as_array().is_none_or(|ids| it.id.is_some_and(|i| ids.iter().any(|x| x.as_u64() == Some(i.0))));
                // «Visible part of current window»: the items reaching into the window (model coordinates).
                let window = match serde_json::from_value::<[[f64; 2]; 2]>(o["args"]["window"].clone()) {
                    Ok([lo, hi]) => {
                        let inside = |p: &V2| p.x >= lo[0] && p.x <= hi[0] && p.y >= lo[1] && p.y <= hi[1];
                        match &it.prim {
                            Prim::Line(a, b) => inside(a) || inside(b),
                            Prim::Polyline { pts, .. } | Prim::Fill(pts) => pts.iter().any(inside),
                            Prim::Arc { c, .. } | Prim::Circle { c, .. } | Prim::Text { p: c, .. } => inside(c),
                            _ => true,
                        }
                    }
                    Err(_) => true,
                };
                only && window
            })
            .collect();
    let mut k = keep.iter();
    v.dl.items.retain(|_| *k.next().unwrap_or(&true));
    let mut k = keep.iter();
    v.meta.retain(|_| *k.next().unwrap_or(&true));
    let mut w = WriteOptions::new(format, cad.version, cad.unit);
    w.ltscale = cad.line_scale.header(v.scale);
    w.mtext = cad.mtext;
    w.layers = cad.layers;
    w.aci = cad.aci;
    if cad.shared && plan {
        w.transform = shared;
    }
    let base = v.dl.items.as_ptr() as usize;
    let meta = |it: &Item| &v.meta[(it as *const Item as usize - base) / std::mem::size_of::<Item>()];
    let color = |it: &Item| meta(it).rgb;
    // The phase status as the layer's suffix: a demolished wall on "A-WALL-DEMO".
    let layer = |it: &Item| {
        let m = meta(it);
        let suffix = if cad.phase_layers { m.phase.as_str() } else { "" };
        CadLayerOf { name: format!("{}{suffix}", m.layer(map, it)), color: m.rgb }
    };
    write(&v.dl, &w, &layer, &color)
}

/// A 3D view's parts as DWG or DXF (`ext`), at the view's `scale`.
pub fn export_3d(ext: &str, parts: &[crate::Part3], o: &Value, scale: f64) -> Result<Vec<u8>, String> {
    let format = CadFormat::from_extension(ext).ok_or_else(|| format!(".{ext}"))?;
    let cad = CadSettings::from_args(&o["args"]);
    let mut w = WriteOptions::new(format, cad.version, cad.unit);
    w.aci = cad.aci;
    w.ltscale = cad.line_scale.header(scale);
    let solids: Vec<Solid> = parts.iter().map(|p| Solid { category: p.category.clone(), color: p.color, tris: p.tris.clone() }).collect();
    write_3d(&solids, &w, cad.solids)
}
