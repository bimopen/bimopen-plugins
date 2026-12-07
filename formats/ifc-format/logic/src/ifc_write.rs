// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The IFC writer the export and the tools share: entities, placements, swept solids, material
//! layer sets; each tool writes its own elements through a registered exporter.

use crate::ifc_step::{encode as s, guid};
use bimopen_geom::V2;
use bimopen_model::{Category, Document, ElementId, Layer};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// An opening a host voided: its entity and placement, its size, the host's level.
#[derive(Clone, Copy, Debug)]
pub struct OpeningVoid {
    /// The `IfcOpeningElement`.
    pub entity: u64,
    /// Its local placement.
    pub placement: u64,
    /// Its width and height (m).
    pub width: f64,
    /// See `width`.
    pub height: f64,
    /// The host's level.
    pub level: ElementId,
}

/// The file being written, and what the exporters share.
pub struct IfcWriter {
    /// The DATA section so far.
    pub out: String,
    next: u64,
    seed: u64,
    salt: u64,
    /// "IFC4" or "IFC2X3".
    pub schema: &'static str,
    /// The body and axis representation contexts.
    pub body: u64,
    /// See `body`.
    pub axis_ctx: u64,
    /// The category-to-class overrides (category name → IFC class or "none").
    pub classes: serde_json::Value,
    /// Each level's storey: (entity, placement, elevation).
    pub storeys: BTreeMap<ElementId, (u64, u64, f64)>,
    /// The entities contained in each storey (`None`: the building).
    pub contained: BTreeMap<Option<ElementId>, Vec<u64>>,
    /// The elements written, by their entity (the mesh fallback skips them).
    pub done: BTreeMap<ElementId, u64>,
    /// The openings a host has voided, for what fills them.
    pub voids: BTreeMap<ElementId, OpeningVoid>,
    layer_sets: BTreeMap<ElementId, u64>,
    materials: BTreeMap<String, u64>,
    psets: BTreeMap<(u64, String), Vec<(String, String)>>,
    /// The project's identifier and the elements' own ones (others derive from the project's).
    project_uid: u128,
    uids: BTreeMap<ElementId, u128>,
    /// The project's materials by name: description, class, colour and transparency.
    material_defs: BTreeMap<String, (String, String, String, [u8; 3], u8)>,
    /// The registered categories' IFC class and label, by key.
    categories: BTreeMap<String, (Option<String>, String)>,
}

/// What the writer needs of the project (generic data, as a plugin queries it): its name, its
/// identifier, the elements' own identifiers and the materials.
pub fn project_data(doc: &Document) -> serde_json::Value {
    let uids: serde_json::Map<String, serde_json::Value> =
        doc.elements().filter_map(|e| doc.uid(e.id).map(|u| (e.id.0.to_string(), serde_json::json!(format!("{:032x}", u.0))))).collect();
    let materials: Vec<serde_json::Value> = doc
        .materials()
        .map(|(_, m)| serde_json::json!({ "name": m.name, "description": m.identity.description, "class": m.identity.class, "color": m.color, "transparency": m.transparency }))
        .collect();
    serde_json::json!({ "name": doc.info.name, "project_uid": format!("{:032x}", doc.project_uid().0), "uids": uids, "materials": materials })
}

