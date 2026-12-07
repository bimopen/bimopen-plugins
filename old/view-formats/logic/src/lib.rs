// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! View formats as built-in plugins: schedules as CSV/TXT and Print to PDF; views as SVG, PDF
//! and images are the drawing-formats plugin's.

use bimopen_io::format::FormatPlugin;
use bimopen_io::{ExportOptions, IoError, ext, print_pdf};
use bimopen_model::Document;

macro_rules! export_only {
    ($id:ident, $name:expr, $ext:expr) => {
        /// A format plugin that only exports.
        pub static $id: FormatPlugin = FormatPlugin { name: $name, extensions: $ext, open: None, import: None, save: None, export: Some(export) };
    };
}

export_only!(CSV, "CSV", &["csv", "txt"]);
export_only!(PDF, "PDF", &["pdf"]);

/// Registers the view formats (once).
pub fn register() {
    bimopen_io::format::register_group(&GROUP);
}

/// The plugin's formats, as Add-Ins lists them.
pub static GROUP: bimopen_io::format::FormatGroup = bimopen_io::format::FormatGroup { id: "view-formats", formats: &[&CSV, &PDF] };

/// Exports a schedule, a view or a sheet in the format the name's extension says.
pub fn export(doc: &Document, name: &str, opts: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let r = || bimopen_regen::regen(doc);
    match ext(name).as_str() {
        "csv" | "txt" => {
            let custom = opts.custom_schedule.and_then(|id| bimopen_regen::schedule::configured(doc, &r(), id));
            match (custom, opts.schedule) {
                (Some(t), _) => Ok(t.to_text(&opts.text).into_bytes()),
                (None, Some(k)) => Ok(bimopen_regen::schedule::schedule(doc, k).to_text(&opts.text).into_bytes()),
                (None, None) => Err(IoError::Other(bimopen_i18n::tr("nessun abaco da esportare").into())),
            }
        }
        // A view or sheet as PDF is the drawing-formats plugin's; Print stays here.
        "pdf" => match &opts.print {
            Some(s) => print_pdf(doc, opts, s),
            None => Err(IoError::Unsupported(".pdf".into())),
        },
        e => Err(IoError::Unsupported(format!(".{e}"))),
    }
}
