// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The IFC mapping of the structure's generic data (the `data` query «model»): columns,
//! framing and trusses, footings.

use crate::ifc_step::encode as s;
use crate::ifc_write::{IfcWriter, r, refs};
use bimopen_geom::{V2, V3};
use bimopen_model::{Category, Document, ElementId};
use serde_json::Value;
use std::collections::BTreeMap;

fn items(data: &Value) -> &[Value] {
    data.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn id_of(v: &Value, k: &str) -> ElementId {
    ElementId(v[k].as_u64().unwrap_or(0))
}

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

fn v3(p: &Value) -> V3 {
    V3::new(p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0), p[2].as_f64().unwrap_or(0.0))
}

/// A material's name, «By Category» when empty.
fn material_name(v: &Value) -> String {
    let m = text(v, "material");
    if m.trim().is_empty() { bimopen_model::by_category_label().to_string() } else { m }
}

/// The product shape of a solid given as triangles (`tris`), `z0` below them.
fn brep(w: &mut IfcWriter, ctx: u64, v: &Value, z0: f64) -> u64 {
    let tris: Vec<[V3; 3]> = v["tris"].as_array().map(|a| a.iter().map(|t| [v3(&t[0]), v3(&t[1]), v3(&t[2])]).collect()).unwrap_or_default();
    let solids = w.breps(&tris, z0);
    let rep = w.add(format!("IFCSHAPEREPRESENTATION(#{ctx},'Body','Brep',({}))", refs(&solids)));
    w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
}

