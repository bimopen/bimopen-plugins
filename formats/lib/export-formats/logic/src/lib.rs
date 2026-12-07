// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Export formats as format plugins: 3D (OBJ, STL, STEP, SAT, FBX), 2D (DGN, DWFx), web pages
//! (HTML views, room/area report) and energy analysis (gbXML).

pub mod batch;
pub mod cmd;
pub mod dgn;
pub mod dwfx;
pub mod fbx;
pub mod gbxml;
pub mod html;
pub mod obj;
pub mod report;
pub mod sat;
pub mod step;
pub mod stl;
pub mod views;

use bimopen_io::format::FormatPlugin;

macro_rules! export_only {
    ($id:ident, $name:expr, $ext:expr, $f:path) => {
        /// A format plugin that only exports.
        pub static $id: FormatPlugin = FormatPlugin { name: $name, extensions: $ext, open: None, import: None, save: None, export: Some($f) };
    };
}

export_only!(OBJ, "OBJ", &["obj"], obj::export);
export_only!(STL, "STL", &["stl"], stl::export);
export_only!(STEP, "STEP", &["stp", "step"], step::export);
export_only!(SAT, "ACIS (SAT)", &["sat"], sat::export);
export_only!(FBX, "FBX", &["fbx"], fbx::export);
export_only!(DGN, "DGN", &["dgn"], dgn::export);
export_only!(DWFX, "DWFx", &["dwfx"], dwfx::export);
export_only!(HTML, "HTML", &["html"], html::export);
export_only!(REPORT, "Rapporto locali/aree", &["htm"], report::export);
export_only!(GBXML, "gbXML", &["xml", "gbxml"], gbxml::export);

/// Registers every export format (once).
pub fn register() {
    bimopen_engine::register_commands(&cmd::Commands);
    bimopen_io::format::register_group(&GROUP);
}

/// The plugin's formats, as Add-Ins lists them.
pub static GROUP: bimopen_io::format::FormatGroup =
    bimopen_io::format::FormatGroup { id: "export-formats", formats: &[&OBJ, &STL, &STEP, &SAT, &FBX, &DGN, &DWFX, &HTML, &REPORT, &GBXML] };

/// An I/O error from a message.
pub(crate) fn err(m: impl Into<String>) -> bimopen_io::IoError {
    bimopen_io::IoError::Other(m.into())
}
