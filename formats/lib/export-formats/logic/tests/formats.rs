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
fn report_and_gbxml() {
    let r = String::from_utf8(out("a.htm")).unwrap();
    let rooms = bimopen_room_logic::kind::rooms(&sample()).count();
    assert!(rooms > 0 && r.contains("<table>"), "{rooms}");
    let g = String::from_utf8(out("a.xml")).unwrap();
    assert_eq!(g.matches("<Space ").count(), rooms);
    assert!(g.contains("surfaceType=\"InteriorWall\"") && g.contains("surfaceType=\"ExteriorWall\"") && g.contains("surfaceType=\"Roof\""));
}

/// With `BIMOPEN_EXPORT_DIR` set, the sample in every format there, for other programs to open.
#[test]
fn files_for_other_programs() {
    let Ok(dir) = std::env::var("BIMOPEN_EXPORT_DIR") else { return };
    for e in ["htm", "xml"] {
        std::fs::write(format!("{dir}/sample.{e}"), out(&format!("sample.{e}"))).unwrap();
    }
}

#[test]
fn batch_print_makes_a_pdf_per_project_and_a_log_line_each() {
    let doc = sample();
    let bpr = write(&doc, "a.bpr", &ExportOptions::default()).unwrap();
    let job = vec![("uno.bpr".to_string(), bpr.clone()), ("rotto.bpr".to_string(), b"no".to_vec()), ("due.bpr".to_string(), bpr)];
    let done = bimopen_export_formats_logic::batch::print(&job, "", false);
    assert_eq!(done.len(), 3);
    let (name, pdf) = done[0].pdf.as_ref().expect("printed");
    assert!(name == "uno.pdf" && pdf.starts_with(b"%PDF"));
    assert!(done[1].pdf.is_err() && done[1].log.starts_with("rotto.bpr"));
    assert!(done[2].pdf.is_ok());
}
