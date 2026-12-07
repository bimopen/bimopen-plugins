// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The IFC format as a built-in plugin: STEP reading, IFC geometry and the IFC4 writer.

pub mod ifc_file;
pub mod ifc_geom;
pub mod ifc_map;
pub mod ifc_map_structure;
pub mod ifc_read;
pub use bimopen_step_file as ifc_step;
pub mod ifc_write;
