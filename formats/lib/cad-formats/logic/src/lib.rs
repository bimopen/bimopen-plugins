// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The DWG and DXF formats as a built-in plugin: the reader, the writer and the export format.

pub mod acis;
pub mod dxf;
pub mod dxf_write;
pub mod export;
pub mod maps;
pub mod solids;

/// Registers the DWG / DXF export format.
pub fn register() {
    bimopen_io::format::register(&export::FORMAT);
}
