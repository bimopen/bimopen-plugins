// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Room/area report: a web page per project with each level's plan, its rooms (number, name,
//! area, perimeter, volume) and its areas by scheme, with totals.

use crate::html::{esc, head, inline_svg};
use bimopen_area::AreaData;
use bimopen_i18n::tr;
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;
use std::fmt::Write;

fn table(s: &mut String, heads: &[&'static str], rows: &[Vec<String>], total: f64) {
    s.push_str("<table><tr>");
    for h in heads {
        let _ = write!(s, "<th>{}</th>", esc(tr(h)));
    }
    s.push_str("</tr>");
    for r in rows {
        s.push_str("<tr>");
        for (i, c) in r.iter().enumerate() {
            let _ = write!(s, "<td{}>{}</td>", if i >= 2 { " class=\"n\"" } else { "" }, esc(c));
        }
        s.push_str("</tr>");
    }
    let _ = write!(s, "<tr><th colspan=\"2\">{}</th><th class=\"n\">{total:.2}</th></tr></table>", esc(tr("Totale")));
}

/// The rooms and areas of the level `eo` names (every level when none) as a report page.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let r = bimopen_regen::regen(doc);
    let rooms = bimopen_room_logic::regen::rooms_of(&r);
    let areas = bimopen_area_logic::regen::areas_of(&r);
    let title = format!("{} — {}", if doc.info.name.trim().is_empty() { "BIMopen" } else { doc.info.name.trim() }, tr("Rapporto locali/aree"));
    let mut s = head(&title);
    let levels: Vec<_> = doc.levels().into_iter().filter(|l| eo.level.is_none_or(|x| x == l.0)).collect();
    for (lid, _) in levels {
        let mut rr: Vec<Vec<String>> = Vec::new();
        let mut total = 0.0;
        for (id, room) in bimopen_room_logic::kind::rooms(doc).filter(|(_, x)| x.level == lid) {
            let Some(g) = rooms.get(&id) else { continue };
            total += g.area();
            rr.push(vec![room.number.clone(), room.name.clone(), format!("{:.2}", g.area()), format!("{:.2}", g.perimeter()), format!("{:.2}", g.volume())]);
        }
        let mut ar: Vec<(String, Vec<String>, f64)> = Vec::new();
        for e in doc.elements() {
            let Some(AreaData::Area(a)) = bimopen_area_logic::kind::data(e) else { continue };
            let Some(g) = areas.get(&e.id).filter(|_| a.level == lid) else { continue };
            ar.push((doc.type_name(a.scheme), vec![a.number.clone(), a.name.clone(), format!("{:.2}", g.area()), format!("{:.2}", g.perimeter())], g.area()));
        }
        if rr.is_empty() && ar.is_empty() {
            continue;
        }
        let _ = writeln!(s, "<h2>{}</h2>", esc(&doc.type_name(lid)));
        let dl = bimopen_regen::plan::plan(doc, &r, lid);
        s.push_str(&inline_svg(&dl, doc.view_props(Some(lid)).scale.max(1) as f64, &doc.type_name(lid)));
        if !rr.is_empty() {
            let _ = write!(s, "<h3>{}</h3>", esc(tr("Locali")));
            table(&mut s, &["Numero", "Nome", "Area (m²)", "Perimetro (m)", "Volume (m³)"], &rr, total);
        }
        let mut schemes: Vec<String> = ar.iter().map(|a| a.0.clone()).collect();
        schemes.dedup();
        for sc in schemes {
            let rows: Vec<Vec<String>> = ar.iter().filter(|a| a.0 == sc).map(|a| a.1.clone()).collect();
            let t: f64 = ar.iter().filter(|a| a.0 == sc).map(|a| a.2).sum();
            let _ = write!(s, "<h3>{} — {}</h3>", esc(tr("Aree")), esc(&sc));
            table(&mut s, &["Numero", "Nome", "Area (m²)", "Perimetro (m)"], &rows, t);
        }
    }
    s.push_str("</body></html>\n");
    Ok(s.into_bytes())
}