/// Columns and pillars: the section extruded from the base to the top, turned with the column,
/// with material, base quantities and types.
pub fn columns(doc: &Document, data: &Value, w: &mut IfcWriter) {
    let body = w.body;
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut type_names: BTreeMap<ElementId, String> = BTreeMap::new();
    let mut materials: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for c in items(data).iter().filter(|c| c["kind"] == "column") {
        let cat = Category::Kind(if c["cat"] == "Column" { "Column" } else { "ArchColumn" });
        if w.class(cat).is_none() {
            continue;
        }
        let (id, level, type_id) = (id_of(c, "id"), id_of(c, "level"), id_of(c, "type_id"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let (z0, z1) = (f(c, "z0"), f(c, "z1"));
        let p = &c["point"];
        let pl = w.placement(Some(storey_pl), (p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0), z0 - elev), V2::from_angle(f(c, "angle")));
        let outline: Vec<V2> = c["outline"]
            .as_array()
            .map(|a| a.iter().map(|q| V2::new(q[0].as_f64().unwrap_or(0.0), q[1].as_f64().unwrap_or(0.0))).collect())
            .unwrap_or_default();
        let shape = w.extrusion(body, &outline, 0.0, z1 - z0, false);
        let g = w.guid_of(doc, id, 0);
        let tname = text(c, "type_name");
        let el = w.element(cat, format!("IFCCOLUMN('{g}',$,{},$,$,#{pl},#{shape},{},.COLUMN.)", s(&tname), s(&text(c, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
        by_type.entry(type_id).or_default().push(el);
        type_names.insert(type_id, tname);
        let m = w.material(doc, body, &material_name(c));
        materials.entry(m).or_default().push(el);
        let area = f(c, "area");
        let q = [
            w.add(format!("IFCQUANTITYLENGTH('Length',$,$,{},$)", r(z1 - z0))),
            w.add(format!("IFCQUANTITYAREA('CrossSectionArea',$,$,{},$)", r(area))),
            w.add(format!("IFCQUANTITYVOLUME('NetVolume',$,$,{},$)", r(area * (z1 - z0)))),
        ];
        let g = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{g}',$,'Qto_ColumnBaseQuantities',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{el}),#{qto}"));
    }
    for (m, els) in materials {
        w.rel(m ^ 0x434d, "IFCRELASSOCIATESMATERIAL", format!("({}),#{m}", refs(&els)));
    }
    for (tid, objs) in &by_type {
        let g = w.guid_of(doc, *tid, 0);
        let name = s(type_names.get(tid).map(String::as_str).unwrap_or(""));
        let ty = w.add(format!("IFCCOLUMNTYPE('{g}',$,{name},$,$,$,$,$,$,.COLUMN.)"));
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}

/// Structural framing: beams (joists and purlins as joists), braces and chords as members,
/// trusses as assemblies of their members; faceted solids, materials, base quantities, types.
pub fn framing(doc: &Document, data: &Value, w: &mut IfcWriter) {
    let beam = Category::Kind("Beam");
    if w.class(beam).is_none() {
        return;
    }
    let body = w.body;
    let mut members_of: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut materials: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut type_names: BTreeMap<ElementId, String> = BTreeMap::new();
    for x in items(data).iter().filter(|x| x["kind"] == "member") {
        let (id, level, type_id) = (id_of(x, "id"), id_of(x, "level"), id_of(x, "type_id"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep(w, body, x, elev);
        let gu = w.guid_of(doc, id, 0);
        let (tname, mark) = (s(&text(x, "type_name")), s(&text(x, "mark")));
        let line = match x["role"].as_str().unwrap_or("beam") {
            "brace" => format!("IFCMEMBER('{gu}',$,{tname},$,$,#{pl},#{shape},{mark},.BRACE.)"),
            "chord" => format!("IFCMEMBER('{gu}',$,{tname},$,$,#{pl},#{shape},{mark},.CHORD.)"),
            "joist" => format!("IFCBEAM('{gu}',$,{tname},$,$,#{pl},#{shape},{mark},.JOIST.)"),
            _ => format!("IFCBEAM('{gu}',$,{tname},$,$,#{pl},#{shape},{mark},.BEAM.)"),
        };
        let el = w.element(beam, line);
        w.done.insert(id, el);
        match x["truss"].as_u64() {
            Some(o) => members_of.entry(ElementId(o)).or_default().push(el),
            None => w.contained.entry(Some(level)).or_default().push(el),
        }
        by_type.entry(type_id).or_default().push(el);
        type_names.insert(type_id, text(x, "type_name"));
        let m = w.material(doc, body, &material_name(x));
        materials.entry(m).or_default().push(el);
        let (area, cut) = (f(x, "area"), f(x, "cut"));
        let q = [
            w.add(format!("IFCQUANTITYLENGTH('Length',$,$,{},$)", r(cut))),
            w.add(format!("IFCQUANTITYAREA('CrossSectionArea',$,$,{},$)", r(area))),
            w.add(format!("IFCQUANTITYVOLUME('NetVolume',$,$,{},$)", r(area * cut))),
        ];
        let gq = w.guid_of(doc, id, 0x5154);
        let qset = if x["brace"].as_bool().unwrap_or(false) { "Qto_MemberBaseQuantities" } else { "Qto_BeamBaseQuantities" };
        let qto = w.add(format!("IFCELEMENTQUANTITY('{gq}',$,'{qset}',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{el}),#{qto}"));
    }
    for t in items(data).iter().filter(|t| t["kind"] == "truss") {
        let (id, level) = (id_of(t, "id"), id_of(t, "level"));
        let Some(&(_, storey_pl, _)) = w.storeys.get(&level) else { continue };
        let Some(parts) = members_of.get(&id) else { continue };
        let parts = refs(parts);
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let gu = w.guid_of(doc, id, 0);
        let asm = w.add(format!("IFCELEMENTASSEMBLY('{gu}',$,{},$,$,#{pl},$,{},.NOTDEFINED.,.TRUSS.)", s(&text(t, "type")), s(&text(t, "mark"))));
        w.done.insert(id, asm);
        w.contained.entry(Some(level)).or_default().push(asm);
        w.rel(id.0 ^ 0x4147, "IFCRELAGGREGATES", format!("#{asm},({parts})"));
    }
    for (m, els) in materials {
        w.rel(m ^ 0x4652, "IFCRELASSOCIATESMATERIAL", format!("({}),#{m}", refs(&els)));
    }
    for (tid, objs) in &by_type {
        let g = w.guid_of(doc, *tid, 0);
        let name = s(type_names.get(tid).map(String::as_str).unwrap_or(""));
        let ty = w.add(format!("IFCBEAMTYPE('{g}',$,{name},$,$,$,$,$,$,.BEAM.)"));
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}

/// Footings: pads and strip footings as faceted solids, with material and types.
pub fn footings(doc: &Document, data: &Value, w: &mut IfcWriter) {
    let cat = Category::Foundation;
    if w.class(cat).is_none() {
        return;
    }
    let body = w.body;
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut types: BTreeMap<ElementId, (String, &str)> = BTreeMap::new();
    for x in items(data).iter().filter(|x| x["kind"] == "pad" || x["kind"] == "strip") {
        let (id, level, ty) = (id_of(x, "id"), id_of(x, "level"), id_of(x, "type_id"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep(w, body, x, elev);
        let gu = w.guid_of(doc, id, 0);
        let kind = if x["kind"] == "pad" { ".PAD_FOOTING." } else { ".STRIP_FOOTING." };
        let el = w.element(cat, format!("IFCFOOTING('{gu}',$,{},$,$,#{pl},#{shape},{},{kind})", s(&text(x, "type")), s(&text(x, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
        by_type.entry(ty).or_default().push(el);
        types.insert(ty, (text(x, "type_name"), if x["type_kind"] == "pad" { ".PAD_FOOTING." } else { ".STRIP_FOOTING." }));
        let m = w.material(doc, body, &material_name(x));
        w.rel(m ^ id.0 ^ 0x464f, "IFCRELASSOCIATESMATERIAL", format!("(#{el}),#{m}"));
    }
    for (tid, objs) in &by_type {
        let g = w.guid_of(doc, *tid, 0);
        let (name, kind) = types.get(tid).cloned().unwrap_or_default();
        let ty = w.add(format!("IFCFOOTINGTYPE('{g}',$,{},$,$,$,$,$,$,{kind})", s(&name)));
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}
