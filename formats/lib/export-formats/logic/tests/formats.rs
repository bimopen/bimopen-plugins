// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every export format of the plugin writes the sample project through `bimopen_io::write`.

use bimopen_io::{ExportOptions, write};

fn sample() -> bimopen_model::Document {
    bimopen_i18n::set_lang(bimopen_i18n::Lang::It);
    bimopen_kinds::sample().doc
}

fn out(name: &str) -> Vec<u8> {
    write(&sample(), name, &ExportOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn the_room_and_area_report() {
    let r = String::from_utf8(out("a.htm")).unwrap();
    let rooms = bimopen_room_logic::kind::rooms(&sample()).count();
    assert!(rooms > 0 && r.contains("<table>"), "{rooms}");
}

/// With `BIMOPEN_EXPORT_DIR` set, the sample in every format there, for other programs to open.
#[test]
fn files_for_other_programs() {
    let Ok(dir) = std::env::var("BIMOPEN_EXPORT_DIR") else { return };
    for e in ["htm"] {
        std::fs::write(format!("{dir}/sample.{e}"), out(&format!("sample.{e}"))).unwrap();
    }
}

/// Each project of the job gets a log line; with no plugin writing PDF loaded here (the UI test
/// loads drawing-formats and prints), a readable project fails on the format, a broken one on reading.
#[test]
fn batch_print_logs_a_line_per_project() {
    let doc = sample();
    let bpr = write(&doc, "a.bpr", &ExportOptions::default()).unwrap();
    let job = vec![("uno.bpr".to_string(), bpr), ("rotto.bpr".to_string(), b"no".to_vec())];
    let done = bimopen_export_formats_logic::batch::print(&job, "", false);
    assert_eq!(done.len(), 2);
    assert!(done[0].pdf.as_ref().is_err_and(|e| e.contains(".pdf")) && done[0].log.starts_with("uno.bpr"));
    assert!(done[1].pdf.is_err() && done[1].log.starts_with("rotto.bpr"));
}
