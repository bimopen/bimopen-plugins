// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The room/area report as a format plugin; the other exports are external plugins (mesh-formats,
//! drawing-formats, gbxml-format).

pub mod batch;
pub mod cmd;
pub mod html;
pub mod report;

use bimopen_io::format::FormatPlugin;

macro_rules! export_only {
    ($id:ident, $name:expr, $ext:expr, $f:path) => {
        /// A format plugin that only exports.
        pub static $id: FormatPlugin = FormatPlugin { name: $name, extensions: $ext, open: None, import: None, save: None, export: Some($f) };
    };
}

export_only!(REPORT, "Rapporto locali/aree", &["htm"], report::export);

/// Registers every export format (once).
pub fn register() {
    bimopen_engine::register_commands(&cmd::Commands);
    bimopen_io::format::register_group(&GROUP);
}

/// The plugin's formats, as Add-Ins lists them.
pub static GROUP: bimopen_io::format::FormatGroup = bimopen_io::format::FormatGroup { id: "export-formats", formats: &[&REPORT] };

/// An I/O error from a message.
pub(crate) fn err(m: impl Into<String>) -> bimopen_io::IoError {
    bimopen_io::IoError::Other(m.into())
}
