// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FBX (binary, 7.4): the 3D view as one mesh model per element with its material, in
//! centimetres, Z up; for visualisation programs.

use bimopen_cad_logic::solids::{indexed, parts};
use bimopen_io::{ExportOptions, IoError};
use bimopen_model::Document;

/// A property of a node.
enum Prop {
    I32(i32),
    I64(i64),
    F64(f64),
    Str(Vec<u8>),
    F64s(Vec<f64>),
    I32s(Vec<i32>),
}

/// A node: name, properties and children.
struct Node {
    name: &'static str,
    props: Vec<Prop>,
    kids: Vec<Node>,
}

fn n(name: &'static str, props: Vec<Prop>) -> Node {
    Node { name, props, kids: Vec::new() }
}

fn s(v: &str) -> Prop {
    Prop::Str(v.as_bytes().to_vec())
}

/// An object's name: `name\0\x01Class`.
fn obj_name(name: &str, class: &str) -> Prop {
    let mut b = name.as_bytes().to_vec();
    b.extend_from_slice(b"\x00\x01");
    b.extend_from_slice(class.as_bytes());
    Prop::Str(b)
}

fn p70(name: &str, ty: &str, ty2: &str, flags: &str, vals: Vec<Prop>) -> Node {
    let mut props = vec![s(name), s(ty), s(ty2), s(flags)];
    props.extend(vals);
    n("P", props)
}

fn write_node(o: &mut Vec<u8>, node: &Node) {
    let start = o.len();
    o.extend_from_slice(&[0; 12]);
    o.push(node.name.len() as u8);
    o.extend_from_slice(node.name.as_bytes());
    let props_start = o.len();
    for p in &node.props {
        match p {
            Prop::I32(v) => {
                o.push(b'I');
                o.extend_from_slice(&v.to_le_bytes());
            }
            Prop::I64(v) => {
                o.push(b'L');
                o.extend_from_slice(&v.to_le_bytes());
            }
            Prop::F64(v) => {
                o.push(b'D');
                o.extend_from_slice(&v.to_le_bytes());
            }
            Prop::Str(b) => {
                o.push(b'S');
                o.extend_from_slice(&(b.len() as u32).to_le_bytes());
                o.extend_from_slice(b);
            }
            Prop::F64s(v) => {
                o.push(b'd');
                o.extend_from_slice(&(v.len() as u32).to_le_bytes());
                o.extend_from_slice(&0u32.to_le_bytes());
                o.extend_from_slice(&((v.len() * 8) as u32).to_le_bytes());
                v.iter().for_each(|x| o.extend_from_slice(&x.to_le_bytes()));
            }
            Prop::I32s(v) => {
                o.push(b'i');
                o.extend_from_slice(&(v.len() as u32).to_le_bytes());
                o.extend_from_slice(&0u32.to_le_bytes());
                o.extend_from_slice(&((v.len() * 4) as u32).to_le_bytes());
                v.iter().for_each(|x| o.extend_from_slice(&x.to_le_bytes()));
            }
        }
    }
    let props_len = (o.len() - props_start) as u32;
    if !node.kids.is_empty() {
        for k in &node.kids {
            write_node(o, k);
        }
        o.extend_from_slice(&[0; 13]);
    }
    let end = o.len() as u32;
    o[start..start + 4].copy_from_slice(&end.to_le_bytes());
    o[start + 4..start + 8].copy_from_slice(&(node.props.len() as u32).to_le_bytes());
    o[start + 8..start + 12].copy_from_slice(&props_len.to_le_bytes());
}

