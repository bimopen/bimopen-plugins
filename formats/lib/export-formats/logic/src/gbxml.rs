// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! gbXML: rooms as the energy model's spaces, grouped by department into zones, each with its
//! closed shell; their boundaries as surfaces typed by what lies on each side (interior or
//! exterior wall, slab on grade or interior floor, ceiling or roof); SI units.

use crate::html::esc;
use bimopen_geom::{V2, V3};
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;
use std::fmt::Write;

fn poly(s: &mut String, pts: &[V3]) {
    s.push_str("<PolyLoop>");
    for p in pts {
        let _ = write!(
            s,
            "<CartesianPoint><Coordinate>{:.4}</Coordinate><Coordinate>{:.4}</Coordinate><Coordinate>{:.4}</Coordinate></CartesianPoint>",
            p.x, p.y, p.z
        );
    }
    s.push_str("</PolyLoop>");
}

fn key(a: V2) -> (i64, i64) {
    ((a.x * 1000.0).round() as i64, (a.y * 1000.0).round() as i64)
}

/// A surface: type, the spaces it bounds and its corners.
struct Surface {
    kind: &'static str,
    spaces: Vec<String>,
    pts: Vec<V3>,
}

/// The project's rooms as a gbXML energy model.
pub fn export(doc: &Document, _name: &str, _eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    // The energy model, when there is one: its spaces, surfaces and openings.
    if let Some(s) = bimopen_energy_logic::gbxml::write(doc) {
        return Ok(s.into_bytes());
    }
    let r = bimopen_regen::regen(doc);
    let geoms = bimopen_room_logic::regen::rooms_of(&r);
    let rooms: Vec<_> = bimopen_room_logic::kind::rooms(doc).filter_map(|(id, room)| geoms.get(&id).map(|g| (id, room, g))).collect();
    let levels = doc.levels();
    let lowest = levels.first().map(|l| l.0);
    let sid = |id: bimopen_model::ElementId| format!("sp-{}", id.0);
    // Wall surfaces: an edge seen by two rooms (opposite directions) bounds both.
    let mut walls: Vec<Surface> = Vec::new();
    let mut edge_at: std::collections::HashMap<((i64, i64), (i64, i64), i64), usize> = std::collections::HashMap::new();
    let mut surfaces: Vec<Surface> = Vec::new();
    for (id, _, g) in &rooms {
        for lp in std::iter::once(&g.outer).chain(&g.holes) {
            let n = lp.len();
            for i in 0..n {
                let (a, b) = (lp[i], lp[(i + 1) % n]);
                if a.dist(b) < 1e-6 {
                    continue;
                }
                let z = (g.z0 * 1000.0).round() as i64;
                if let Some(&w) = edge_at.get(&(key(b), key(a), z)) {
                    walls[w].kind = "InteriorWall";
                    walls[w].spaces.push(sid(*id));
                    continue;
                }
                edge_at.insert((key(a), key(b), z), walls.len());
                walls.push(Surface {
                    kind: "ExteriorWall",
                    spaces: vec![sid(*id)],
                    pts: vec![V3::new(a.x, a.y, g.z0), V3::new(b.x, b.y, g.z0), V3::new(b.x, b.y, g.z1), V3::new(a.x, a.y, g.z1)],
                });
            }
        }
        let above = rooms.iter().any(|(o, _, h)| o != id && h.z0 >= g.z1 - 0.01 && h.z0 <= g.z1 + 1.0);
        let floor: Vec<V3> = g.outer.iter().rev().map(|p| V3::new(p.x, p.y, g.z0)).collect();
        let top: Vec<V3> = g.outer.iter().map(|p| V3::new(p.x, p.y, g.z1)).collect();
        let on_grade = rooms.iter().find(|x| x.0 == *id).is_some_and(|x| Some(x.1.level) == lowest);
        surfaces.push(Surface { kind: if on_grade { "SlabOnGrade" } else { "InteriorFloor" }, spaces: vec![sid(*id)], pts: floor });
        surfaces.push(Surface { kind: if above { "Ceiling" } else { "Roof" }, spaces: vec![sid(*id)], pts: top });
    }
    // A wall bounding one room takes its type's «Function»: underground or interior.
    {
        use bimopen_wall_doc::WallFunction as F;
        use bimopen_wall_doc::prelude::*;
        for w in walls.iter_mut().filter(|w| w.spaces.len() == 1) {
            let mid = ((w.pts[0] + w.pts[1]) * 0.5).xy();
            let f = doc
                .walls()
                .filter(|(_, x)| x.line.dist(mid) < 0.4)
                .min_by(|a, b| a.1.line.dist(mid).total_cmp(&b.1.line.dist(mid)))
                .and_then(|(_, x)| doc.wall_type(x.wall_type))
                .map(|t| t.function());
            match f {
                Some(F::Foundation | F::Retaining) => w.kind = "UndergroundWall",
                Some(F::Interior | F::Core) => w.kind = "InteriorWall",
                _ => {}
            }
        }
    }
    surfaces.extend(walls);
    let total: f64 = rooms.iter().map(|x| x.2.area()).sum();
    let name = if doc.info.name.trim().is_empty() { "BIMopen" } else { doc.info.name.trim() };
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gbXML xmlns=\"http://www.gbxml.org/schema\" version=\"0.37\" temperatureUnit=\"C\" lengthUnit=\"Meters\" areaUnit=\"SquareMeters\" volumeUnit=\"CubicMeters\" useSIUnitsForResults=\"true\">\n",
    );
    let _ = writeln!(s, "<Campus id=\"campus\"><Name>{}</Name><Location><Name>{}</Name></Location>", esc(name), esc(name));
    let _ = writeln!(s, "<Building id=\"building\" buildingType=\"Unknown\"><Name>{}</Name><Area>{total:.3}</Area>", esc(name));
    for (lid, l) in &levels {
        let _ = writeln!(s, "<BuildingStorey id=\"st-{}\"><Name>{}</Name><Level>{:.4}</Level></BuildingStorey>", lid.0, esc(&doc.type_name(*lid)), l.elevation);
    }
    let mut zones: Vec<String> = Vec::new();
    for (id, room, g) in &rooms {
        let zone = (!room.department.trim().is_empty()).then(|| {
            if !zones.contains(&room.department) {
                zones.push(room.department.clone());
            }
            format!(" zoneIdRef=\"zn-{}\"", zones.iter().position(|z| *z == room.department).unwrap_or(0))
        });
        let _ = write!(
            s,
            "<Space id=\"{}\" buildingStoreyIdRef=\"st-{}\"{}><Name>{}</Name><Number>{}</Number><Area>{:.3}</Area><Volume>{:.3}</Volume><PlanarGeometry>",
            sid(*id),
            room.level.0,
            zone.unwrap_or_default(),
            esc(&room.name),
            esc(&room.number),
            g.area(),
            g.volume()
        );
        poly(&mut s, &g.outer.iter().map(|p| V3::new(p.x, p.y, g.z0)).collect::<Vec<_>>());
        s.push_str("</PlanarGeometry><ShellGeometry id=\"sh-");
        let _ = write!(s, "{}\"><ClosedShell>", id.0);
        for f in surfaces.iter().filter(|f| f.spaces.contains(&sid(*id))) {
            poly(&mut s, &f.pts);
        }
        s.push_str("</ClosedShell></ShellGeometry></Space>\n");
    }
    s.push_str("</Building>\n");
    for (i, f) in surfaces.iter().enumerate() {
        let _ = write!(s, "<Surface id=\"su-{}\" surfaceType=\"{}\">", i + 1, f.kind);
        for sp in &f.spaces {
            let _ = write!(s, "<AdjacentSpaceId spaceIdRef=\"{sp}\"/>");
        }
        s.push_str("<PlanarGeometry>");
        poly(&mut s, &f.pts);
        s.push_str("</PlanarGeometry></Surface>\n");
    }
    s.push_str("</Campus>\n");
    for (i, z) in zones.iter().enumerate() {
        let _ = writeln!(s, "<Zone id=\"zn-{i}\"><Name>{}</Name></Zone>", esc(z));
    }
    s.push_str("<DocumentHistory><CreatedBy programId=\"bimopen\" date=\"2026-01-01T00:00:00\"/><ProgramInfo id=\"bimopen\"><ProductName>BIMopen</ProductName></ProgramInfo></DocumentHistory>\n</gbXML>\n");
    Ok(s.into_bytes())
}
