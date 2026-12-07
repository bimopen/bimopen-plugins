// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The DWG and DXF reader of Import and Link CAD, the export layers and settings (the export
//! itself: the external drawing-formats plugin).

pub use bimopen_acis as acis;
pub mod dxf;
pub use bimopen_dxf_write as dxf_write;
#[cfg(test)]
mod dxf_write_tests;
pub mod export;
pub mod maps;

/// Registers nothing: the DWG/DXF export is the external drawing-formats plugin.
pub fn register() {}
