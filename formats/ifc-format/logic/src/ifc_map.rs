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
        let el = w.add(format!(
            "IFCBUILDINGELEMENTPROXY('{g}',$,{},{},'Model Text',#{pl},#{shape},{},$)",
            s(&text(t, "type")),
            s(&text(t, "text")),
            s(&text(t, "mark"))
        ));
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

fn id_of(v: &Value, k: &str) -> ElementId {
    ElementId(v[k].as_u64().unwrap_or(0))
}

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

fn v2(p: &Value) -> V2 {
    V2::new(p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0))
}

/// Walls: swept solids of their joined footprints with their location line, material layer sets,
/// common properties and base quantities, and the openings voiding them; a curved wall as one
/// IfcWall aggregating its pieces; the wall types.
pub fn walls(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::{OpeningVoid, bool_, r};
    use std::collections::BTreeMap;
    let wall_cat = bimopen_model::Category::Kind("Wall");
    if w.class(wall_cat).is_none() {
        return;
    }
    let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let (body, axis_ctx) = (w.body, w.axis_ctx);
    let mut usages: Vec<(u64, Vec<u64>)> = Vec::new();
    let mut wall_usage: BTreeMap<ElementId, usize> = BTreeMap::new();
    let mut arc_parts: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut type_names: BTreeMap<ElementId, String> = BTreeMap::new();
    for x in items.iter().filter(|x| x["kind"] == "wall") {
        let (id, level, type_id) = (id_of(x, "id"), id_of(x, "level"), id_of(x, "type_id"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let (dir, a) = (v2(&x["dir"]), v2(&x["origin"]));
        let (z0, z1, half) = (f(x, "z0"), f(x, "z1"), f(x, "half"));
        let pl = w.placement(Some(storey_pl), (a.x, a.y, z0 - elev), dir);
        let local: Vec<V2> = x["footprint"].as_array().map(|p| p.iter().map(v2).collect()).unwrap_or_default();
        let body_rep = w.extrusion_rep(body, &local, &[], 0.0, z1 - z0, false);
        let (p, q) = (w.pt2(V2::new(0.0, 0.0)), w.pt2(V2::new(f(x, "axis_length"), 0.0)));
        let line = w.add(format!("IFCPOLYLINE((#{p},#{q}))"));
        let axis_rep = w.add(format!("IFCSHAPEREPRESENTATION(#{axis_ctx},'Axis','Curve2D',(#{line}))"));
        let shape = w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{axis_rep},#{body_rep}))"));
        let g = w.guid_of(doc, id, 0);
        let wall_e = w.element(wall_cat, format!("IFCWALL('{g}',$,{},$,$,#{pl},#{shape},{},.STANDARD.)", s(&text(x, "type")), s(&text(x, "mark"))));
        w.done.insert(id, wall_e);
        match x["part_of"].as_u64() {
            Some(parent) => arc_parts.entry(ElementId(parent)).or_default().push(wall_e),
            None => w.contained.entry(Some(level)).or_default().push(wall_e),
        }
        by_type.entry(type_id).or_default().push(wall_e);
        if let Some(tname) = x["type_name"].as_str() {
            type_names.insert(type_id, tname.to_string());
            let layers: Vec<(String, f64, String)> =
                x["layers"].as_array().map(|a| a.iter().map(|l| (text(l, "material"), f(l, "thickness"), text(l, "function"))).collect()).unwrap_or_default();
            let set = w.layer_set_of(doc, body, type_id, tname, &layers);
            let idx = *wall_usage.entry(type_id).or_insert_with(|| {
                let u = w.add(format!("IFCMATERIALLAYERSETUSAGE(#{set},.AXIS2.,.NEGATIVE.,{},$)", r(half)));
                usages.push((u, Vec::new()));
                usages.len() - 1
            });
            usages[idx].1.push(wall_e);
            w.property(wall_e, "Pset_WallCommon", "IsExternal", format!("IFCBOOLEAN({})", bool_(x["exterior"].as_bool().unwrap_or(false))));
            w.property(wall_e, "Pset_WallCommon", "LoadBearing", format!("IFCBOOLEAN({})", bool_(x["load_bearing"].as_bool().unwrap_or(false))));
        }
        let area = f(x, "side_area");
        let q = [
            w.add(format!("IFCQUANTITYLENGTH('Length',$,$,{},$)", r(f(x, "length")))),
            w.add(format!("IFCQUANTITYLENGTH('Height',$,$,{},$)", r(z1 - z0))),
            w.add(format!("IFCQUANTITYLENGTH('Width',$,$,{},$)", r(half * 2.0))),
            w.add(format!("IFCQUANTITYAREA('NetSideArea',$,$,{},$)", r(area))),
            w.add(format!("IFCQUANTITYVOLUME('NetVolume',$,$,{},$)", r(area * half * 2.0))),
        ];
        let g = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{g}',$,'Qto_WallBaseQuantities',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{wall_e}),#{qto}"));
        let mut seen = std::collections::BTreeSet::new();
        for o in x["openings"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|o| seen.insert(o["id"].as_u64())) {
            let oid = id_of(o, "id");
            let (width, height) = (f(o, "s1") - f(o, "s0"), f(o, "z1") - f(o, "z0"));
            let opl = w.placement(Some(pl), (f(o, "s0"), 0.0, f(o, "z0") - z0), V2::new(1.0, 0.0));
            let d = half + 0.05;
            let rect = [V2::new(0.0, -d), V2::new(width, -d), V2::new(width, d), V2::new(0.0, d)];
            let oshape = w.extrusion(body, &rect, 0.0, height, false);
            let g = w.guid_of(doc, oid, id.0 ^ 0x4f50);
            let opening = w.add(format!("IFCOPENINGELEMENT('{g}',$,'Opening',$,$,#{opl},#{oshape},$,.OPENING.)"));
            w.rel(oid.0 ^ id.0 ^ 0x4f51, "IFCRELVOIDSELEMENT", format!("#{wall_e},#{opening}"));
            w.voids.insert(oid, OpeningVoid { entity: opening, placement: opl, width, height, level });
        }
    }
    for (u, els) in usages {
        w.rel(u ^ 0x4d4c, "IFCRELASSOCIATESMATERIAL", format!("({}),#{u}", refs(&els)));
    }
    for x in items.iter().filter(|x| x["kind"] == "arc") {
        let (id, level, type_id) = (id_of(x, "id"), id_of(x, "level"), id_of(x, "type_id"));
        let Some(parts) = arc_parts.get(&id).cloned() else { continue };
        let Some(&(_, storey_pl, _)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let g = w.guid_of(doc, id, 0);
        let wall_e = w.element(wall_cat, format!("IFCWALL('{g}',$,{},$,$,#{pl},$,{},.STANDARD.)", s(&text(x, "type")), s(&text(x, "mark"))));
        w.done.insert(id, wall_e);
        w.contained.entry(Some(level)).or_default().push(wall_e);
        by_type.entry(type_id).or_default().push(wall_e);
        if let Some(n) = x["type_name"].as_str() {
            type_names.entry(type_id).or_insert_with(|| n.to_string());
        }
        w.rel(id.0 ^ 0x4152, "IFCRELAGGREGATES", format!("#{wall_e},({})", refs(&parts)));
        let q = w.add(format!("IFCQUANTITYLENGTH('Length',$,$,{},$)", r(f(x, "length"))));
        let g = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{g}',$,'Qto_WallBaseQuantities',$,$,(#{q}))"));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{wall_e}),#{qto}"));
    }
    for (tid, objs) in &by_type {
        let g = w.guid_of(doc, *tid, 0);
        let name = s(type_names.get(tid).map(String::as_str).unwrap_or(""));
        let ty = w.add(format!("IFCWALLTYPE('{g}',$,{name},$,$,$,$,$,$,.STANDARD.)"));
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}

fn layers_of(x: &Value) -> Vec<(String, f64, String)> {
    x["layers"].as_array().map(|a| a.iter().map(|l| (text(l, "material"), f(l, "thickness"), text(l, "function"))).collect()).unwrap_or_default()
}

fn tris_of(x: &Value) -> Vec<[V3; 3]> {
    x["tris"].as_array().map(|a| a.iter().map(|t| [v3(&t[0]), v3(&t[1]), v3(&t[2])]).collect()).unwrap_or_default()
}

/// A body of faceted breps from triangles, as [`IfcWriter::brep`] writes it.
fn brep_of(w: &mut IfcWriter, ctx: u64, tris: &[[V3; 3]], z0: f64) -> u64 {
    let solids = w.breps(tris, z0);
    let rep = w.add(format!("IFCSHAPEREPRESENTATION(#{ctx},'Body','Brep',({}))", refs(&solids)));
    w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
}

/// Floors: slabs (a raft a base slab) with material layer sets, base quantities and common
/// properties; the slab types.
pub fn floors(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::{bool_, r};
    use std::collections::BTreeMap;
    let cat = bimopen_model::Category::Kind("Floor");
    if w.class(cat).is_none() {
        return;
    }
    let body = w.body;
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut names: BTreeMap<ElementId, String> = BTreeMap::new();
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "floor") {
        let (id, level, tid) = (id_of(x, "id"), id_of(x, "level"), id_of(x, "type_id"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let tname = text(x, "type_name");
        let (pl, shape) = match x["outline"].as_array() {
            Some(o) => {
                let pts: Vec<V2> = o.iter().map(v2).collect();
                (w.placement(Some(storey_pl), (0.0, 0.0, f(x, "offset")), V2::new(1.0, 0.0)), w.extrusion(body, &pts, 0.0, f(x, "thickness"), true))
            }
            None => {
                let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
                (pl, brep_of(w, body, &tris_of(x), elev))
            }
        };
        let g = w.guid_of(doc, id, 0);
        let kind = if x["raft"].as_bool().unwrap_or(false) { ".BASESLAB." } else { ".FLOOR." };
        let slab = w.element(cat, format!("IFCSLAB('{g}',$,{},$,$,#{pl},#{shape},{},{kind})", s(&tname), s(&text(x, "mark"))));
        w.done.insert(id, slab);
        w.contained.entry(Some(level)).or_default().push(slab);
        by_type.entry(tid).or_default().push(slab);
        names.insert(tid, tname.clone());
        let set = w.layer_set_of(doc, body, tid, &tname, &layers_of(x));
        let u = w.add(format!("IFCMATERIALLAYERSETUSAGE(#{set},.AXIS3.,.NEGATIVE.,0.,$)"));
        w.rel(u ^ 0x4d4c, "IFCRELASSOCIATESMATERIAL", format!("(#{slab}),#{u}"));
        let net = f(x, "net_area");
        let q = [
            w.add(format!("IFCQUANTITYAREA('NetArea',$,$,{},$)", r(net.max(0.0)))),
            w.add(format!("IFCQUANTITYLENGTH('Perimeter',$,$,{},$)", r(f(x, "perimeter")))),
            w.add(format!("IFCQUANTITYVOLUME('NetVolume',$,$,{},$)", r((net * f(x, "thickness")).max(0.0)))),
        ];
        let g = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{g}',$,'Qto_SlabBaseQuantities',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{slab}),#{qto}"));
        w.property(slab, "Pset_SlabCommon", "IsExternal", format!("IFCBOOLEAN({})", bool_(x["exterior"].as_bool().unwrap_or(false))));
        w.property(slab, "Pset_SlabCommon", "LoadBearing", format!("IFCBOOLEAN({})", bool_(x["load_bearing"].as_bool().unwrap_or(false))));
    }
    for (tid, objs) in &by_type {
        let g = w.guid_of(doc, *tid, 0);
        let name = s(names.get(tid).map(String::as_str).unwrap_or(""));
        let ty = w.add(format!("IFCSLABTYPE('{g}',$,{name},$,$,$,$,$,$,.FLOOR.)"));
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}

/// Ceilings: coverings of type CEILING, their layers from the top down above the underside; the
/// covering types.
pub fn ceilings(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::r;
    use std::collections::BTreeMap;
    let cat = bimopen_model::Category::Kind("Ceiling");
    if w.class(cat).is_none() {
        return;
    }
    let body = w.body;
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut names: BTreeMap<ElementId, String> = BTreeMap::new();
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "ceiling") {
        let (id, level, tid) = (id_of(x, "id"), id_of(x, "level"), id_of(x, "type_id"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let (tname, thickness) = (text(x, "type_name"), f(x, "thickness"));
        let (pl, shape) = match x["outline"].as_array() {
            Some(o) => {
                let pts: Vec<V2> = o.iter().map(v2).collect();
                (w.placement(Some(storey_pl), (0.0, 0.0, f(x, "offset")), V2::new(1.0, 0.0)), w.extrusion(body, &pts, 0.0, thickness, false))
            }
            None => {
                let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
                (pl, brep_of(w, body, &tris_of(x), elev))
            }
        };
        let g = w.guid_of(doc, id, 0);
        let el = w.element(cat, format!("IFCCOVERING('{g}',$,{},$,$,#{pl},#{shape},{},.CEILING.)", s(&tname), s(&text(x, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
        by_type.entry(tid).or_default().push(el);
        names.insert(tid, tname.clone());
        let set = w.layer_set_of(doc, body, tid, &tname, &layers_of(x));
        let u = w.add(format!("IFCMATERIALLAYERSETUSAGE(#{set},.AXIS3.,.NEGATIVE.,{},$)", r(thickness)));
        w.rel(u ^ 0x4d4c, "IFCRELASSOCIATESMATERIAL", format!("(#{el}),#{u}"));
        let q = [
            w.add(format!("IFCQUANTITYAREA('NetArea',$,$,{},$)", r(f(x, "net_area").max(0.0)))),
            w.add(format!("IFCQUANTITYLENGTH('Width',$,$,{},$)", r(f(x, "width")))),
        ];
        let g = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{g}',$,'Qto_CoveringBaseQuantities',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{el}),#{qto}"));
    }
    for (tid, objs) in &by_type {
        let g = w.guid_of(doc, *tid, 0);
        let name = s(names.get(tid).map(String::as_str).unwrap_or(""));
        let ty = w.add(format!("IFCCOVERINGTYPE('{g}',$,{name},$,$,$,$,$,$,.CEILING.)"));
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}

/// Roofs: faceted solids of the slab, typed by shape, with their layer set; a sloped glazing as
/// a roof aggregating its panels and mullions; soffits as coverings under the eaves.
pub fn roofs(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::r;
    use bimopen_model::Category;
    let (panel_cat, mullion_cat) = (Category::Kind("CurtainPanel"), Category::Kind("CurtainMullion"));
    let body = w.body;
    let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let export_roofs = w.class(Category::Roof).is_some();
    for x in items.iter().filter(|x| export_roofs && (x["kind"] == "roof" || x["kind"] == "glazing")) {
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let tname = text(x, "type_name");
        if x["kind"] == "glazing" {
            let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let g = w.guid_of(doc, id, 0);
            let el = w.element(Category::Roof, format!("IFCROOF('{g}',$,{},$,$,#{pl},$,{},.FREEFORM.)", s(&tname), s(&text(x, "mark"))));
            w.done.insert(id, el);
            w.contained.entry(Some(level)).or_default().push(el);
            let mut parts = Vec::new();
            let mut k = 0u64;
            let (panels, mullions) = (w.class(panel_cat).is_some(), w.class(mullion_cat).is_some());
            let all = x["parts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            // As the source wrote them: per face its panels, then its mullions (kept in order).
            for p in all {
                let panel = p["kind"] == "panel";
                if (panel && !panels) || (!panel && !mullions) {
                    continue;
                }
                k += 1;
                if p["tris"].is_null() {
                    continue;
                }
                let ppl = w.placement(Some(pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
                let shape = brep_of(w, body, &tris_of(p), elev);
                if panel {
                    let g = w.guid_of(doc, id, 0x5041_0000 + k);
                    parts.push(w.element(panel_cat, format!("IFCPLATE('{g}',$,{},$,$,#{ppl},#{shape},$,.CURTAIN_PANEL.)", s(&text(p, "type")))));
                } else {
                    let g = w.guid_of(doc, id, 0x4d55_0000 + k);
                    parts.push(w.element(mullion_cat, format!("IFCMEMBER('{g}',$,{},$,$,#{ppl},#{shape},$,.MULLION.)", s(&text(p, "type")))));
                }
            }
            if !parts.is_empty() {
                w.rel(id.0 ^ 0x4357, "IFCRELAGGREGATES", format!("#{el},({})", refs(&parts)));
            }
            continue;
        }
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep_of(w, body, &tris_of(x), elev);
        let sloped = x["sloped"].as_u64().unwrap_or(0) as usize;
        let edges = x["edges"].as_u64().unwrap_or(0) as usize;
        let extruded = x["extrusion"].as_object().map(|e| match e["points"].as_u64().unwrap_or(0) {
            _ if e["curved"].as_bool().unwrap_or(false) => ".BARREL_ROOF.",
            2 => ".SHED_ROOF.",
            3 => ".GABLE_ROOF.",
            _ => ".FREEFORM.",
        });
        let kind = match sloped {
            _ if extruded.is_some() => extruded.unwrap_or(".FREEFORM."),
            0 => ".FLAT_ROOF.",
            n if n == edges => ".HIP_ROOF.",
            2 => ".GABLE_ROOF.",
            _ => ".USERDEFINED.",
        };
        let g = w.guid_of(doc, id, 0);
        let el = w.element(Category::Roof, format!("IFCROOF('{g}',$,{},$,$,#{pl},#{shape},{},{kind})", s(&tname), s(&text(x, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
        let set = w.layer_set_of(doc, body, id_of(x, "type_id"), &tname, &layers_of(x));
        w.rel(set ^ 0x4d4c, "IFCRELASSOCIATESMATERIAL", format!("(#{el}),#{set}"));
    }
    if w.class(Category::Soffit).is_none() {
        return;
    }
    for x in items.iter().filter(|x| x["kind"] == "soffit") {
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let tname = text(x, "type_name");
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep_of(w, body, &tris_of(x), elev);
        let g = w.guid_of(doc, id, 0);
        let el = w.element(Category::Soffit, format!("IFCCOVERING('{g}',$,{},$,'Soffit',#{pl},#{shape},{},.USERDEFINED.)", s(&tname), s(&text(x, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
        let set = w.layer_set_of(doc, body, id_of(x, "type_id"), &tname, &layers_of(x));
        let u = w.add(format!("IFCMATERIALLAYERSETUSAGE(#{set},.AXIS3.,.NEGATIVE.,{},$)", r(0.0)));
        w.rel(u ^ 0x4d4c, "IFCRELASSOCIATESMATERIAL", format!("(#{el}),#{u}"));
        let q = [
            w.add(format!("IFCQUANTITYAREA('NetArea',$,$,{},$)", r(f(x, "net_area")))),
            w.add(format!("IFCQUANTITYLENGTH('Width',$,$,{},$)", r(f(x, "width")))),
            w.add(format!("IFCQUANTITYLENGTH('Perimeter',$,$,{},$)", r(f(x, "perimeter")))),
        ];
        let g = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{g}',$,'Qto_CoveringBaseQuantities',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{el}),#{qto}"));
    }
}

/// Rooms: spaces aggregated into their storey, with base quantities.
pub fn rooms(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::r;
    use std::collections::BTreeMap;
    if w.class(bimopen_model::Category::Kind("Room")).is_none() {
        return;
    }
    let body = w.body;
    let mut spaces: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "room") {
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let outer: Vec<V2> = x["outline"].as_array().map(|a| a.iter().map(v2).collect()).unwrap_or_default();
        let holes: Vec<Vec<V2>> =
            x["holes"].as_array().map(|a| a.iter().map(|h| h.as_array().map(|p| p.iter().map(v2).collect()).unwrap_or_default()).collect()).unwrap_or_default();
        let height = f(x, "height");
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, f(x, "z0") - elev), V2::new(1.0, 0.0));
        let shape = w.extrusion_with_voids(body, &outer, &holes, 0.0, height.max(0.01), false);
        let gid = w.guid_of(doc, id, 0);
        let space = w.add(format!("IFCSPACE('{gid}',$,{},$,$,#{pl},#{shape},{},.ELEMENT.,.INTERNAL.,$)", s(&text(x, "number")), s(&text(x, "name"))));
        w.done.insert(id, space);
        spaces.entry(level).or_default().push(space);
        let (area, volume) = (f(x, "area"), f(x, "volume"));
        let q = [
            w.add(format!("IFCQUANTITYLENGTH('Height',$,$,{},$)", r(height))),
            w.add(format!("IFCQUANTITYLENGTH('GrossPerimeter',$,$,{},$)", r(f(x, "perimeter")))),
            w.add(format!("IFCQUANTITYAREA('GrossFloorArea',$,$,{},$)", r(area))),
            w.add(format!("IFCQUANTITYAREA('NetFloorArea',$,$,{},$)", r(area))),
            w.add(format!("IFCQUANTITYVOLUME('GrossVolume',$,$,{},$)", r(volume))),
            w.add(format!("IFCQUANTITYVOLUME('NetVolume',$,$,{},$)", r(volume))),
        ];
        let gid = w.guid_of(doc, id, 0x5154);
        let qto = w.add(format!("IFCELEMENTQUANTITY('{gid}',$,'Qto_SpaceBaseQuantities',$,$,({}))", refs(&q)));
        w.rel(id.0 ^ 0x5155, "IFCRELDEFINESBYPROPERTIES", format!("(#{space}),#{qto}"));
    }
    for (lvl, list) in spaces {
        if let Some(&(st, _, _)) = w.storeys.get(&lvl) {
            w.rel(lvl.0 ^ 0x5350, "IFCRELAGGREGATES", format!("#{st},({})", refs(&list)));
        }
    }
}

/// Curtain walls: each aggregates its panels (plates, or doors and windows) and mullions
/// (members).
pub fn curtain_walls(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::r;
    use bimopen_model::Category;
    if w.class(Category::Kind("Wall")).is_none() {
        return;
    }
    let (panel_cat, mullion_cat) = (Category::Kind("CurtainPanel"), Category::Kind("CurtainMullion"));
    let body = w.body;
    let (panels, mullions) = (w.class(panel_cat).is_some(), w.class(mullion_cat).is_some());
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "curtain") {
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let gid = w.guid_of(doc, id, 0);
        let cw = w.add(format!("IFCCURTAINWALL('{gid}',$,{},$,$,#{pl},$,{},.NOTDEFINED.)", s(&text(x, "type")), s(&text(x, "mark"))));
        w.done.insert(id, cw);
        w.contained.entry(Some(level)).or_default().push(cw);
        let mut parts = Vec::new();
        for p in x["panels"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|_| panels) {
            let ppl = w.placement(Some(pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let shape = brep_of(w, body, &tris_of(p), elev);
            let g = w.guid_of(doc, id, 0x5041_0000 + p["index"].as_u64().unwrap_or(0));
            let pname = s(&text(p, "type"));
            let (pw, ph) = (f(p, "width"), f(p, "height"));
            parts.push(match p["kind"].as_str() {
                Some("door") => w.add(format!("IFCDOOR('{g}',$,{pname},$,$,#{ppl},#{shape},$,{},{},.DOOR.,.SINGLE_SWING_LEFT.,$)", r(ph), r(pw))),
                Some("window") => w.add(format!("IFCWINDOW('{g}',$,{pname},$,$,#{ppl},#{shape},$,{},{},.WINDOW.,.SINGLE_PANEL.,$)", r(ph), r(pw))),
                _ => w.element(panel_cat, format!("IFCPLATE('{g}',$,{pname},$,$,#{ppl},#{shape},$,.CURTAIN_PANEL.)")),
            });
        }
        for m in x["mullions"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|_| mullions) {
            let mpl = w.placement(Some(pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let shape = brep_of(w, body, &tris_of(m), elev);
            let g = w.guid_of(doc, id, 0x4d55_0000 + m["index"].as_u64().unwrap_or(0));
            parts.push(w.element(mullion_cat, format!("IFCMEMBER('{g}',$,{},$,$,#{mpl},#{shape},$,.MULLION.)", s(&text(m, "type")))));
        }
        if !parts.is_empty() {
            w.rel(id.0 ^ 0x4357, "IFCRELAGGREGATES", format!("#{cw},({})", refs(&parts)));
        }
    }
}

fn raised_tris(x: &Value, dz: f64) -> Vec<[V3; 3]> {
    tris_of(x)
        .into_iter()
        .map(|t| {
            t.map(|mut p| {
                p.z += dz;
                p
            })
        })
        .collect()
}

/// Stairs: an IfcStair aggregating its flights and landings (a ramp: an IfcRamp, its runs
/// IfcRampFlight); railings on their own; a multistory one in each storey it is repeated in.
pub fn stairs(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::r;
    use bimopen_model::Category;
    let (stair_cat, ramp_cat, railing_cat) = (Category::Kind("Stair"), Category::Kind("Ramp"), Category::Kind("Railing"));
    let body = w.body;
    let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
    for x in items.iter().filter(|x| x["kind"] == "stair") {
        let id = id_of(x, "id");
        let ramp = x["ramp"].as_bool().unwrap_or(false);
        let cat = if ramp { ramp_cat } else { stair_cat };
        if w.class(cat).is_none() {
            continue;
        }
        let name = text(x, "type");
        let flights = x["flights"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let turn = (flights.len() == 2).then(|| v2(&flights[0]["dir"]).dot(v2(&flights[1]["dir"])));
        let kind = match (flights.len(), turn) {
            (1, _) => ".STRAIGHT_RUN_STAIR.",
            (2, Some(d)) if d < -0.9 => ".HALF_TURN_STAIR.",
            (2, Some(d)) if d.abs() < 0.1 => ".QUARTER_TURN_STAIR.",
            (2, Some(d)) if d > 0.9 => ".STRAIGHT_RUN_STAIR.",
            _ => ".USERDEFINED.",
        };
        for (k, sv) in x["storeys"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().enumerate() {
            let (base, dz) = (ElementId(sv[0].as_u64().unwrap_or(0)), sv[1].as_f64().unwrap_or(0.0));
            let Some(&(_, storey_pl, elev)) = w.storeys.get(&base) else { continue };
            let key = id.0 ^ ((k as u64) << 40);
            let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let g = w.guid_of(doc, id, (k as u64) << 40);
            let stair = if ramp {
                let kind = match (flights.len(), turn) {
                    (1, _) => ".STRAIGHT_RUN_RAMP.",
                    (2, Some(d)) if d < -0.9 => ".HALF_TURN_RAMP.",
                    (2, Some(d)) if d.abs() < 0.1 => ".QUARTER_TURN_RAMP.",
                    (2, Some(d)) if d > 0.9 => ".TWO_STRAIGHT_RUN_RAMP.",
                    _ => ".USERDEFINED.",
                };
                w.element(ramp_cat, format!("IFCRAMP('{g}',$,{},$,$,#{pl},$,{},{kind})", s(&name), s(&text(x, "mark"))))
            } else {
                w.element(stair_cat, format!("IFCSTAIR('{g}',$,{},$,$,#{pl},$,{},{kind})", s(&name), s(&text(x, "mark"))))
            };
            if k == 0 {
                w.done.insert(id, stair);
            }
            w.contained.entry(Some(base)).or_default().push(stair);
            let mut parts = Vec::new();
            for (i, fl) in flights.iter().enumerate() {
                let fpl = w.placement(Some(pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
                let shape = brep_of(w, body, &raised_tris(fl, dz), elev);
                let g = w.guid_of(doc, id, ((k as u64) << 40) ^ (0x5346_0000 + i as u64));
                if ramp {
                    parts.push(w.add(format!("IFCRAMPFLIGHT('{g}',$,{},$,$,#{fpl},#{shape},$,.STRAIGHT.)", s(&format!("{name} {}", i + 1)))));
                    continue;
                }
                let risers = fl["risers"].as_u64().unwrap_or(0);
                parts.push(w.add(format!(
                    "IFCSTAIRFLIGHT('{g}',$,{},$,$,#{fpl},#{shape},$,{},{},{},{},.STRAIGHT.)",
                    s(&format!("{name} {}", i + 1)),
                    risers,
                    risers.saturating_sub(1),
                    r(f(fl, "riser")),
                    r(f(fl, "tread"))
                )));
            }
            for (i, lm) in x["landings"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().enumerate() {
                let lpl = w.placement(Some(pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
                let wrapped = serde_json::json!({ "tris": lm });
                let shape = brep_of(w, body, &raised_tris(&wrapped, dz), elev);
                let g = w.guid_of(doc, id, ((k as u64) << 40) ^ (0x534c_0000 + i as u64));
                parts.push(w.add(format!("IFCSLAB('{g}',$,{},$,$,#{lpl},#{shape},$,.LANDING.)", s(&format!("{name} {}", bimopen_i18n::tr("Pianerottolo"))))));
            }
            if !parts.is_empty() {
                w.rel(key ^ 0x5341, "IFCRELAGGREGATES", format!("#{stair},({})", refs(&parts)));
            }
        }
    }
    if w.class(railing_cat).is_none() {
        return;
    }
    for x in items.iter().filter(|x| x["kind"] == "railing") {
        let id = id_of(x, "id");
        for (k, sv) in x["storeys"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().enumerate() {
            let (level, dz) = (ElementId(sv[0].as_u64().unwrap_or(0)), sv[1].as_f64().unwrap_or(0.0));
            let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
            let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let shape = brep_of(w, body, &raised_tris(x, dz), elev);
            let g = w.guid_of(doc, id, (k as u64) << 40);
            let kind = if x["hosted"].as_bool().unwrap_or(false) { ".HANDRAIL." } else { ".GUARDRAIL." };
            let el = w.element(railing_cat, format!("IFCRAILING('{g}',$,{},$,$,#{pl},#{shape},{},{kind})", s(&text(x, "type")), s(&text(x, "mark"))));
            if k == 0 {
                w.done.insert(id, el);
            }
            w.contained.entry(Some(level)).or_default().push(el);
        }
    }
}

/// The site: terrains and sub-areas as geographic elements of type TERRAIN (their «Export to
/// IFC» and «Export to IFC As» respected), building pads as base slabs.
pub fn site(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use bimopen_model::Category;
    let body = w.body;
    let items = data.as_array().map(Vec::as_slice).unwrap_or(&[]);
    for x in items.iter().filter(|x| x["kind"] == "terrain" || x["kind"] == "subarea") {
        let cat = if x["kind"] == "terrain" { Category::Terrain } else { Category::SubArea };
        if x["export"].as_bool() == Some(false) || w.class(cat).is_none() {
            continue;
        }
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let tris = tris_of(x);
        if tris.is_empty() {
            continue;
        }
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep_of(w, body, &tris, elev);
        let g = w.guid_of(doc, id, 0);
        let (entity, predefined) = (text(x, "entity"), text(x, "predefined"));
        let entity = if entity.is_empty() { "IFCGEOGRAPHICELEMENT".to_string() } else { entity.to_uppercase() };
        let predefined = if predefined.is_empty() { "TERRAIN".to_string() } else { predefined.to_uppercase() };
        let el = w.element(cat, format!("{entity}('{g}',$,{},$,$,#{pl},#{shape},{},.{predefined}.)", s(&text(x, "name")), s(&text(x, "mark"))));
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
    }
    if w.class(Category::BuildingPad).is_none() {
        return;
    }
    for x in items.iter().filter(|x| x["kind"] == "pad") {
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep_of(w, body, &tris_of(x), elev);
        let g = w.guid_of(doc, id, 0);
        let slab =
            w.element(Category::BuildingPad, format!("IFCSLAB('{g}',$,{},$,$,#{pl},#{shape},{},.BASESLAB.)", s(&text(x, "type_name")), s(&text(x, "mark"))));
        w.done.insert(id, slab);
        w.contained.entry(Some(level)).or_default().push(slab);
    }
}

/// A category by its key: a registered one, or a built-in one by name.
fn category_of(key: &str) -> Option<bimopen_model::Category> {
    use bimopen_model::Category as C;
    Some(match key {
        "Furniture" => C::Furniture,
        "Casework" => C::Casework,
        "Plumbing" => C::Plumbing,
        "Site" => C::Site,
        "Parking" => C::Parking,
        k => return C::registered(k),
    })
}

/// Components: furniture and sanitary terminals as faceted solids; casework is furniture too,
/// its object type saying what it is; site things geographic elements, parking spaces proxies.
pub fn components(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use bimopen_model::Category;
    let body = w.body;
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "component") {
        let Some(cat) = x["category"].as_str().and_then(category_of) else { continue };
        if w.class(cat).is_none() {
            continue;
        }
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = brep_of(w, body, &tris_of(x), elev);
        let g = w.guid_of(doc, id, 0);
        let (n, m) = (s(&text(x, "type_name")), s(&text(x, "mark")));
        let terminal = |kind: &str| format!("IFCSANITARYTERMINAL('{g}',$,{n},$,$,#{pl},#{shape},{m},.{kind}.)");
        let el = match x["what"].as_str().unwrap_or("") {
            "toilet" => w.element(Category::Plumbing, terminal("TOILETPAN")),
            "washbasin" => w.element(Category::Plumbing, terminal("WASHHANDBASIN")),
            "shower" => w.element(Category::Plumbing, terminal("SHOWER")),
            "bathtub" => w.element(Category::Plumbing, terminal("BATH")),
            "site" => w.element(Category::Site, format!("IFCGEOGRAPHICELEMENT('{g}',$,{n},$,$,#{pl},#{shape},{m},.NOTDEFINED.)")),
            "parking" => w.add(format!("IFCBUILDINGELEMENTPROXY('{g}',$,{n},$,$,#{pl},#{shape},{m},$)")),
            _ if cat == Category::Casework => w.element(Category::Casework, format!("IFCFURNITURE('{g}',$,{n},$,'Casework',#{pl},#{shape},{m},.USERDEFINED.)")),
            _ => w.element(Category::Furniture, format!("IFCFURNITURE('{g}',$,{n},$,$,#{pl},#{shape},{m},$)")),
        };
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
    }
}

/// The doors (`opening` "Door") or windows ("Window"): each fills the void its host made, as
/// IfcDoor or IfcWindow with its operation; their types.
pub fn fills(doc: &Document, data: &Value, w: &mut IfcWriter, opening: &str) {
    use crate::ifc_write::r;
    use std::collections::BTreeMap;
    let door = opening == "Door";
    if w.class(bimopen_model::Category::Kind(if door { "Door" } else { "Window" })).is_none() {
        return;
    }
    let body = w.body;
    let mut by_type: BTreeMap<ElementId, Vec<u64>> = BTreeMap::new();
    let mut types: BTreeMap<ElementId, (String, u64, String)> = BTreeMap::new();
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "opening" && x["opening"] == opening) {
        let (id, tid) = (id_of(x, "id"), id_of(x, "type_id"));
        let Some(v) = w.voids.get(&id).copied() else { continue };
        let (width, height) = (v.width, v.height);
        let fpl = w.placement(Some(v.placement), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let panel = [V2::new(0.0, -0.03), V2::new(width, -0.03), V2::new(width, 0.03), V2::new(0.0, 0.03)];
        let fshape = w.extrusion(body, &panel, 0.0, height, false);
        let g = w.guid_of(doc, id, 0);
        let (name, mark) = (s(&text(x, "type")), s(&text(x, "mark")));
        let parts = x["parts"].as_u64().unwrap_or(1);
        let own = Some(text(x, "operation")).filter(|o| !o.is_empty()).map(|o| format!(".{o}."));
        let line = if door {
            let op_type = own.unwrap_or_else(|| {
                match (parts >= 2, x["flip_hand"].as_bool().unwrap_or(false)) {
                    (true, _) => ".DOUBLE_DOOR_SINGLE_SWING.",
                    (false, false) => ".SINGLE_SWING_LEFT.",
                    (false, true) => ".SINGLE_SWING_RIGHT.",
                }
                .to_string()
            });
            format!("IFCDOOR('{g}',$,{name},$,$,#{fpl},#{fshape},{mark},{},{},.DOOR.,{op_type},$)", r(height), r(width))
        } else {
            let part = own.unwrap_or_else(|| if parts >= 2 { ".DOUBLE_PANEL_VERTICAL." } else { ".SINGLE_PANEL." }.to_string());
            format!("IFCWINDOW('{g}',$,{name},$,$,#{fpl},#{fshape},{mark},{},{},.WINDOW.,{part},$)", r(height), r(width))
        };
        let fill = w.add(line);
        w.rel(id.0 ^ 0x4649, "IFCRELFILLSELEMENT", format!("#{},#{fill}", v.entity));
        w.done.insert(id, fill);
        w.contained.entry(Some(v.level)).or_default().push(fill);
        by_type.entry(tid).or_default().push(fill);
        types.insert(tid, (text(x, "type_name"), parts, text(x, "operation")));
    }
    for (tid, objs) in &by_type {
        let Some((tname, parts, operation)) = types.get(tid) else { continue };
        let g = w.guid_of(doc, *tid, 0);
        let name = s(tname);
        let line = if door {
            let op = Some(operation.as_str()).filter(|o| !o.is_empty()).unwrap_or(if *parts >= 2 { "DOUBLE_DOOR_SINGLE_SWING" } else { "SINGLE_SWING_LEFT" });
            format!("IFCDOORTYPE('{g}',$,{name},$,$,$,$,$,$,.DOOR.,.{op}.,.F.,$)")
        } else {
            let op = Some(operation.as_str()).filter(|o| !o.is_empty()).unwrap_or(if *parts >= 2 { "DOUBLE_PANEL_VERTICAL" } else { "SINGLE_PANEL" });
            format!("IFCWINDOWTYPE('{g}',$,{name},$,$,$,$,$,$,.WINDOW.,.{op}.,.F.,$)")
        };
        let ty = w.add(line);
        w.rel(tid.0 ^ 0x5459, "IFCRELDEFINESBYTYPE", format!("({}),#{ty}", refs(objs)));
    }
}

/// The cuts of floors, roofs and ceilings: each an IfcOpeningElement voiding its exported host,
/// as tall as the part of the host it cuts, plumb or leaning as cut.
pub fn cuts(doc: &Document, data: &Value, w: &mut IfcWriter) {
    let body = w.body;
    let by_host: std::collections::BTreeMap<u64, &Value> =
        data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "cuts").filter_map(|x| Some((x["id"].as_u64()?, x))).collect();
    for (host, host_el) in w.done.clone() {
        let Some(x) = by_host.get(&host.0) else { continue };
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&id_of(x, "level")) else { continue };
        for c in x["cuts"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let (z0, z1) = (f(c, "z0"), f(c, "z1"));
            let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let shape = match c["outline"].as_array() {
                Some(o) => {
                    let pts: Vec<V2> = o.iter().map(v2).collect();
                    w.extrusion(body, &pts, z0 - elev, z1 - z0, false)
                }
                None => brep_of(w, body, &tris_of(c), elev),
            };
            let cid = id_of(c, "id");
            let g = w.guid_of(doc, cid, host.0 ^ 0x4f54);
            let name = match c["by"].as_str() {
                Some("shaft") => bimopen_i18n::tr("Apertura cavedio"),
                Some("cut") => bimopen_i18n::tr("Taglio apertura"),
                _ => bimopen_i18n::tr("Apertura"),
            };
            let opening = w.add(format!("IFCOPENINGELEMENT('{g}',$,{},$,$,#{pl},#{shape},{},.OPENING.)", s(name), s(&text(c, "mark"))));
            w.rel(cid.0 ^ host.0 ^ 0x4f55, "IFCRELVOIDSELEMENT", format!("#{host_el},#{opening}"));
        }
    }
}

/// Imported shapes and their families' instances: their triangles as tessellations, as the class
/// of their category (building element proxies while generic models), the class or family they
/// came from as their object type.
pub fn shapes(doc: &Document, data: &Value, w: &mut IfcWriter) {
    use crate::ifc_write::r;
    use bimopen_model::Category;
    let body = w.body;
    for x in data.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter(|x| x["kind"] == "shape") {
        let Ok(cat) = serde_json::from_value::<Category>(x["category"].clone()) else { continue };
        let (id, level) = (id_of(x, "id"), id_of(x, "level"));
        let class = if cat == Category::GenericModel {
            Some("IfcBuildingElementProxy".to_string())
        } else {
            match w.class(cat) {
                Some(c) => Some(c),
                None => continue,
            }
        };
        let Some(&(_, storey_pl, elev)) = w.storeys.get(&level) else { continue };
        let pl = w.placement(Some(storey_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let mut items = Vec::new();
        for part in x["parts"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let tris = part["tris"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            if tris.is_empty() {
                continue;
            }
            let coords: Vec<String> = part["points"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(|p| format!("({},{},{})", r(p[0].as_f64().unwrap_or(0.0)), r(p[1].as_f64().unwrap_or(0.0)), r(p[2].as_f64().unwrap_or(0.0) - elev)))
                .collect();
            let list = w.add(format!("IFCCARTESIANPOINTLIST3D(({}))", coords.join(",")));
            let tl: Vec<String> = tris
                .iter()
                .map(|t| format!("({},{},{})", t[0].as_u64().unwrap_or(0) + 1, t[1].as_u64().unwrap_or(0) + 1, t[2].as_u64().unwrap_or(0) + 1))
                .collect();
            let item = w.add(format!("IFCTRIANGULATEDFACESET(#{list},$,$,({}),$)", tl.join(",")));
            if let Some(c) = part["color"].as_array() {
                let ch = |i: usize| c.get(i).and_then(Value::as_u64).unwrap_or(0) as f64;
                let [cr, cg, cb] = [ch(0), ch(1), ch(2)].map(|c| r(c / 255.0));
                let colour = w.add(format!("IFCCOLOURRGB($,{cr},{cg},{cb})"));
                let rendering = w.add(format!("IFCSURFACESTYLERENDERING(#{colour},{},$,$,$,$,$,$,.NOTDEFINED.)", r(1.0 - ch(3) / 255.0)));
                let style = w.add(format!("IFCSURFACESTYLE($,.BOTH.,(#{rendering}))"));
                w.add(format!("IFCSTYLEDITEM(#{item},(#{style}),$)"));
            }
            items.push(item);
        }
        if items.is_empty() {
            continue;
        }
        let rep = w.add(format!("IFCSHAPEREPRESENTATION(#{body},'Body','Tessellation',({}))", refs(&items)));
        let shape = w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let g = w.guid_of(doc, id, 0);
        let entity = class.unwrap_or_default().to_ascii_uppercase();
        let tail = if matches!(entity.as_str(), "IFCDOOR" | "IFCWINDOW") { "$,$,$,$,$" } else { "$" };
        let line = format!("{entity}('{g}',$,{},$,{},#{pl},#{shape},{},{tail})", s(&text(x, "name")), s(&text(x, "object_type")), s(&text(x, "mark")));
        let el = if cat == Category::GenericModel { w.add(line) } else { w.element(cat, line) };
        w.done.insert(id, el);
        w.contained.entry(Some(level)).or_default().push(el);
    }
}
