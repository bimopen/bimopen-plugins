// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! "Export CAD Formats": the open plan, section or sheet as a DWG or DXF, one layer per
//! category; the `export` command's `.dxf` and `.dwg`.

use bimopen_model::{Category, Document};
use bimopen_regen::plan::{Item, Pen, Prim};

pub use bimopen_dxf_write::{CadSettings, LineScale};

/// The project's export layers, kept with it: category key → layer name.
pub const LAYER_MAP: &str = "cad_export_layers";

/// The project's saved export setups: name → export layers.
pub const LAYER_SETUPS: &str = "cad_export_setups";

/// A category's key in the export layers.
pub fn category_key(c: Category) -> String {
    match c {
        Category::Kind(k) => k.to_string(),
        c => format!("{c:?}"),
    }
}

/// The layer of an item: the project's export layers, else by its category (the usual AIA
/// names).
pub fn cad_layer(doc: &Document, it: &Item) -> String {
    let e = it.id.and_then(|id| doc.get(id));
    let cat = e.map(|e| e.category(doc)).map(|c| (category_key(c), c.label()));
    let style = e.filter(|e| e.category(doc) == Category::ModelLine).and_then(|e| e.type_id()).map(|t| doc.type_name(t));
    bimopen_cad_layers::cad_layer(
        doc.extras.get(LAYER_MAP),
        cat.as_ref().map(|(k, l)| (k.as_str(), *l)),
        style.as_deref(),
        it.pen == Pen::Cut,
        matches!(it.prim, Prim::Text { .. }),
        matches!(it.pen, Pen::Grid),
    )
}

/// A category's layer by the usual AIA names (discipline, major group, minor group).
pub fn aia_layer(cat: Category) -> String {
    bimopen_cad_layers::aia_layer(&category_key(cat), cat.label())
}

pub use bimopen_cad_layers::{LayerStandard, ascii_layer};
