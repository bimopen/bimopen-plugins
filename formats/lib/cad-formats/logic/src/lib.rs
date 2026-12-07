// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The DWG and DXF formats as a built-in plugin: the reader, the writer and the export format.

pub use bimopen_acis as acis;
pub mod dxf;
pub use bimopen_dxf_write as dxf_write;
#[cfg(test)]
mod dxf_write_tests;
pub mod export;
pub mod maps;
pub mod solids;

/// Registers the DWG / DXF export format.
pub fn register() {
    bimopen_io::format::register_group(&GROUP);
}

/// The plugin's formats, as Add-Ins lists them.
pub static GROUP: bimopen_io::format::FormatGroup = bimopen_io::format::FormatGroup { id: "cad-formats", formats: &[&export::FORMAT] };
