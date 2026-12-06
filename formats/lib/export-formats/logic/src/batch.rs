// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! "Batch Print": a job of projects, each printed to a PDF with its own saved print settings,
//! in the job's order; the views of a named view/sheet set (else every sheet, else every
//! level's plan); a log line each.

use bimopen_io::ExportOptions;
use bimopen_model::ElementId;

/// One project's result: the PDF's name and bytes, or why it failed; and its log line.
pub struct Printed {
    /// The PDF, or why it failed.
    pub pdf: Result<(String, Vec<u8>), String>,
    /// The log line.
    pub log: String,
}

/// Prints each `(file name, bytes)` of the job: the view/sheet set named `set` of each project
/// (else its sheets, else its plans), `reverse` for the reverse order.
pub fn print(job: &[(String, Vec<u8>)], set: &str, reverse: bool) -> Vec<Printed> {
    job.iter()
        .map(|(name, bytes)| {
            let stem = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("project").to_string();
            let pdf = bimopen_io::read(bytes, name).map_err(|e| e.to_string()).and_then(|doc| {
                let items: Vec<ElementId> = match doc.documentation.view_sets.iter().find(|s| !set.trim().is_empty() && s.0.eq_ignore_ascii_case(set.trim())) {
                    Some(s) => s.1.clone(),
                    None => doc.sheets().map(|s| s.0).collect(),
                };
                let items = if items.is_empty() { doc.levels().iter().map(|l| l.0).collect() } else { items };
                if items.is_empty() {
                    return Err(bimopen_i18n::tr("nessuna vista o tavola da stampare").to_string());
                }
                let n = items.len();
                let eo = ExportOptions { print: Some(doc.documentation.print.clone()), items, reverse, ..Default::default() };
                bimopen_io::write(&doc, &format!("{stem}.pdf"), &eo).map(|b| (format!("{stem}.pdf"), b, n)).map_err(|e| e.to_string())
            });
            match pdf {
                Ok((file, b, n)) => Printed {
                    log: bimopen_i18n::trf("{file}: {n} viste/tavole stampate in {pdf}", &[("file", name), ("n", &n), ("pdf", &file)]),
                    pdf: Ok((file, b)),
                },
                Err(e) => Printed { log: bimopen_i18n::trf("{file}: errore: {e}", &[("file", name), ("e", &e)]), pdf: Err(e) },
            }
        })
        .collect()
}