impl IfcWriter {
    /// An empty file for `doc`.
    pub fn new(doc: &Document, schema: &'static str, classes: serde_json::Value) -> IfcWriter {
        IfcWriter::of_project(&project_data(doc), schema, classes)
    }
    /// An empty file for a project's data ([`project_data`]).
    pub fn of_project(p: &serde_json::Value, schema: &'static str, classes: serde_json::Value) -> IfcWriter {
        let name = p["name"].as_str().unwrap_or("");
        let seed = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        let hex = |v: &serde_json::Value| v.as_str().and_then(|t| u128::from_str_radix(t, 16).ok()).unwrap_or(0);
        let uids = p["uids"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((ElementId(k.parse().ok()?), hex(v)))).collect()).unwrap_or_default();
        // By name, as a material is looked up (trimmed, any case; the first of a name).
        let mut material_defs = BTreeMap::new();
        for m in p["materials"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let c = |i: usize| m["color"][i].as_u64().unwrap_or(0) as u8;
            let field = |k: &str| m[k].as_str().unwrap_or("").to_string();
            let v = (field("name"), field("description"), field("class"), [c(0), c(1), c(2)], m["transparency"].as_u64().unwrap_or(0) as u8);
            material_defs.entry(field("name").trim().to_ascii_lowercase()).or_insert(v);
        }
        let categories = p["categories"]
            .as_object()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), (v["ifc"].as_str().map(str::to_string), v["label"].as_str().unwrap_or(k).to_string()))).collect())
            .unwrap_or_default();
        IfcWriter {
            categories,
            project_uid: hex(&p["project_uid"]),
            uids,
            material_defs,
            out: String::new(),
            next: 1,
            seed,
            salt: 0,
            schema,
            body: 0,
            axis_ctx: 0,
            classes,
            storeys: BTreeMap::new(),
            contained: BTreeMap::new(),
            done: BTreeMap::new(),
            voids: BTreeMap::new(),
            layer_sets: BTreeMap::new(),
            materials: BTreeMap::new(),
            psets: BTreeMap::new(),
        }
    }
    /// Writes an entity; its number.
    pub fn add(&mut self, entity: impl AsRef<str>) -> u64 {
        let id = self.next;
        self.next += 1;
        let _ = writeln!(self.out, "#{id}={};", entity.as_ref());
        id
    }
    /// The GlobalId of what element `id` brings to the file under `role`: the element's own
    /// permanent identifier for role 0 (the element itself), one made from it otherwise. The
    /// same in every export.
    pub fn guid_of(&self, _doc: &Document, id: ElementId, role: u64) -> String {
        self.guid_id(id, role)
    }
    /// A category's label, as the project's data gives it for the kinds' own ones.
    pub fn category_label(&self, cat: Category) -> String {
        match cat {
            Category::Kind(k) => self.categories.get(k).map_or_else(|| cat.label().to_string(), |c| c.1.clone()),
            _ => cat.label().to_string(),
        }
    }
    /// The same from the project's data.
    pub fn guid_id(&self, id: ElementId, role: u64) -> String {
        let uid = self.uids.get(&id).map(|u| bimopen_model::Uid(*u)).unwrap_or_else(|| bimopen_model::Uid::derive(bimopen_model::Uid(self.project_uid), id));
        guid(uid.with_role(role).0)
    }
    /// A GlobalId for what belongs to no element (the site, the building, relationships).
    pub fn guid(&mut self, key: u64) -> String {
        self.salt += 1;
        let a = splitmix(self.seed ^ key.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ self.salt);
        let b = splitmix(a ^ 0xD1B5_4A32_D192_ED03);
        guid(((a as u128) << 64) | b as u128)
    }
    /// A 3D point.
    pub fn pt3(&mut self, x: f64, y: f64, z: f64) -> u64 {
        self.add(format!("IFCCARTESIANPOINT(({},{},{}))", r(x), r(y), r(z)))
    }
    /// A 2D point.
    pub fn pt2(&mut self, p: V2) -> u64 {
        self.add(format!("IFCCARTESIANPOINT(({},{}))", r(p.x), r(p.y)))
    }
    /// A 3D direction.
    pub fn dir3(&mut self, x: f64, y: f64, z: f64) -> u64 {
        self.add(format!("IFCDIRECTION(({},{},{}))", r(x), r(y), r(z)))
    }
    /// A local placement relative to `parent`, at `o`, with the x axis along `x_dir`.
    pub fn placement(&mut self, parent: Option<u64>, o: (f64, f64, f64), x_dir: V2) -> u64 {
        let p = self.pt3(o.0, o.1, o.2);
        let z = self.dir3(0.0, 0.0, 1.0);
        let x = self.dir3(x_dir.x, x_dir.y, 0.0);
        let ax = self.add(format!("IFCAXIS2PLACEMENT3D(#{p},#{z},#{x})"));
        self.add(format!("IFCLOCALPLACEMENT({},#{ax})", parent.map(|p| format!("#{p}")).unwrap_or("$".into())))
    }
    /// A closed 2D polyline.
    pub fn polyline(&mut self, poly: &[V2]) -> u64 {
        let mut ids: Vec<u64> = poly.iter().map(|p| self.pt2(*p)).collect();
        ids.push(ids[0]);
        self.add(format!("IFCPOLYLINE(({}))", refs(&ids)))
    }
    /// The IFC class a category is exported as: the override, else the category's own; `None`
    /// leaves it out ("Not exported").
    pub fn class(&self, cat: Category) -> Option<String> {
        let key = match cat {
            Category::Kind(k) => k.to_string(),
            c => format!("{c:?}"),
        };
        match self.classes.get(key.as_str()).and_then(serde_json::Value::as_str) {
            Some(c) if c.eq_ignore_ascii_case("none") || c.is_empty() => None,
            Some(c) => Some(c.to_string()),
            None => match cat {
                Category::Kind(k) if self.categories.contains_key(k) => {
                    Some(self.categories[k].0.clone().unwrap_or_else(|| "IfcBuildingElementProxy".to_string()))
                }
                _ => Some(cat.ifc_class().unwrap_or("IfcBuildingElementProxy").to_string()),
            },
        }
    }
    /// An element of a category, as its class says: the standard entity, or an
    /// `IfcBuildingElementProxy` with the same attributes and no predefined type.
    pub fn element(&mut self, cat: Category, line: String) -> u64 {
        let proxy = self.class(cat).is_some_and(|c| c.eq_ignore_ascii_case("IfcBuildingElementProxy"));
        if !proxy {
            return self.add(line);
        }
        let open = line.find('(').unwrap_or(0);
        let body = &line[open..];
        let cut = body.rfind(',').unwrap_or(body.len() - 1);
        self.add(format!("IFCBUILDINGELEMENTPROXY{},$)", &body[..cut]))
    }
    /// A body representation: a closed polygon (local xy) extruded along ±z.
    pub fn extrusion(&mut self, ctx: u64, poly: &[V2], z0: f64, depth: f64, down: bool) -> u64 {
        self.extrusion_with_voids(ctx, poly, &[], z0, depth, down)
    }
    /// Like [`IfcWriter::extrusion`], with holes through the profile.
    pub fn extrusion_with_voids(&mut self, ctx: u64, poly: &[V2], holes: &[Vec<V2>], z0: f64, depth: f64, down: bool) -> u64 {
        let rep = self.extrusion_rep(ctx, poly, holes, z0, depth, down);
        self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }
    /// The body representation of [`IfcWriter::extrusion_with_voids`], for a shape of several.
    pub fn extrusion_rep(&mut self, ctx: u64, poly: &[V2], holes: &[Vec<V2>], z0: f64, depth: f64, down: bool) -> u64 {
        let pl = self.polyline(poly);
        let prof = if holes.is_empty() {
            self.add(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{pl})"))
        } else {
            let inner: Vec<u64> = holes.iter().map(|h| self.polyline(h)).collect();
            self.add(format!("IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#{pl},({}))", refs(&inner)))
        };
        let o = self.pt3(0.0, 0.0, z0);
        let ax = self.add(format!("IFCAXIS2PLACEMENT3D(#{o},$,$)"));
        let d = self.dir3(0.0, 0.0, if down { -1.0 } else { 1.0 });
        let solid = self.add(format!("IFCEXTRUDEDAREASOLID(#{prof},#{ax},#{d},{})", r(depth)));
        self.add(format!("IFCSHAPEREPRESENTATION(#{ctx},'Body','SweptSolid',(#{solid}))"))
    }
    /// A closed faceted surface from a triangle mesh, `z0` below its coordinates.
    pub fn brep(&mut self, ctx: u64, mesh: &bimopen_geom::Mesh, z0: f64) -> u64 {
        let tris: Vec<[bimopen_geom::V3; 3]> = mesh.tris.iter().map(|t| t.p).collect();
        let solids = self.breps(&tris, z0);
        let rep = self.add(format!("IFCSHAPEREPRESENTATION(#{ctx},'Body','Brep',({}))", refs(&solids)));
        self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }
    /// Faceted breps of triangles, `z0` below their coordinates: one per connected group of faces
    /// (its points shared), as a brep's shell must be one piece.
    pub fn breps(&mut self, tris: &[[bimopen_geom::V3; 3]], z0: f64) -> Vec<u64> {
        let key = |p: &bimopen_geom::V3| [(p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64, ((p.z - z0) * 1e6).round() as i64];
        let mut index: BTreeMap<[i64; 3], usize> = BTreeMap::new();
        let mut pts: Vec<bimopen_geom::V3> = Vec::new();
        let faces: Vec<[usize; 3]> = tris
            .iter()
            .map(|t| {
                t.map(|p| {
                    *index.entry(key(&p)).or_insert_with(|| {
                        pts.push(p);
                        pts.len() - 1
                    })
                })
            })
            .filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2])
            .collect();
        // The connected groups: faces sharing a point.
        let mut parent: Vec<usize> = (0..pts.len()).collect();
        fn root(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        for f in &faces {
            let a = root(&mut parent, f[0]);
            for &v in &f[1..] {
                let b = root(&mut parent, v);
                parent[b] = a;
            }
        }
        let mut groups: BTreeMap<usize, Vec<[usize; 3]>> = BTreeMap::new();
        for f in &faces {
            let r = root(&mut parent, f[0]);
            groups.entry(r).or_default().push(*f);
        }
        let mut ids: BTreeMap<usize, u64> = BTreeMap::new();
        let mut out = Vec::new();
        for group in groups.values() {
            let mut fs = Vec::new();
            for f in group {
                let loop_ids: Vec<u64> = f
                    .iter()
                    .map(|&v| {
                        *ids.entry(v).or_insert_with(|| {
                            let p = pts[v];
                            self.pt3(p.x, p.y, p.z - z0)
                        })
                    })
                    .collect();
                let lp = self.add(format!("IFCPOLYLOOP(({}))", refs(&loop_ids)));
                let b = self.add(format!("IFCFACEOUTERBOUND(#{lp},.T.)"));
                fs.push(self.add(format!("IFCFACE((#{b}))")));
            }
            let shell = self.add(format!("IFCCLOSEDSHELL(({}))", refs(&fs)));
            out.push(self.add(format!("IFCFACETEDBREP(#{shell})")));
        }
        out
    }
    /// A relationship entity with a GlobalId of its own.
    pub fn rel(&mut self, key: u64, entity: &str, args: String) -> u64 {
        let g = self.guid(key);
        self.add(format!("{entity}('{g}',$,$,$,{args})"))
    }
    /// A property of `entity` in its set `set` (one set per name and entity, written by
    /// [`IfcWriter::flush_psets`]); `value` is the typed STEP value, as `IFCLABEL('x')`.
    pub fn property(&mut self, entity: u64, set: &str, name: &str, value: String) {
        let props = self.psets.entry((entity, set.to_string())).or_default();
        // A name repeated in a set takes a number.
        let mut n = name.to_string();
        let mut k = 1;
        while props.iter().any(|(p, _)| *p == n) {
            k += 1;
            n = format!("{name} {k}");
        }
        props.push((n, value));
    }
    /// Writes the property sets gathered by [`IfcWriter::property`].
    pub fn flush_psets(&mut self) {
        for ((entity, set), props) in std::mem::take(&mut self.psets) {
            let ids: Vec<u64> = props.iter().map(|(n, v)| self.add(format!("IFCPROPERTYSINGLEVALUE({},$,{v},$)", s(n)))).collect();
            let g = self.guid(entity ^ 0x5053);
            let ps = self.add(format!("IFCPROPERTYSET('{g}',$,{},$,({}))", s(&set), refs(&ids)));
            self.rel(entity ^ 0x5054, "IFCRELDEFINESBYPROPERTIES", format!("(#{entity}),#{ps}"));
        }
    }
    /// A type's material layer set, written once.
    pub fn layer_set(&mut self, doc: &Document, ctx: u64, type_id: ElementId, name: &str, layers: &[Layer]) -> u64 {
        let raw: Vec<(String, f64, String)> = layers.iter().map(|l| (l.material.clone(), l.thickness, l.function.label().to_string())).collect();
        let _ = doc;
        self.layer_set_of(ctx, type_id, name, &raw)
    }
    /// The same from each layer's material, thickness and function label.
    pub fn layer_set_of(&mut self, ctx: u64, type_id: ElementId, name: &str, layers: &[(String, f64, String)]) -> u64 {
        if let Some(id) = self.layer_sets.get(&type_id) {
            return *id;
        }
        let ids: Vec<u64> = layers
            .iter()
            .map(|(material, thickness, function)| {
                let name = if material.trim().is_empty() { bimopen_model::by_category_label().to_string() } else { material.clone() };
                let m = self.material_named(ctx, &name);
                self.add(format!("IFCMATERIALLAYER(#{m},{},$,{},$,{},$)", r(*thickness), s(&name), s(function)))
            })
            .collect();
        let set = self.add(format!("IFCMATERIALLAYERSET(({}),{},$)", refs(&ids), s(name)));
        self.layer_sets.insert(type_id, set);
        set
    }
    /// An `IfcMaterial` with its description and class, and its shaded colour and transparency
    /// as a surface style; written once per name.
    pub fn material(&mut self, _doc: &Document, ctx: u64, name: &str) -> u64 {
        self.material_named(ctx, name)
    }
    /// The same from the project's data.
    pub fn material_named(&mut self, ctx: u64, name: &str) -> u64 {
        if let Some(id) = self.materials.get(name) {
            return *id;
        }
        let key = name.trim().to_ascii_lowercase();
        let def = if key.is_empty() { None } else { self.material_defs.get(&key).cloned() };
        let id = match def {
            None => self.add(format!("IFCMATERIAL({},$,$)", s(name))),
            Some((real, description, class, color, transparency)) => {
                let opt = |t: &str| if t.trim().is_empty() { "$".to_string() } else { s(t) };
                let id = self.add(format!("IFCMATERIAL({},{},{})", s(&real), opt(&description), opt(&class)));
                let [cr, cg, cb] = color.map(|c| r(c as f64 / 255.0));
                let colour = self.add(format!("IFCCOLOURRGB($,{cr},{cg},{cb})"));
                let rendering = self.add(format!("IFCSURFACESTYLERENDERING(#{colour},{},$,$,$,$,$,$,.NOTDEFINED.)", r(transparency as f64 / 100.0)));
                let style = self.add(format!("IFCSURFACESTYLE({},.BOTH.,(#{rendering}))", s(&real)));
                let item = self.add(format!("IFCSTYLEDITEM($,(#{style}),$)"));
                let rep = self.add(format!("IFCSTYLEDREPRESENTATION(#{ctx},'Style','Material',(#{item}))"));
                self.add(format!("IFCMATERIALDEFINITIONREPRESENTATION($,$,(#{rep}),#{id})"));
                id
            }
        };
        self.materials.insert(name.to_string(), id);
        id
    }
}

fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Entity numbers as a STEP list.
pub fn refs(ids: &[u64]) -> String {
    ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",")
}

/// STEP REAL: always with a decimal point.
pub fn r(v: f64) -> String {
    let v = if v.abs() < 1e-9 { 0.0 } else { v };
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0');
    s.to_string()
}

/// A STEP boolean.
pub fn bool_(b: bool) -> &'static str {
    if b { ".T." } else { ".F." }
}
