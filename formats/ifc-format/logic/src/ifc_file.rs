// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! An IFC file from the model's generic data: the project, site, building and storeys; each
//! kind of element through its mapping ([`crate::ifc_map`]), the rest as their category's class
//! with their 3D shape; parameters as property sets, phases, materials and classifications.

use crate::ifc_step::{encode as s, guid};
use crate::ifc_write::{IfcWriter, r, refs};
use bimopen_geom::{V2, V3};
use bimopen_model::{Category, ElementId};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// What the file is made of: the project (`data` «project»), every kind's elements («model»),
/// every element's generic data («elements») and 3D bodies («bodies»).
pub struct Model<'a> {
    pub project: &'a Value,
    pub kinds: &'a Value,
    pub elements: &'a Value,
    pub bodies: &'a Value,
}

/// The kinds' mappings, in the order they write (hosts before what fills or cuts them).
const MAPPINGS: [fn(&Value, &mut IfcWriter); 17] = [
    crate::ifc_map_structure::columns,
    crate::ifc_map_structure::footings,
    crate::ifc_map_structure::framing,
    crate::ifc_map::walls,
    crate::ifc_map::curtain_walls,
    crate::ifc_map::floors,
    crate::ifc_map::roofs,
    crate::ifc_map::ceilings,
    crate::ifc_map::components,
    crate::ifc_map::model_lines,
    crate::ifc_map::rooms,
    crate::ifc_map::stairs,
    crate::ifc_map::site,
    crate::ifc_map::shapes,
    |d, w| crate::ifc_map::fills(d, w, "Door"),
    |d, w| crate::ifc_map::fills(d, w, "Window"),
    crate::ifc_map::cuts,
];

fn v2(p: &Value) -> V2 {
    V2::new(p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0))
}

