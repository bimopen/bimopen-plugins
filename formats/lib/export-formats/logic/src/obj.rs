// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! OBJ: the 3D view as Wavefront text, one group per element, `usemtl` by material; metres,
//! Z up.

use bimopen_cad_logic::solids::{ident, indexed, parts};
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;
use std::fmt::Write;

/// The 3D view of `eo` as an OBJ file.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let mut s = String::from("# BIMopen\n");
    let mut base = 1usize;
    for p in parts(doc, eo) {
        let (pts, idx) = indexed(&p.tris);
        let _ = writeln!(s, "g {}_{}\nusemtl {}", ident(&p.category), p.id.0, ident(&p.material));
        for v in &pts {
            let _ = writeln!(s, "v {} {} {}", v.x, v.y, v.z);
        }
        for t in idx {
            let _ = writeln!(s, "f {} {} {}", t[0] + base, t[1] + base, t[2] + base);
        }
        base += pts.len();
    }
    Ok(s.into_bytes())
}
