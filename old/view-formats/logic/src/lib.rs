// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Print to PDF as a built-in plugin; views as SVG, PDF and images and schedules as CSV are the
//! drawing-formats plugin's.

use bimopen_io::format::FormatPlugin;
use bimopen_io::{ExportOptions, IoError, ext, print_pdf};
use bimopen_model::Document;

macro_rules! export_only {
    ($id:ident, $name:expr, $ext:expr) => {
        /// A format plugin that only exports.
        pub static $id: FormatPlugin = FormatPlugin { name: $name, extensions: $ext, open: None, import: None, save: None, export: Some(export) };
    };
}

export_only!(PDF, "PDF", &["pdf"]);

/// Registers the view formats (once).
pub fn register() {
    bimopen_io::format::register_group(&GROUP);
}

/// The plugin's formats, as Add-Ins lists them.
pub static GROUP: bimopen_io::format::FormatGroup = bimopen_io::format::FormatGroup { id: "view-formats", formats: &[&PDF] };

/// Exports a schedule, a view or a sheet in the format the name's extension says.
pub fn export(doc: &Document, name: &str, opts: &ExportOptions) -> Result<Vec<u8>, IoError> {
    match ext(name).as_str() {
        // A view or sheet as PDF is the drawing-formats plugin's; Print stays here.
        "pdf" => match &opts.print {
            Some(s) => print_pdf(doc, opts, s),
            None => Err(IoError::Unsupported(".pdf".into())),
        },
        e => Err(IoError::Unsupported(format!(".{e}"))),
    }
}