/// The file. Options: `"schema"` ("IFC4" | "IFC2X3"), `"classes"` ({category: IFC class or
/// "none"}), `"psets"` ([{"name", "properties"}]); `file` its name, `date` today's.
pub fn write(m: &Model, a: &Value, file: &str, date: &str) -> String {
    let schema = if a.get("schema").and_then(Value::as_str).is_some_and(|v| v.eq_ignore_ascii_case("IFC2X3")) { "IFC2X3" } else { "IFC4" };
    let p = m.project;
    let mut w = IfcWriter::of_project(p, schema, a.get("classes").cloned().unwrap_or(Value::Null));
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let element = |id: ElementId| &m.elements[id.0.to_string()];

    // Context and units.
    let origin = w.pt3(0.0, 0.0, 0.0);
    let zdir = w.dir3(0.0, 0.0, 1.0);
    let xdir = w.dir3(1.0, 0.0, 0.0);
    let world = w.add(format!("IFCAXIS2PLACEMENT3D(#{origin},#{zdir},#{xdir})"));
    let ctx3 = w.add(format!("IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{world},$)"));
    w.body = w.add(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{ctx3},$,.MODEL_VIEW.,$)"));
    w.axis_ctx = w.add(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,#{ctx3},$,.GRAPH_VIEW.,$)"));
    let units: Vec<u64> = [".LENGTHUNIT.,$,.METRE.", ".AREAUNIT.,$,.SQUARE_METRE.", ".VOLUMEUNIT.,$,.CUBIC_METRE.", ".PLANEANGLEUNIT.,$,.RADIAN."]
        .iter()
        .map(|u| w.add(format!("IFCSIUNIT(*,{u})")))
        .collect();
    let ua = w.add(format!("IFCUNITASSIGNMENT(({}))", refs(&units)));
    let puid = p["project_uid"].as_str().and_then(|t| u128::from_str_radix(t, 16).ok()).unwrap_or(0);
    let g = if puid == 0 { w.guid(0) } else { guid(puid) };
    let project = w.add(format!("IFCPROJECT('{g}',$,{},{},$,$,$,(#{ctx3}),#{ua})", s(&text(p, "name")), s(&text(p, "number"))));

    // Spatial structure: site → building → storeys.
    let site_pl = w.placement(None, (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
    let g = w.guid(1);
    let address = text(p, "address");
    let site = w.add(format!("IFCSITE('{g}',$,'Site',$,$,#{site_pl},$,$,.ELEMENT.,$,$,$,{},$)", if address.is_empty() { "$".into() } else { s(&address) }));
    let bld_pl = w.placement(Some(site_pl), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
    let g = w.guid(2);
    let building = w.add(format!("IFCBUILDING('{g}',$,'Building',$,$,#{bld_pl},$,$,.ELEMENT.,$,$,$)"));
    w.rel(3, "IFCRELAGGREGATES", format!("#{project},(#{site})"));
    w.rel(4, "IFCRELAGGREGATES", format!("#{site},(#{building})"));
    let levels = p["levels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    for l in levels {
        let (id, elevation) = (ElementId(l["id"].as_u64().unwrap_or(0)), l["elevation"].as_f64().unwrap_or(0.0));
        let pl = w.placement(Some(bld_pl), (0.0, 0.0, elevation), V2::new(1.0, 0.0));
        let g = w.guid_id(id, 0);
        let st = w.add(format!("IFCBUILDINGSTOREY('{g}',$,{},$,$,#{pl},$,$,.ELEMENT.,{})", s(&text(l, "name")), r(elevation)));
        w.storeys.insert(id, (st, pl, elevation));
    }
    if !w.storeys.is_empty() {
        let list: Vec<u64> = w.storeys.values().map(|v| v.0).collect();
        w.rel(5, "IFCRELAGGREGATES", format!("#{building},({})", refs(&list)));
    }

    // Each kind's elements.
    for map in MAPPINGS {
        map(m.kinds, &mut w);
    }
    // Grids, contained in the lowest storey.
    if let Some(first) = levels.first().map(|l| ElementId(l["id"].as_u64().unwrap_or(0))) {
        let (mut u, mut v) = (Vec::new(), Vec::new());
        for gr in p["grids"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let (ga, gb) = (v2(&gr["a"]), v2(&gr["b"]));
            let a = w.pt2(ga);
            let b = w.pt2(gb);
            let pl = w.add(format!("IFCPOLYLINE((#{a},#{b}))"));
            let axis = w.add(format!("IFCGRIDAXIS({},#{pl},.T.)", s(&text(gr, "name"))));
            let d = gb - ga;
            if d.y.abs() > d.x.abs() { u.push(axis) } else { v.push(axis) }
        }
        if !u.is_empty() && !v.is_empty() {
            let gpl = w.placement(Some(w.storeys[&first].1), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
            let g = w.guid(6);
            let grid = w.add(format!("IFCGRID('{g}',$,'Grid',$,$,#{gpl},$,({}),({}),$,$)", refs(&u), refs(&v)));
            w.contained.entry(Some(first)).or_default().push(grid);
        }
    }
    // The rest as meshes.
    let body = w.body;
    let mut classes: BTreeMap<ElementId, String> = BTreeMap::new();
    let mut mats: BTreeMap<ElementId, String> = BTreeMap::new();
    let mut bodies: Vec<(ElementId, &Value)> =
        m.bodies.as_object().map(|o| o.iter().filter_map(|(k, v)| Some((ElementId(k.parse().ok()?), v))).collect()).unwrap_or_default();
    bodies.sort_by_key(|b| b.0);
    for (id, b) in &bodies {
        if let Some(mat) = b["material"].as_str() {
            mats.insert(*id, mat.to_string());
        }
        let tris: Vec<[V3; 3]> = b["tris"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|t| [0, 1, 2].map(|i| V3::new(t[i][0].as_f64().unwrap_or(0.0), t[i][1].as_f64().unwrap_or(0.0), t[i][2].as_f64().unwrap_or(0.0))))
                    .collect()
            })
            .unwrap_or_default();
        if w.done.contains_key(id) || tris.is_empty() {
            continue;
        }
        let Ok(cat) = serde_json::from_value::<Category>(b["category"].clone()) else { continue };
        let Some(class) = w.class(cat) else { continue };
        let level = element(*id)["level"].as_u64().map(ElementId).filter(|l| w.storeys.contains_key(l));
        let (parent, z) = level.map_or((bld_pl, 0.0), |l| (w.storeys[&l].1, w.storeys[&l].2));
        let pl = w.placement(Some(parent), (0.0, 0.0, 0.0), V2::new(1.0, 0.0));
        let shape = mesh(&mut w, schema, body, &tris, z);
        let pds = w.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{shape}))"));
        let ty = text(element(*id), "type");
        let tag = if ty.is_empty() { "$".into() } else { s(&ty) };
        let attrs = match (class.eq_ignore_ascii_case("IfcCovering"), schema) {
            (true, _) => ",.CEILING.",
            (false, "IFC4") => ",$",
            _ => "",
        };
        let g = w.guid_id(*id, 0);
        let el = w.add(format!("{}('{g}',$,{},$,{tag},#{pl},#{pds},${attrs})", class.to_uppercase(), s(&format!("{}:{}", w.category_label(cat), id.0))));
        w.contained.entry(level).or_default().push(el);
        w.done.insert(*id, el);
        classes.insert(*id, class);
    }

    // What every written element carries: its parameters, phases, material and codes.
    let user_psets: Vec<(String, Vec<String>)> = a
        .get("psets")
        .and_then(Value::as_array)
        .map(|v| {
            v.iter()
                .filter_map(|p| {
                    let props = p.get("properties")?.as_array()?.iter().filter_map(Value::as_str).map(String::from).collect();
                    Some((p.get("name")?.as_str()?.to_string(), props))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut materials: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut codes: BTreeMap<(String, String, String), Vec<u64>> = BTreeMap::new();
    let phase = (p["phases"].as_u64().unwrap_or(0) as usize).saturating_sub(1);
    for (id, el) in w.done.clone() {
        let e = element(id);
        property_sets(&mut w, e, el, &user_psets);
        if e["phased"].as_bool().unwrap_or(false) {
            let class = classes
                .get(&id)
                .cloned()
                .unwrap_or_else(|| serde_json::from_value::<Category>(e["category"].clone()).ok().and_then(|c| w.class(c)).unwrap_or_default());
            phase_properties(&mut w, e, el, &class, phase);
        }
        if let Some(mat) = mats.get(&id).filter(|_| classes.contains_key(&id)) {
            let mid = w.material_named(body, mat);
            materials.entry(mid).or_default().push(el);
        }
        for c in e["codes"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let t = |i: usize| c[i].as_str().unwrap_or("").to_string();
            codes.entry((t(0), t(1), t(2))).or_default().push(el);
        }
    }
    for (mid, els) in materials {
        w.rel(mid ^ 0x4d41, "IFCRELASSOCIATESMATERIAL", format!("({}),#{mid}", refs(&els)));
    }
    classifications(&mut w, codes);
    w.flush_psets();
    for (level, els) in std::mem::take(&mut w.contained) {
        let host = level.map_or(building, |l| w.storeys[&l].0);
        w.rel(6, "IFCRELCONTAINEDINSPATIALSTRUCTURE", format!("({}),#{host}", refs(&els)));
    }

    // «Export to IFC As» of the element, else of its type: its entity renamed, its first eight
    // attributes kept and the predefined type left unset.
    let renames: Vec<(u64, String)> = w.done.iter().filter_map(|(id, ent)| element(*id)["ifc_class"].as_str().map(|c| (*ent, c.to_uppercase()))).collect();
    for (ent, cls) in renames {
        let head = format!("#{ent}=");
        let Some(start) = w.out.find(&head) else { continue };
        let end = w.out[start..].find(";\n").map_or(w.out.len(), |e| start + e);
        let line = &w.out[start + head.len()..end];
        let Some(open) = line.find('(') else { continue };
        let body = &line[open + 1..line.len().saturating_sub(1)];
        let (mut depth, mut cut, mut n) = (0i32, body.len(), 0);
        for (i, ch) in body.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    n += 1;
                    if n == 8 {
                        cut = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let new = format!("{cls}({},$)", &body[..cut]);
        w.out.replace_range(start + head.len()..end, &new);
    }

    let mut out = String::new();
    let _ = write!(
        out,
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [ReferenceView]'),'2;1');\nFILE_NAME({},'{date}',(''),(''),'BIMopen','BIMopen','');\nFILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        s(file),
        w.out
    );
    out
}

/// A triangle mesh: `IfcTriangulatedFaceSet` in IFC4, a faceted B-rep in IFC2X3; z relative to
/// the storey at `z0`.
fn mesh(w: &mut IfcWriter, schema: &str, body: u64, tris: &[[V3; 3]], z0: f64) -> u64 {
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut index: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    let mut faces = Vec::new();
    for t in tris {
        let f = t.map(|p| {
            let k = [(p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64, ((p.z - z0) * 1e6).round() as i64];
            *index.entry(k).or_insert_with(|| {
                pts.push([p.x, p.y, p.z - z0]);
                pts.len() - 1
            })
        });
        if f[0] != f[1] && f[1] != f[2] && f[0] != f[2] {
            faces.push(f);
        }
    }
    let (kind, item) = if schema == "IFC4" {
        let list = pts.iter().map(|p| format!("({},{},{})", r(p[0]), r(p[1]), r(p[2]))).collect::<Vec<_>>().join(",");
        let pl = w.add(format!("IFCCARTESIANPOINTLIST3D(({list}))"));
        let idx = faces.iter().map(|f| format!("({},{},{})", f[0] + 1, f[1] + 1, f[2] + 1)).collect::<Vec<_>>().join(",");
        ("Tessellation", vec![w.add(format!("IFCTRIANGULATEDFACESET(#{pl},$,$,({idx}),$)"))])
    } else {
        ("Brep", w.breps(tris, z0))
    };
    w.add(format!("IFCSHAPEREPRESENTATION(#{body},'Body','{kind}',({}))", refs(&item)))
}

/// The element's parameters as property sets: one per parameter group (`BIMopen_<group>`),
/// then the user-defined sets, each with the parameters it names.
fn property_sets(w: &mut IfcWriter, e: &Value, el: u64, user: &[(String, Vec<String>)]) {
    let params: Vec<(String, String, String)> = e["params"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| (p[0].as_str().unwrap_or("").to_string(), p[1].as_str().unwrap_or("").to_string(), p[2].as_str().unwrap_or("").to_string()))
                .collect()
        })
        .unwrap_or_default();
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (group, name, v) in &params {
        if !v.is_empty() {
            groups.entry(format!("BIMopen_{group}")).or_default().push((name.clone(), v.clone()));
        }
    }
    for (name, props) in user {
        let list = props.iter().filter_map(|n| params.iter().find(|p| &p.1 == n).map(|p| (n.clone(), p.2.clone()))).collect();
        groups.insert(name.clone(), list);
    }
    for (set, props) in groups {
        for (n, v) in props {
            w.property(el, &set, &n, format!("IFCLABEL({})", s(&v)));
        }
    }
}

/// The element's phase status in the last phase, in its class's common set, and its phases.
fn phase_properties(w: &mut IfcWriter, e: &Value, entity: u64, class: &str, phase: usize) {
    let c = e["created"].as_u64().unwrap_or(0) as usize;
    let d = e["demolished"].as_u64().map(|d| d as usize);
    if let Some(status) = bimopen_model::phase_status(c, d, phase) {
        w.property(entity, &common_pset(&class.to_uppercase()), "Status", format!("IFCLABEL('{}')", status.ifc()));
    }
    let field = |k: &str| e[k].as_str().unwrap_or("").to_string();
    w.property(entity, "BIMopen_Phases", "PhaseCreated", format!("IFCLABEL({})", s(&field("created_name"))));
    w.property(entity, "BIMopen_Phases", "PhaseDemolished", format!("IFCLABEL({})", s(&field("demolished_name"))));
}

/// The common property set of an IFC class, by the standard's naming.
fn common_pset(class: &str) -> String {
    const NAMES: [(&str, &str); 18] = [
        ("IFCWALL", "Wall"),
        ("IFCWALLSTANDARDCASE", "Wall"),
        ("IFCCURTAINWALL", "CurtainWall"),
        ("IFCDOOR", "Door"),
        ("IFCWINDOW", "Window"),
        ("IFCSLAB", "Slab"),
        ("IFCROOF", "Roof"),
        ("IFCCOVERING", "Covering"),
        ("IFCCOLUMN", "Column"),
        ("IFCBEAM", "Beam"),
        ("IFCSTAIR", "Stair"),
        ("IFCRAMP", "Ramp"),
        ("IFCRAILING", "Railing"),
        ("IFCPLATE", "Plate"),
        ("IFCMEMBER", "Member"),
        ("IFCFURNISHINGELEMENT", "FurnishingElement"),
        ("IFCSANITARYTERMINAL", "SanitaryTerminalTypeCommon"),
        ("IFCBUILDINGELEMENTPROXY", "BuildingElementProxy"),
    ];
    match NAMES.iter().find(|(c, _)| *c == class) {
        Some((_, n)) if n.ends_with("Common") => format!("Pset_{n}"),
        Some((_, n)) => format!("Pset_{n}Common"),
        None => "Pset_ElementCommon".into(),
    }
}

/// The classification codes: an `IfcClassification` per system, an `IfcClassificationReference`
/// per code, related to the entities that have it.
fn classifications(w: &mut IfcWriter, by_code: BTreeMap<(String, String, String), Vec<u64>>) {
    let mut systems: BTreeMap<String, u64> = BTreeMap::new();
    for ((system, code, title), objects) in by_code {
        let sys = *systems.entry(system.clone()).or_insert_with(|| w.add(format!("IFCCLASSIFICATION($,$,$,{},$,$,$)", s(&system))));
        let title = if title.is_empty() { "$".to_string() } else { s(&title) };
        let reference = w.add(format!("IFCCLASSIFICATIONREFERENCE($,{},{title},#{sys},$,$)", s(&code)));
        let g = w.guid(0x4946);
        w.add(format!("IFCRELASSOCIATESCLASSIFICATION('{g}',$,$,$,({}),#{reference})", refs(&objects)));
    }
}
