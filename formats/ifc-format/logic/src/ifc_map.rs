// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The IFC mapping of the model's generic data (the `data` query «model»): each kind of element
//! as its IFC entities.

use crate::ifc_step::encode as s;
use crate::ifc_write::{IfcWriter, refs};
use bimopen_geom::{V2, V3};
use bimopen_model::{Document, ElementId};
use serde_json::Value;

fn v3(p: &Value) -> V3 {
    V3::new(p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0), p[2].as_f64().unwrap_or(0.0))
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

/// 3D texts as building element proxies (their letters' solid in their material), model lines
/// as annotations with their curve in space.
pub fn model_lines(doc: &Document, data: &Value, w: &mut IfcWriter) {
    let body = w.body;
    let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
    for t in items.iter().filter(|t| t["kind"] == "text") {
        let (id, level) = (ElementId(t["id"].as_u64().unwrap_or(0)), ElementId(t["level"].as_u64().unwrap_or(0)));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let tris: Vec<[V3; 3]> = t["tris"].as_array().map(|a| a.iter().map(|x| [v3(&x[0]), v3(&x[1]), v3(&x[2])]).collect()).unwrap_or_default();
        if tris.is_empty() {
            continue;
        }
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let solids = w.breps(&tris, elev);
        let rep = w.add(format!("IFCSHAPEREPRESENTATION(#{body},'Body','Brep',({}))", refs(&solids)));
        let shape = w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let g = w.guid_of(doc, id, 0);
        let el = w.add(format!("IFCBUILDINGELEMENTPROXY('{g}',$,{},{},'Model Text',#{pl},#{shape},{},$)", s(&text(t, "type")), s(&text(t, "text")), s(&text(t, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
        let mname = t["material"].as_str().map(str::to_string).unwrap_or_else(|| bimopen_model::by_category_label().to_string());
        let m = w.material(doc, body, &mname);
        w.rel(m ^ id.0 ^ 0x5458, "IFCRELASSOCIATESMATERIAL", format!("(#{el}),#{m}"));
    }
    for l in items.iter().filter(|l| l["kind"] == "line") {
        let (id, level) = (ElementId(l["id"].as_u64().unwrap_or(0)), ElementId(l["level"].as_u64().unwrap_or(0)));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pts: Vec<V3> = l["points"].as_array().map(|a| a.iter().map(v3).collect()).unwrap_or_default();
        if pts.len() < 2 {
            continue;
        }
        let ids: Vec<u64> = pts.iter().map(|p| w.pt3(p.x, p.y, p.z - elev)).collect();
        let curve = w.add(format!("IFCPOLYLINE(({}))", refs(&ids)));
        let rep = w.add(format!("IFCSHAPEREPRESENTATION(#{body},'Annotation','Curve3D',(#{curve}))"));
        let shape = w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let g = w.guid_of(doc, id, 0);
        let el = w.add(format!("IFCANNOTATION('{g}',$,{},$,'Model Line',#{pl},#{shape},.USERDEFINED.)", s(&text(l, "type"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
    }
}
