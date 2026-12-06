// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ACIS bodies from triangles: a lump per part whose faces are its planar triangles, written
//! through acadrust's SAT records (DWG/DXF 3D solids and the SAT export).

use crate::solids::normal;
use acadrust::entities::acis::{SatDocument, SatPointer as P, SatToken, Sense, Sidedness};
use bimopen_geom::V3;

/// Records each triangle adds: 3 points, 3 vertices, 3 curves, 3 edges, 3 coedges, a loop,
/// a plane and a face.
const PER_TRI: i32 = 18;

/// A body whose lumps are `lumps`' triangles (millimetres in, as given).
pub fn body(lumps: &[Vec<[V3; 3]>]) -> SatDocument {
    let mut sat = SatDocument::new_body();
    let mut prev_lump: Option<usize> = None;
    for tris in lumps {
        let tris: Vec<_> = tris.iter().filter(|t| normal(t) != V3::new(0.0, 0.0, 0.0)).collect();
        if tris.is_empty() {
            continue;
        }
        let lump = sat.records.len() as i32;
        let shell = lump + 1;
        let first = shell + 1;
        sat.add_lump(P(shell), P(0));
        sat.add_shell(P(first + PER_TRI - 1), P(lump));
        match prev_lump {
            Some(l) => sat.records[l].tokens[1] = SatToken::Pointer(P(lump)),
            None => sat.records[0].tokens[1] = SatToken::Pointer(P(lump)),
        }
        prev_lump = Some(lump as usize);
        for (k, t) in tris.iter().enumerate() {
            let b = sat.records.len() as i32;
            let face = b + PER_TRI - 1;
            let next_face = if k + 1 < tris.len() { P(face + PER_TRI) } else { P::NULL };
            for p in t.iter() {
                sat.add_point(p.x, p.y, p.z);
            }
            for i in 0..3 {
                sat.add_vertex(P(b + 9 + i), P(b + i));
            }
            let mut len = [0.0; 3];
            for i in 0..3 {
                let (a, c) = (t[i as usize], t[(i as usize + 1) % 3]);
                let d = c - a;
                let l = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt().max(1e-12);
                len[i as usize] = l;
                sat.add_straight_curve([a.x, a.y, a.z], [d.x / l, d.y / l, d.z / l]);
            }
            for i in 0..3 {
                sat.add_edge(P(b + 3 + i), 0.0, P(b + 3 + (i + 1) % 3), len[i as usize], P(b + 12 + i), P(b + 6 + i), Sense::Forward);
            }
            for i in 0..3 {
                sat.add_coedge(P(b + 12 + (i + 1) % 3), P(b + 12 + (i + 2) % 3), P::NULL, P(b + 9 + i), Sense::Forward, P(b + 15));
            }
            sat.add_loop(P::NULL, P(b + 12), P(face));
            let n = normal(t);
            let d = t[1] - t[0];
            let l = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt().max(1e-12);
            sat.add_plane_surface([t[0].x, t[0].y, t[0].z], [n.x, n.y, n.z], [d.x / l, d.y / l, d.z / l]);
            sat.add_face(next_face, P(b + 15), P(shell), P(b + 16), Sense::Forward, Sidedness::Double);
        }
    }
    sat.header.num_records = sat.records.len();
    sat
}