/// The 3D view of `eo` as a binary FBX.
pub fn export(doc: &Document, _name: &str, eo: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let parts = parts(doc, eo);
    let mut objects = Vec::new();
    let mut links = Vec::new();
    let mut mats: Vec<(String, i64)> = Vec::new();
    let mut next = 1_000_000i64;
    let mut id = || {
        next += 1;
        next
    };
    for p in &parts {
        let (pts, idx) = indexed(&p.tris);
        let verts: Vec<f64> = pts.iter().flat_map(|v| [v.x * 100.0, v.y * 100.0, v.z * 100.0]).collect();
        let poly: Vec<i32> = idx.iter().flat_map(|t| [t[0] as i32, t[1] as i32, -(t[2] as i32) - 1]).collect();
        let label = format!("{} {}", p.category, p.id.0);
        let (g, m) = (id(), id());
        let mut geo = n("Geometry", vec![Prop::I64(g), obj_name(&label, "Geometry"), s("Mesh")]);
        geo.kids = vec![n("Vertices", vec![Prop::F64s(verts)]), n("PolygonVertexIndex", vec![Prop::I32s(poly)]), n("GeometryVersion", vec![Prop::I32(124)])];
        let mut model = n("Model", vec![Prop::I64(m), obj_name(&label, "Model"), s("Mesh")]);
        model.kids = vec![n("Version", vec![Prop::I32(232)]), n("Culling", vec![s("CullingOff")])];
        objects.push(geo);
        objects.push(model);
        links.push((g, m));
        links.push((m, 0));
        let mat = match mats.iter().find(|x| x.0 == p.material) {
            Some(x) => x.1,
            None => {
                let mid = id();
                let mut mn = n("Material", vec![Prop::I64(mid), obj_name(&p.material, "Material"), s("")]);
                let c = p.color;
                let mut props = n("Properties70", vec![]);
                props.kids = vec![
                    p70("DiffuseColor", "Color", "", "A", vec![Prop::F64(c[0] as f64), Prop::F64(c[1] as f64), Prop::F64(c[2] as f64)]),
                    p70("Opacity", "double", "Number", "", vec![Prop::F64(c[3] as f64)]),
                ];
                mn.kids = vec![n("Version", vec![Prop::I32(102)]), n("ShadingModel", vec![s("phong")]), props];
                objects.push(mn);
                mats.push((p.material.clone(), mid));
                mid
            }
        };
        links.push((mat, m));
    }
    let mut header = n("FBXHeaderExtension", vec![]);
    header.kids = vec![n("FBXHeaderVersion", vec![Prop::I32(1003)]), n("FBXVersion", vec![Prop::I32(7400)]), n("Creator", vec![s("BIMopen")])];
    let mut gs = n("GlobalSettings", vec![]);
    let mut gp = n("Properties70", vec![]);
    let int = |k: &str, v: i32| p70(k, "int", "Integer", "", vec![Prop::I32(v)]);
    gp.kids = vec![
        int("UpAxis", 2),
        int("UpAxisSign", 1),
        int("FrontAxis", 1),
        int("FrontAxisSign", -1),
        int("CoordAxis", 0),
        int("CoordAxisSign", 1),
        p70("UnitScaleFactor", "double", "Number", "", vec![Prop::F64(1.0)]),
    ];
    gs.kids = vec![n("Version", vec![Prop::I32(1000)]), gp];
    let mut defs = n("Definitions", vec![]);
    let count = |t: &'static str, k: usize| {
        let mut d = n("ObjectType", vec![s(t)]);
        d.kids = vec![n("Count", vec![Prop::I32(k as i32)])];
        d
    };
    defs.kids = vec![n("Version", vec![Prop::I32(100)]), count("Geometry", parts.len()), count("Model", parts.len()), count("Material", mats.len())];
    let mut obj = n("Objects", vec![]);
    obj.kids = objects;
    let mut con = n("Connections", vec![]);
    con.kids = links.into_iter().map(|(a, b)| n("C", vec![s("OO"), Prop::I64(a), Prop::I64(b)])).collect();
    let mut o = b"Kaydara FBX Binary  \x00\x1a\x00".to_vec();
    o.extend_from_slice(&7400u32.to_le_bytes());
    for node in [header, gs, defs, obj, con] {
        write_node(&mut o, &node);
    }
    o.extend_from_slice(&[0; 13]);
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_end_where_their_offset_says() {
        let mut a = n("A", vec![Prop::I32(1)]);
        a.kids = vec![n("B", vec![s("x")])];
        let mut o = Vec::new();
        write_node(&mut o, &a);
        assert_eq!(u32::from_le_bytes(o[0..4].try_into().unwrap()) as usize, o.len());
        assert_eq!(&o[13..14], b"A");
    }
}
