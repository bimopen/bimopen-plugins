// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The STEP reader of the plugin's import: B-rep shells triangulated, or faceted solids.

/// The shells of a STEP file, each triangulated: (name, triangles).
pub fn read_step(b: &[u8]) -> Result<Vec<(String, Vec<[bimopen_geom::V3; 3]>)>, String> {
    use truck_meshalgo::prelude::*;
    let text = std::str::from_utf8(b).map_err(|e| e.to_string())?;
    let Some(table) = truck_stepio::r#in::Table::from_step(text) else { return read_faceted_step(b) };
    let mut out = Vec::new();
    for (i, (_, shell)) in table.shell.iter().enumerate() {
        let shell = table.to_compressed_shell(shell).map_err(|e| format!("{e:?}"))?;
        let poly = shell.robust_triangulation(0.5).to_polygon();
        let pos = poly.positions();
        let p = |v: &StandardVertex| bimopen_geom::V3::new(pos[v.pos].x, pos[v.pos].y, pos[v.pos].z);
        let tris: Vec<[bimopen_geom::V3; 3]> = poly.faces().triangle_iter().map(|t| [p(&t[0]), p(&t[1]), p(&t[2])]).collect();
        if !tris.is_empty() {
            out.push((format!("Shell {}", i + 1), tris));
        }
    }
    Ok(out)
}

/// The faceted solids (FACETED_BREP of POLY_LOOP faces) of a STEP file, which the B-rep reader skips.
fn read_faceted_step(b: &[u8]) -> Result<Vec<(String, Vec<[bimopen_geom::V3; 3]>)>, String> {
    use bimopen_geom::V3;
    use bimopen_step_file::{Arg, Step};
    let s = Step::index(b)?;
    let point = |id: u64| s.get(id).and_then(|(_, a)| a.get(1).map(Arg::nums)).filter(|c| c.len() >= 3).map(|c| V3::new(c[0], c[1], c[2]));
    let mut out = Vec::new();
    for (i, brep) in s.of_class("FACETED_BREP").enumerate() {
        let mut m = bimopen_geom::Mesh::default();
        let shell = s.ref_arg(brep, 1).and_then(|sh| s.get(sh)).map(|(_, a)| a.get(1).map(Arg::refs).unwrap_or_default()).unwrap_or_default();
        for face in shell {
            let bounds = s.get(face).and_then(|(_, a)| a.get(1).map(Arg::refs)).unwrap_or_default();
            let loops: Vec<Vec<V3>> = bounds
                .into_iter()
                .filter_map(|bd| s.ref_arg(bd, 1))
                .map(|l| s.get(l).and_then(|(_, a)| a.get(1).map(Arg::refs)).unwrap_or_default().into_iter().filter_map(point).collect())
                .collect();
            bimopen_geom::push_face(&mut m, &loops);
        }
        if !m.tris.is_empty() {
            out.push((format!("Shell {}", i + 1), m.tris.iter().map(|t| t.p).collect()));
        }
    }
    if out.is_empty() { Err("STEP".into()) } else { Ok(out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1 m cube written as STEP.
    fn cube_step() -> String {
        box_step(1.0)
    }

    /// A 1 × 1 × `h` box as STEP text.
    fn box_step(h: f64) -> String {
        use truck_modeling::*;
        let v = builder::vertex(Point3::new(0.0, 0.0, 0.0));
        let e = builder::tsweep(&v, Vector3::unit_x());
        let f = builder::tsweep(&e, Vector3::unit_y());
        let solid = builder::tsweep(&f, Vector3::unit_z() * h);
        let c = solid.compress();
        truck_stepio::out::CompleteStepDisplay::new(truck_stepio::out::StepModel::from(&c), Default::default()).to_string()
    }

    #[test]
    fn a_step_cube_comes_in_triangulated() {
        let r = read_step(cube_step().as_bytes()).unwrap();
        assert_eq!(r.len(), 1);
        assert!(r[0].1.len() >= 12, "{}", r[0].1.len());
        assert!(r[0].1.iter().flatten().any(|p| (p.z - 1.0).abs() < 1e-6));
        let _ = box_step(2.0);
    }
}