/// The lumps of a SAT file as triangles (the file's units), one list per lump: each planar face
/// is its outer loop's polygon, triangulated in its plane; curved faces are left out.
pub fn read_sat(text: &str) -> Result<Vec<Vec<[V3; 3]>>, String> {
    let sat = SatDocument::parse(text).map_err(|e| format!("SAT: {e:?}"))?;
    let rec = |p: &P| (p.0 >= 0).then(|| sat.records.get(p.0 as usize)).flatten();
    let kind = |p: &P| rec(p).map(|r| r.entity_type.as_str());
    // The record's first pointer to an entity of kind `k` (layouts differ between versions).
    let ptr = |r: &acadrust::entities::acis::SatRecord, k: &str, nth: usize| {
        r.tokens
            .iter()
            .filter_map(|t| if let SatToken::Pointer(p) = t { Some(*p) } else { None })
            .filter(|p| kind(p) == Some(k))
            .nth(nth)
    };
    let point = |v: P| -> Option<V3> {
        let pt = rec(&ptr(rec(&v)?, "point", 0)?)?;
        let f: Vec<f64> = pt
            .tokens
            .iter()
            .filter_map(|t| match t {
                SatToken::Float(x) => Some(*x),
                SatToken::Integer(x) => Some(*x as f64),
                _ => None,
            })
            .collect();
        match pt.tokens.iter().find_map(|t| if let SatToken::Position(x, y, z) = t { Some(V3::new(*x, *y, *z)) } else { None }) {
            Some(p) => Some(p),
            None if f.len() >= 3 => Some(V3::new(f[0], f[1], f[2])),
            None => None,
        }
    };
    let reversed = |r: &acadrust::entities::acis::SatRecord| r.tokens.iter().any(|t| matches!(t, SatToken::Ident(s) | SatToken::Enum(s) if s == "reversed"));
    let mut lumps: Vec<Vec<[V3; 3]>> = Vec::new();
    let mut lump_of = std::collections::HashMap::new();
    for (i, face) in sat.records.iter().enumerate().filter(|(_, r)| r.entity_type == "face") {
        if !face.tokens.iter().any(|t| matches!(t, SatToken::Pointer(p) if kind(p).is_some_and(|k| k.starts_with("plane")))) {
            continue;
        }
        let Some(lp) = ptr(face, "loop", 0).and_then(|l| rec(&l)) else { continue };
        let Some(first) = ptr(lp, "coedge", 0) else { continue };
        // The loop's points, coedge by coedge, each edge's start (its end when reversed).
        let mut pts = Vec::new();
        let mut c = first;
        for _ in 0..10_000 {
            let Some(co) = rec(&c) else { break };
            if let Some(e) = ptr(co, "edge", 0).and_then(|e| rec(&e)) {
                let vs = (ptr(e, "vertex", 0), ptr(e, "vertex", 1).or(ptr(e, "vertex", 0)));
                let v = if reversed(co) { vs.1 } else { vs.0 };
                if let Some(p) = v.and_then(point) {
                    pts.push(p);
                }
            }
            match ptr(co, "coedge", 0) {
                Some(n) if n != first => c = n,
                _ => break,
            }
        }
        if pts.len() < 3 {
            continue;
        }
        let n = pts.windows(3).map(|w| normal(&[w[0], w[1], w[2]])).find(|n| *n != V3::new(0.0, 0.0, 0.0)).unwrap_or(V3::new(0.0, 0.0, 1.0));
        // The polygon flattened on its plane, triangulated there.
        let u = if n.x.abs() < 0.9 { V3::new(1.0, 0.0, 0.0) } else { V3::new(0.0, 1.0, 0.0) };
        let ax = u - n * (u.x * n.x + u.y * n.y + u.z * n.z);
        let la = (ax.x * ax.x + ax.y * ax.y + ax.z * ax.z).sqrt();
        let ax = ax * (1.0 / la);
        let ay = V3::new(n.y * ax.z - n.z * ax.y, n.z * ax.x - n.x * ax.z, n.x * ax.y - n.y * ax.x);
        let flat: Vec<bimopen_geom::V2> = pts.iter().map(|p| bimopen_geom::V2::new(p.x * ax.x + p.y * ax.y + p.z * ax.z, p.x * ay.x + p.y * ay.y + p.z * ay.z)).collect();
        let shell = ptr(face, "shell", 0).map_or(-1, |s| s.0);
        let lump = rec(&P(shell)).and_then(|s| ptr(s, "lump", 0)).map_or(shell, |l| l.0);
        let k = *lump_of.entry(lump).or_insert_with(|| {
            lumps.push(Vec::new());
            lumps.len() - 1
        });
        let _ = i;
        lumps[k].extend(bimopen_geom::triangulate(&flat).into_iter().map(|t| [pts[t[0]], pts[t[1]], pts[t[2]]]));
    }
    lumps.retain(|l| !l.is_empty());
    Ok(lumps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_body_parses_back_with_its_records() {
        let t = [V3::new(0.0, 0.0, 0.0), V3::new(1000.0, 0.0, 0.0), V3::new(0.0, 1000.0, 0.0)];
        let s = body(&[vec![t, t], vec![t]]).to_sat_string();
        let back = SatDocument::parse(&s).expect("parses");
        let count = |k: &str| back.records.iter().filter(|r| r.entity_type == k).count();
        assert_eq!((count("lump"), count("face"), count("edge"), count("coedge")), (2, 3, 9, 9));
        assert!(s.contains("End-of-ACIS-data"));
    }

    #[test]
    fn a_written_body_reads_back_as_its_triangles() {
        let t = [V3::new(0.0, 0.0, 0.0), V3::new(1000.0, 0.0, 0.0), V3::new(0.0, 1000.0, 0.0)];
        let u = [V3::new(0.0, 0.0, 500.0), V3::new(1000.0, 0.0, 500.0), V3::new(0.0, 1000.0, 500.0)];
        let lumps = read_sat(&body(&[vec![t, u], vec![t]]).to_sat_string()).unwrap();
        assert_eq!(lumps.iter().map(Vec::len).collect::<Vec<_>>(), vec![2, 1]);
        assert!(lumps[0].iter().flatten().any(|p| (p.z - 500.0).abs() < 1e-9));
    }
}
