// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use std::io::Write;

fn dwfx() -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o: zip::write::SimpleFileOptions = Default::default();
    z.start_file("Documents/1/Views.xml", o).unwrap();
    z.write_all(br#"<Views><View page="1" id="7" name="A101" scale="1" k="2" x0="0" y1="10"/></Views>"#).unwrap();
    z.start_file("Documents/1/Pages/1.fpage", o).unwrap();
    z.write_all(br#"<FixedPage><Canvas Name="A101"><Path Data="M 0,0 L 9,9" /></Canvas><Canvas Name="Markup1"><Glyphs OriginX="4" OriginY="6" UnicodeString="Check &amp; fix" /><Path Data="M 2,2 L 6,2 L 6,4 Z" /></Canvas></FixedPage>"#).unwrap();
    z.finish().unwrap().into_inner()
}

#[test]
fn markups_come_back_as_a_note_and_a_cloud_in_their_view() {
    let cmds = dwf_markup::commands(&dwfx()).unwrap();
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    assert_eq!(cmds[0].0, "text");
    assert_eq!(cmds[0].1["view"], 7);
    assert_eq!(cmds[0].1["at"], serde_json::json!([2.0, 7.0]));
    assert_eq!(cmds[0].1["text"], "Check & fix");
    assert_eq!(cmds[1].0, "revisioncloud");
    assert_eq!(cmds[1].1["points"][0], serde_json::json!([1.0, 8.0]));
    assert_eq!(cmds[1].1["points"][2], serde_json::json!([3.0, 9.0]));
}
