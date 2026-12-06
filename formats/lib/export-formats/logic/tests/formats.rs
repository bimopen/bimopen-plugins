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
fn obj_and_stl_hold_the_model_triangles() {
    let obj = String::from_utf8(out("a.obj")).unwrap();
    let faces = obj.lines().filter(|l| l.starts_with("f ")).count();
    assert!(faces > 100 && obj.lines().any(|l| l.starts_with("g ")) && obj.contains("usemtl"));
    let stl = out("a.stl");
    let n = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert_eq!(stl.len(), 84 + 50 * n);
    assert_eq!(n, faces);
}

#[test]
fn step_is_a_complete_exchange_file() {
    let s = String::from_utf8(out("a.stp")).unwrap();
    assert!(s.starts_with("ISO-10303-21;") && s.trim_end().ends_with("END-ISO-10303-21;"));
    assert!(s.matches("FACETED_BREP(").count() > 5 && s.contains("FACETED_BREP_SHAPE_REPRESENTATION"));
    // Every reference points to an entity defined.
    let defined: std::collections::HashSet<&str> = s.lines().filter_map(|l| l.strip_prefix('#')).filter_map(|l| l.split('=').next()).collect();
    for l in s.lines().filter(|l| l.starts_with('#')) {
        for r in l.split('#').skip(2) {
            let id: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
            assert!(defined.contains(id.as_str()), "#{id} in {l}");
        }
    }
}

#[test]
fn sat_parses_back() {
    let s = String::from_utf8(out("a.sat")).unwrap();
    let doc = acadrust::entities::acis::SatDocument::parse(&s).expect("parses");
    assert!(doc.records.iter().filter(|r| r.entity_type == "face").count() > 100);
}

#[test]
fn fbx_nodes_chain_to_the_end() {
    let b = out("a.fbx");
    assert!(b.starts_with(b"Kaydara FBX Binary  \0"));
    let mut at = 27;
    let mut names = Vec::new();
    loop {
        let end = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        if end == 0 {
            break;
        }
        let l = b[at + 12] as usize;
        names.push(String::from_utf8(b[at + 13..at + 13 + l].to_vec()).unwrap());
        at = end;
    }
    assert_eq!(names, ["FBXHeaderExtension", "GlobalSettings", "Definitions", "Objects", "Connections"]);
}

#[test]
fn dgn_elements_walk_to_the_end_marker() {
    let b = out("a.dgn");
    assert_eq!(&b[0..4], &[8, 9, 0xFE, 2]);
    let (mut at, mut lines, mut texts) = (0, 0, 0);
    while !(b[at] == 0xFF && b[at + 1] == 0xFF) {
        let words = u16::from_le_bytes([b[at + 2], b[at + 3]]) as usize + 2;
        match b[at + 1] & 0x7F {
            3 | 4 | 6 => lines += 1,
            17 => texts += 1,
            _ => {}
        }
        at += words * 2;
    }
    assert_eq!(at + 2, b.len());
    assert!(lines > 20 && texts > 0, "{lines} {texts}");
}

#[test]
fn dwfx_is_a_fixed_document_with_a_page_per_view() {
    let b = out("a.dwfx");
    let names = bimopen_io::zip::names(&b).unwrap();
    assert!(names.contains(&"[Content_Types].xml".to_string()) && names.contains(&"FixedDocumentSequence.fdseq".to_string()));
    let pages = names.iter().filter(|n| n.ends_with(".fpage")).count();
    let doc = sample();
    assert_eq!(pages, doc.levels().len() + doc.section_views().count() + doc.sheets().count());
    let entries = bimopen_io::zip::read(&b).unwrap();
    let p1 = entries.iter().find(|e| e.name.ends_with("/1.fpage")).unwrap();
    let x = String::from_utf8(p1.bytes.clone()).unwrap();
    assert!(x.contains("<Canvas Name=\"L_A_WALL\"") && x.contains("<Path"));
}

#[test]
fn html_report_and_gbxml() {
    let h = String::from_utf8(out("a.html")).unwrap();
    assert!(h.contains("<nav>") && h.matches("<svg").count() >= sample().levels().len());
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
    for e in ["obj", "stl", "stp", "sat", "fbx", "dgn", "dwfx", "html", "htm", "xml"] {
        std::fs::write(format!("{dir}/sample.{e}"), out(&format!("sample.{e}"))).unwrap();
    }
}

fn dxf(doc: &bimopen_model::Document, opts: &ExportOptions) -> acadrust::CadDocument {
    let b = write(doc, "a.dxf", opts).unwrap();
    acadrust::DxfReader::from_reader(std::io::Cursor::new(b)).unwrap().read().unwrap()
}

#[test]
fn cad_options_linetype_scale_text_and_room_polylines() {
    let doc = sample();
    let level = doc.levels()[0].0;
    let scale = doc.view_props(Some(level)).scale.max(1) as f64;
    let args = serde_json::json!({ "linetype_scale": "modelspace", "text": "editable", "room_polylines": true });
    let d = dxf(&doc, &ExportOptions { level: Some(level), args, ..Default::default() });
    assert_eq!((d.header.linetype_scale, d.header.paper_space_linetype_scaling), (scale, false));
    let ents: Vec<_> = d.entities().collect();
    assert!(ents.iter().any(|e| matches!(e, acadrust::EntityType::MText(_))));
    assert!(!ents.iter().any(|e| matches!(e, acadrust::EntityType::Text(_))));
    let room_lines =
        |d: &acadrust::CadDocument| d.entities().filter(|e| matches!(e, acadrust::EntityType::LwPolyline(_)) && e.common().layer == "A-AREA-IDEN").count();
    let plain = dxf(&doc, &ExportOptions { level: Some(level), ..Default::default() });
    assert!(room_lines(&d) > room_lines(&plain), "{} {}", room_lines(&d), room_lines(&plain));
    assert!(plain.header.paper_space_linetype_scaling && plain.entities().any(|e| matches!(e, acadrust::EntityType::Text(_))));
}

#[test]
fn a_3d_view_goes_to_cad_as_faces_or_acis_solids() {
    let doc = sample();
    let cam = bimopen_io::view_3d_camera(&doc, None);
    let faces = dxf(&doc, &ExportOptions { view3d: Some(cam), ..Default::default() });
    assert!(faces.entities().filter(|e| matches!(e, acadrust::EntityType::Face3D(_))).count() > 100);
    let solids = dxf(&doc, &ExportOptions { view3d: Some(cam), args: serde_json::json!({ "solids": "acis" }), ..Default::default() });
    let n = solids.entities().filter(|e| matches!(e, acadrust::EntityType::Solid3D(s) if s.has_acis_data())).count();
    assert!(n > 5, "{n}");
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
