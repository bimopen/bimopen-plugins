// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! STEP (AP214): the 3D view as one product whose shape is a faceted B-rep per element, in
//! millimetres.

use crate::{Part, indexed, normal};
use std::fmt::Write;

struct Out {
    s: String,
    n: usize,
}

impl Out {
    fn add(&mut self, e: &str) -> usize {
        self.n += 1;
        let _ = writeln!(self.s, "#{}={};", self.n, e);
        self.n
    }
}

/// A STEP string: quoted, quotes doubled, backslashes escaped, non-ASCII as \\X2\\ hex.
fn q(s: &str) -> String {
    let mut o = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => o.push_str("''"),
            '\\' => o.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => o.push(c),
            c => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    let _ = write!(o, "\\X2\\{u:04X}\\X0\\");
                }
            }
        }
    }
    o.push('\'');
    o
}

fn f(v: f64) -> String {
    let s = format!("{v:?}");
    if s.contains('.') || s.contains('e') { s } else { format!("{s}.") }
}

/// The parts as a STEP file named `name`, its product called after the project `title`.
pub fn export(parts: &[Part], title: &str, name: &str) -> Vec<u8> {
    let title = if title.trim().is_empty() { "BIMopen" } else { title.trim() };
    let file = std::path::Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or("model.stp");
    let mut o = Out { s: String::new(), n: 0 };
    let ac = o.add("APPLICATION_CONTEXT('automotive design')");
    o.add(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{ac})"));
    let pc = o.add(&format!("PRODUCT_CONTEXT('',#{ac},'mechanical')"));
    let pr = o.add(&format!("PRODUCT({0},{0},'',(#{pc}))", q(title)));
    let pf = o.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{pr})"));
    let pdc = o.add(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{ac},'design')"));
    let pd = o.add(&format!("PRODUCT_DEFINITION('design','',#{pf},#{pdc})"));
    let pds = o.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
    let mm = o.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
    let rad = o.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
    let sr = o.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
    let un = o.add(&format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.01),#{mm},'distance_accuracy_value','')"));
    let ctx = o.add(&format!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{un}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('',''))"
    ));
    let origin = o.add("CARTESIAN_POINT('',(0.,0.,0.))");
    let z = o.add("DIRECTION('',(0.,0.,1.))");
    let x = o.add("DIRECTION('',(1.,0.,0.))");
    let place = o.add(&format!("AXIS2_PLACEMENT_3D('',#{origin},#{z},#{x})"));
    let mut breps = Vec::new();
    for p in parts {
        let (pts, idx) = indexed(&p.tris);
        let ids: Vec<usize> =
            pts.iter().map(|v| o.add(&format!("CARTESIAN_POINT('',({},{},{}))", f(v[0] * 1000.0), f(v[1] * 1000.0), f(v[2] * 1000.0)))).collect();
        let mut faces = Vec::new();
        for (t, tri) in idx.iter().zip(&p.tris) {
            let n = normal(tri);
            if n == [0.0; 3] {
                continue;
            }
            let e = [tri[1][0] - tri[0][0], tri[1][1] - tri[0][1], tri[1][2] - tri[0][2]];
            let el = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
            let lp = o.add(&format!("POLY_LOOP('',(#{},#{},#{}))", ids[t[0]], ids[t[1]], ids[t[2]]));
            let fb = o.add(&format!("FACE_OUTER_BOUND('',#{lp},.T.)"));
            let nd = o.add(&format!("DIRECTION('',({},{},{}))", f(n[0]), f(n[1]), f(n[2])));
            let rd = o.add(&format!("DIRECTION('',({},{},{}))", f(e[0] / el), f(e[1] / el), f(e[2] / el)));
            let ax = o.add(&format!("AXIS2_PLACEMENT_3D('',#{},#{nd},#{rd})", ids[t[0]]));
            let pl = o.add(&format!("PLANE('',#{ax})"));
            faces.push(o.add(&format!("FACE_SURFACE('',(#{fb}),#{pl},.T.)")));
        }
        if faces.is_empty() {
            continue;
        }
        let list = faces.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
        let sh = o.add(&format!("CLOSED_SHELL('',({list}))"));
        breps.push(o.add(&format!("FACETED_BREP({},#{sh})", q(&format!("{} {}", p.category, p.id)))));
    }
    let items = std::iter::once(place).chain(breps).map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
    let rep = o.add(&format!("FACETED_BREP_SHAPE_REPRESENTATION('',({items}),#{ctx})"));
    o.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"));
    let mut s = String::from("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('BIMopen model'),'2;1');\n");
    let _ = writeln!(s, "FILE_NAME({},'2026-01-01T00:00:00',(''),(''),'BIMopen','BIMopen','');", q(file));
    s.push_str("FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n");
    s.push_str(&o.s);
    s.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    s.into_bytes()
}
