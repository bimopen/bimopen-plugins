// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ACIS SAT: the 3D view as one body, a lump per element, in millimetres.

use bimopen_cad_logic::acis::body;
use bimopen_cad_logic::solids::parts;
use bimopen_geom::V3;
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;

/// The 3D view of `eo` as a SAT file.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let lumps: Vec<Vec<[V3; 3]>> =
        parts(doc, eo).into_iter().map(|p| p.tris.into_iter().map(|t| t.map(|v| V3::new(v.x * 1000.0, v.y * 1000.0, v.z * 1000.0))).collect()).collect();
    Ok(body(&lumps).to_sat_string().into_bytes())
}
