// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The views a 2D or web export draws, as display lists, and each item's layer and colour.

use bimopen_io::{ExportOptions, IoError};
use bimopen_model::{Document, ElementId};
use bimopen_regen::plan::{DisplayList, Item};
use bimopen_render::Theme;

/// A view drawn: its name, display list and scale (1:n; sheets 1).
pub struct View {
    /// The view, sheet or level.
    pub id: ElementId,
    /// Its name.
    pub name: String,
    /// What it draws.
    pub dl: DisplayList,
    /// Its scale (1:n).
    pub scale: f64,
}

fn sheet(doc: &Document, r: &bimopen_regen::Regen, id: ElementId) -> View {
    View { id, name: doc.type_name(id), dl: bimopen_regen::sheet::sheet_for_print(doc, r, id, None), scale: 1.0 }
}

fn section(doc: &Document, r: &bimopen_regen::Regen, id: ElementId) -> View {
    View { id, name: doc.type_name(id), dl: bimopen_regen::section::view_for_print(doc, r, id), scale: doc.view_props(Some(id)).scale.max(1) as f64 }
}

fn plan(doc: &Document, r: &bimopen_regen::Regen, id: ElementId) -> View {
    View { id, name: doc.type_name(id), dl: bimopen_regen::plan::plan(doc, r, id), scale: doc.view_props(Some(id)).scale.max(1) as f64 }
}

/// The one view `eo` names: its first sheet, else its section, else its level's plan (the
/// lowest level when none).
pub fn chosen(doc: &Document, eo: &ExportOptions) -> Result<View, IoError> {
    let r = bimopen_regen::regen(doc);
    if let Some(&id) = eo.sheets.first() {
        return Ok(sheet(doc, &r, id));
    }
    if let Some(id) = eo.section {
        return Ok(section(doc, &r, id));
    }
    let level = eo.level.or_else(|| doc.levels().first().map(|l| l.0)).ok_or_else(|| crate::err(bimopen_i18n::tr("il progetto non ha livelli")))?;
    Ok(plan(doc, &r, level))
}

/// The views `eo` names (its sheets, else its section or level), else every level's plan,
/// section and sheet of the project.
pub fn all(doc: &Document, eo: &ExportOptions) -> Vec<View> {
    let r = bimopen_regen::regen(doc);
    if !eo.sheets.is_empty() {
        return eo.sheets.iter().map(|&id| sheet(doc, &r, id)).collect();
    }
    if let Some(id) = eo.section {
        return vec![section(doc, &r, id)];
    }
    if let Some(id) = eo.level {
        return vec![plan(doc, &r, id)];
    }
    let mut v: Vec<View> = doc.levels().iter().map(|l| plan(doc, &r, l.0)).collect();
    v.extend(doc.section_views().map(|(id, _)| section(doc, &r, id)));
    v.extend(doc.sheets().map(|(id, _)| sheet(doc, &r, id)));
    v
}

/// An item's layer (by category) and colour, as the CAD export names them.
pub fn layer(doc: &Document, dl: &DisplayList, it: &Item) -> (String, [u8; 3]) {
    let c = bimopen_render::style::item_style(it, Theme::Light, dl.pens_of(it)).rgba;
    (bimopen_cad_logic::export::cad_layer(doc, it), [c[0], c[1], c[2]])
}

/// The plain items a drawing exports (no pick or region helpers).
pub fn drawn(dl: &DisplayList) -> impl Iterator<Item = &Item> {
    dl.items.iter().filter(|it| !matches!(it.pen, bimopen_regen::plan::Pen::Hit | bimopen_regen::plan::Pen::Region))
}

/// Points along an arc, counter-clockwise from `a0` to `a1`.
pub fn arc_points(c: bimopen_geom::V2, r: f64, a0: f64, mut a1: f64) -> Vec<bimopen_geom::V2> {
    while a1 <= a0 {
        a1 += std::f64::consts::TAU;
    }
    let n = (((a1 - a0) / std::f64::consts::TAU) * 48.0).ceil().max(2.0) as usize;
    (0..=n).map(|i| a0 + (a1 - a0) * i as f64 / n as f64).map(|a| c + bimopen_geom::V2::new(a.cos() * r, a.sin() * r)).collect()
}
