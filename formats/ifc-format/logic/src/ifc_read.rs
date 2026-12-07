// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The IFC reader of Import IFC (moved here from the imported-shape tool): a STEP physical file (ISO 10303-21, IFC2x3 or IFC4) read for
//! an import into the open project. Storeys become levels; every product with a body becomes an
//! imported shape with its triangulated geometry ([`bimopen_ifc_format_logic::ifc_geom`]), its file, class,
//! the object it is a part of, its property sets and materials; spaces become rooms. What is
//! left out, and what was approximated, is counted in the notes and in the [`ImportReport`].

use bimopen_geom::V2;
use crate::ifc_geom::{Geo, M4, Part};
use crate::ifc_step::Arg;
use crate::ifc_step::Step;
use bimopen_imported_shape::{AXIS_PROPERTY, ImportedMaterial, ShapePart};
use std::collections::{BTreeMap, HashMap};

/// A placement in the plane, with its height: origin and the direction of its x axis.
#[derive(Clone, Copy, Debug)]
struct Xf {
    o: V2,
    z: f64,
    x: V2,
}

impl Xf {
    fn of(m: &M4) -> Xf {
        let x = m.x.xy();
        Xf { o: m.t.xy(), z: m.t.z, x: if x.len() > 1e-9 { x.normalized() } else { V2::new(1.0, 0.0) } }
    }
    fn point(&self, p: V2) -> V2 {
        self.o + self.x * p.x + self.x.perp() * p.y
    }
}

/// Classes with a shape that is not a building's solid: voids, annotations, zones.
const NOT_PHYSICAL: [&str; 10] = [
    "IFCOPENINGELEMENT",
    "IFCOPENINGSTANDARDCASE",
    "IFCVIRTUALELEMENT",
    "IFCANNOTATION",
    "IFCGRID",
    "IFCSPATIALZONE",
    "IFCEXTERNALSPATIALELEMENT",
    "IFCBUILDINGSTOREY",
    "IFCBUILDING",
    "IFCSPACE",
];

/// What an import read and made, for the notes and for testing it over sample files.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ImportReport {
    /// The products with a shape, by class.
    pub products: BTreeMap<String, usize>,
    /// Products made into native elements (walls, floors, doors, windows, rooms).
    pub native: usize,
    /// Products kept as imported shapes.
    pub generic: usize,
    /// Products whose shape could not be read, by class.
    pub without_3d: BTreeMap<String, usize>,
    /// Products left out by the options, by class.
    pub left_out: BTreeMap<String, usize>,
    /// Voids, annotations and zones (not drawn as solids), by class.
    pub not_physical: BTreeMap<String, usize>,
    /// Geometry approximated, by what was done.
    pub approximated: BTreeMap<String, usize>,
    /// Geometry the reader does not know, by class.
    pub unsupported: BTreeMap<String, usize>,
    /// Triangles of the imported shapes.
    pub triangles: usize,
}

/// A room read from a space: its level's storey, where it is, number and name.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ISpace {
    /// Its storey (the file's entity number).
    pub storey: Option<u32>,
    /// Where it is in plan.
    pub point: V2,
    /// The height of its placement.
    pub z: f64,
    /// Its number (the IFC name).
    pub number: String,
    /// Its name (the IFC long name).
    pub name: String,
}

/// A product kept as its geometry.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct IShape {
    /// Its storey (the file's entity number).
    pub storey: Option<u32>,
    /// Its class, as the file writes it.
    pub class: String,
    /// Its name.
    pub name: String,
    /// Its GlobalId.
    pub guid: String,
    /// Its geometry.
    pub parts: Vec<ShapePart>,
    /// The identifier of the object it is a part of.
    pub parent: String,
    /// Its property sets: (set.name, value).
    pub properties: Vec<(String, String)>,
    /// Its materials, outside in.
    pub materials: Vec<ImportedMaterial>,
}

/// Metres per length unit, radians per plane angle unit: the project's units (IFCSIUNIT with
/// its prefix, or a conversion-based unit as feet or degrees).
fn units(s: &Step) -> (f64, f64) {
    let si = |a: &[Arg]| -> f64 {
        let prefix = match a.get(2) {
            Some(Arg::Enum(p)) => p.as_str(),
            _ => "",
        };
        match prefix {
            "EXA" => 1e18,
            "PETA" => 1e15,
            "TERA" => 1e12,
            "GIGA" => 1e9,
            "MEGA" => 1e6,
            "KILO" => 1e3,
            "HECTO" => 1e2,
            "DECA" => 1e1,
            "DECI" => 1e-1,
            "CENTI" => 1e-2,
            "MILLI" => 1e-3,
            "MICRO" => 1e-6,
            "NANO" => 1e-9,
            _ => 1.0,
        }
    };
    let factor = |id: u64, kind: &str, depth: usize| -> Option<f64> {
        fn go(s: &Step, id: u64, kind: &str, depth: usize, si: &dyn Fn(&[Arg]) -> f64) -> Option<f64> {
            let (c, a) = s.get(id)?;
            if !a.get(1).is_some_and(|t| t.enum_is(kind)) || depth > 4 {
                return None;
            }
            match c {
                "IFCSIUNIT" => Some(si(&a)),
                "IFCCONVERSIONBASEDUNIT" | "IFCCONVERSIONBASEDUNITWITHOFFSET" => {
                    let (_, m) = s.get(a.get(3)?.as_ref()?)?;
                    let v = m.first()?.num()?;
                    Some(v * m.get(1).and_then(Arg::as_ref).and_then(|u| go(s, u, kind, depth + 1, si)).unwrap_or(1.0))
                }
                _ => None,
            }
        }
        go(s, id, kind, depth, &si)
    };
    let assigned: Vec<u64> = s
        .of_class("IFCPROJECT")
        .next()
        .and_then(|p| s.get(p))
        .and_then(|(_, a)| a.get(8).and_then(Arg::as_ref))
        .and_then(|u| s.get(u))
        .map(|(_, a)| a.first().map(Arg::refs).unwrap_or_default())
        .unwrap_or_default();
    let find =
        |kind: &str| -> Option<f64> { assigned.iter().find_map(|u| factor(*u, kind, 0)).or_else(|| s.of_class("IFCSIUNIT").find_map(|u| factor(u, kind, 0))) };
    (find("LENGTHUNIT").unwrap_or(1.0), find("PLANEANGLEUNIT").unwrap_or(1.0))
}

/// Reads products through the geometry reader.
struct Reader<'g, 's, 'a> {
    g: &'g Geo<'s, 'a>,
}

impl Reader<'_, '_, '_> {
    /// The first vertical extruded solid of a body: its outline (in the object's frame), its
    /// bottom and height (relative to the object).
    fn extrusion(&self, item: u64, depth: usize) -> Option<(Vec<V2>, f64, f64)> {
        let (c, a) = self.g.s.get(item)?;
        match c {
            "IFCEXTRUDEDAREASOLID" => {
                let pos = self.g.axis(a.get(1).and_then(Arg::as_ref));
                let d = a.get(2).and_then(Arg::as_ref).and_then(|d| match self.g.s.get(d) {
                    Some(("IFCDIRECTION", v)) => {
                        let n = v.first()?.nums();
                        Some(bimopen_geom::V3::new(*n.first()?, n.get(1).copied().unwrap_or(0.0), n.get(2).copied().unwrap_or(0.0)).normalized())
                    }
                    _ => None,
                })?;
                let d = pos.dir(d);
                if d.z.abs() < 0.999 || pos.z.z.abs() < 0.999 {
                    return None;
                }
                let (outer, _) = self.g.profile(a.first()?.as_ref()?, 0).into_iter().next()?;
                let outline: Vec<V2> = outer.into_iter().map(|p| pos.apply(p.with_z(0.0)).xy()).collect();
                let len = a.get(3)?.num()? * self.g.unit;
                let (z0, h) = if d.z < 0.0 { (pos.t.z - len, len) } else { (pos.t.z, len) };
                (outline.len() >= 3).then_some((outline, z0, h))
            }
            "IFCBOOLEANCLIPPINGRESULT" | "IFCBOOLEANRESULT" if depth < 8 => self.extrusion(a.get(1)?.as_ref()?, depth + 1),
            _ => None,
        }
    }
    /// The representations of a product: (identifier, items).
    fn reps(&self, product: &[Arg]) -> Vec<(String, Vec<u64>)> {
        let s = self.g.s;
        let Some((_, pds)) = product.get(6).and_then(Arg::as_ref).and_then(|p| s.get(p)) else { return Vec::new() };
        pds.get(2)
            .map(Arg::refs)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|r| s.get(r))
            .map(|(_, r)| (r.get(1).and_then(Arg::text).unwrap_or_default(), r.get(3).map(Arg::refs).unwrap_or_default()))
            .collect()
    }
    fn body(&self, product: &[Arg]) -> Option<(Vec<V2>, f64, f64)> {
        self.reps(product)
            .into_iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("Body") || k.is_empty())
            .flat_map(|(_, items)| items)
            .find_map(|i| self.extrusion(i, 0))
    }
    fn axis_line(&self, product: &[Arg]) -> Option<(V2, V2)> {
        let items: Vec<u64> = self.reps(product).into_iter().filter(|(k, _)| k.eq_ignore_ascii_case("Axis")).flat_map(|(_, i)| i).collect();
        items.into_iter().find_map(|i| {
            let pts = self.g.curve(i, 0);
            (pts.len() >= 2).then(|| (pts[0].xy(), pts[pts.len() - 1].xy()))
        })
    }
    /// A product's body as parts in the world: "Body" (or the like) first, its bounding box
    /// when nothing else can be read.
    fn shape(&self, product: &[Arg], placement: &M4) -> Vec<Part> {
        let reps = self.reps(product);
        let rank = |k: &str| match k.to_ascii_lowercase().as_str() {
            "body" => Some(0),
            "facetation" => Some(1),
            "" => Some(2),
            "box" => Some(3),
            _ => None,
        };
        let mut ordered: Vec<(usize, Vec<u64>)> = reps.into_iter().filter_map(|(k, items)| rank(&k).map(|r| (r, items))).collect();
        ordered.sort_by_key(|r| r.0);
        for (rank, items) in ordered {
            let mut parts: Vec<Part> = items.into_iter().flat_map(|i| self.g.item(i, None, 0)).collect();
            if parts.iter().any(|p| !p.mesh.tris.is_empty()) {
                if rank == 3 {
                    *self.g.stats.borrow_mut().approximated.entry("bounding box for its body".into()).or_default() += 1;
                }
                for p in &mut parts {
                    crate::ifc_geom::transform(&mut p.mesh, placement);
                }
                return parts;
            }
        }
        Vec::new()
    }
}

fn shape_parts(parts: Vec<Part>) -> Vec<ShapePart> {
    // Parts of one colour are one mesh, of triangles whose corners are numbers (a malformed
    // file can give NaN or infinite ones, which would reach plans, 3D and the saved file).
    let mut by_color: Vec<(Option<[u8; 4]>, bimopen_geom::Mesh)> = Vec::new();
    for mut p in parts {
        p.mesh.tris.retain(|t| t.p.iter().all(|q| q.x.is_finite() && q.y.is_finite() && q.z.is_finite()));
        if p.mesh.tris.is_empty() {
            continue;
        }
        match by_color.iter_mut().find(|(c, _)| *c == p.color) {
            Some((_, m)) => m.extend(&p.mesh),
            None => by_color.push((p.color, p.mesh)),
        }
    }
    by_color.into_iter().map(|(color, m)| ShapePart::new(color, &m)).collect()
}

/// Counts the products of a file by class (the entities placed with a shape).
pub fn product_classes(bytes: &[u8]) -> Result<BTreeMap<String, usize>, String> {
    let s = Step::index(bytes).map_err(|e| bimopen_i18n::tr_dyn(&e).to_string())?;
    let mut out = BTreeMap::new();
    for id in products(&s) {
        *out.entry(s.class(id).unwrap_or_default().to_string()).or_default() += 1;
    }
    Ok(out)
}

/// Whether an object others are parts of is itself an element (not the project, a site, a
/// building or a storey).
fn is_part_whole(s: &Step, id: u64) -> bool {
    !matches!(s.class(id), Some("IFCPROJECT" | "IFCSITE" | "IFCBUILDING" | "IFCBUILDINGSTOREY" | "IFCSPACE") | None)
}

/// The products: entities whose seventh argument is a product definition shape.
fn products(s: &Step) -> Vec<u64> {
    s.ids().filter(|(id, _)| s.ref_arg(*id, 6).is_some_and(|r| s.class(r) == Some("IFCPRODUCTDEFINITIONSHAPE"))).map(|(id, _)| id).collect()
}

/// What an IFC file holds for an import: its storeys, the spaces and the shapes kept as
/// geometry.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Read {
    pub levels: Vec<(u32, String, f64)>,
    pub spaces: Vec<ISpace>,
    pub shapes: Vec<IShape>,
    pub report: ImportReport,
}

/// A product's own shape, as an imported shape.
fn shape_of(r: &Reader, id: u64, storey: Option<u32>) -> Option<IShape> {
    let (c, a) = r.g.s.get(id)?;
    let m = r.g.placement(a.get(5).and_then(Arg::as_ref), 0);
    let parts = shape_parts(r.shape(&a, &m));
    (!parts.is_empty()).then(|| IShape {
        storey,
        class: c.to_string(),
        name: a.get(2).and_then(Arg::text).unwrap_or_default(),
        guid: a.first().and_then(Arg::text).unwrap_or_default(),
        parts,
        parent: String::new(),
        properties: Vec::new(),
        materials: Vec::new(),
    })
}

/// A value of a property as text.
fn value_text(a: &Arg, unit: f64, length: bool) -> Option<String> {
    let num = |v: f64| {
        let v = if length { v * unit } else { v };
        let t = format!("{v:.4}");
        let t = t.trim_end_matches('0').trim_end_matches('.').to_string();
        if t == "-0" { "0".to_string() } else { t }
    };
    match a {
        Arg::Str(s) => Some(s.clone()),
        Arg::Num(v) => Some(num(*v)),
        Arg::Enum(e) if e == "T" => Some(bimopen_i18n::tr("Sì").to_string()),
        Arg::Enum(e) if e == "F" => Some(bimopen_i18n::tr("No").to_string()),
        Arg::Enum(e) => Some(e.clone()),
        Arg::Typed(t, inner) => value_text(inner, unit, t.contains("LENGTH")),
        Arg::List(l) => Some(l.iter().filter_map(|x| value_text(x, unit, length)).collect::<Vec<_>>().join(", ")),
        _ => None,
    }
}

/// The property sets and quantities of each object: (set.name, value), in the file's order.
fn properties(s: &Step, unit: f64) -> HashMap<u64, Vec<(String, String)>> {
    let mut out: HashMap<u64, Vec<(String, String)>> = HashMap::new();
    for rel in s.of_class("IFCRELDEFINESBYPROPERTIES").collect::<Vec<_>>() {
        let Some((_, a)) = s.get(rel) else { continue };
        let objects = a.get(4).map(Arg::refs).unwrap_or_default();
        let Some(def) = a.get(5).and_then(Arg::as_ref) else { continue };
        let Some((class, d)) = s.get(def) else { continue };
        let set = d.get(2).and_then(Arg::text).unwrap_or_default();
        let items = match class {
            "IFCPROPERTYSET" => d.get(4),
            "IFCELEMENTQUANTITY" => d.get(5),
            _ => None,
        };
        let mut rows = Vec::new();
        for item in items.map(Arg::refs).unwrap_or_default() {
            let Some((ic, ia)) = s.get(item) else { continue };
            let name = ia.first().and_then(Arg::text).unwrap_or_default();
            let value = match ic {
                "IFCPROPERTYSINGLEVALUE" => ia.get(2).and_then(|v| value_text(v, unit, false)),
                "IFCQUANTITYLENGTH" => ia.get(3).and_then(|v| value_text(v, unit, true)),
                "IFCQUANTITYAREA" | "IFCQUANTITYVOLUME" | "IFCQUANTITYCOUNT" | "IFCQUANTITYWEIGHT" => ia.get(3).and_then(|v| value_text(v, unit, false)),
                _ => None,
            };
            if let Some(v) = value.filter(|v| !v.is_empty()) {
                rows.push((if set.is_empty() { name } else { format!("{set}.{name}") }, v));
            }
        }
        for o in objects {
            out.entry(o).or_default().extend(rows.iter().cloned());
        }
    }
    out
}

/// The materials of each object (or of its type), outside in: a layer set's layers with their
/// share of the thickness, a constituent set's constituents with their fraction, a list's or a
/// profile set's materials. A material's colour is its own style's, or the colour of the surface
/// style named as it.
fn materials(s: &Step, g: &Geo, unit: f64) -> HashMap<u64, Vec<ImportedMaterial>> {
    use ImportedMaterial;
    let mut by_name: HashMap<String, [u8; 4]> = HashMap::new();
    for id in s.of_class("IFCSURFACESTYLE").collect::<Vec<_>>() {
        let Some((_, a)) = s.get(id) else { continue };
        if let (Some(n), Some(c)) = (a.first().and_then(Arg::text), g.style_color(id, 0)) {
            by_name.entry(n.to_lowercase()).or_insert(c);
        }
    }
    let mut own: HashMap<u64, [u8; 4]> = HashMap::new();
    for id in s.of_class("IFCMATERIALDEFINITIONREPRESENTATION").collect::<Vec<_>>() {
        let Some((_, a)) = s.get(id) else { continue };
        let Some(m) = a.get(3).and_then(Arg::as_ref) else { continue };
        let styled =
            a.get(2).map(Arg::refs).unwrap_or_default().into_iter().filter_map(|r| s.get(r)).flat_map(|(_, ra)| ra.get(3).map(Arg::refs).unwrap_or_default());
        let colour = styled.filter_map(|it| s.get(it)).flat_map(|(_, ia)| ia.get(1).map(Arg::refs).unwrap_or_default()).find_map(|st| g.style_color(st, 0));
        if let Some(c) = colour {
            own.insert(m, c);
        }
    }
    let material = |id: u64, share: Option<f64>| -> Option<ImportedMaterial> {
        let (c, a) = s.get(id)?;
        if c != "IFCMATERIAL" {
            return None;
        }
        let name = a.first().and_then(Arg::text).filter(|n| !n.trim().is_empty() && !n.trim().eq_ignore_ascii_case("<unnamed>"))?;
        let color = own.get(&id).copied().or_else(|| by_name.get(&name.to_lowercase()).copied());
        Some(ImportedMaterial { class: a.get(2).and_then(Arg::text).unwrap_or_default(), name, color, share })
    };
    // The arguments of each entity a list argument refers to.
    fn list(s: &Step, a: &[Arg], i: usize) -> Vec<Vec<Arg>> {
        a.get(i).map(Arg::refs).unwrap_or_default().into_iter().filter_map(|r| s.get(r)).map(|(_, a)| a).collect()
    }
    let resolve = |id: u64| -> Vec<ImportedMaterial> {
        let mut id = id;
        for _ in 0..3 {
            let Some((c, a)) = s.get(id) else { return Vec::new() };
            match c {
                "IFCMATERIAL" => return material(id, None).into_iter().collect(),
                "IFCMATERIALLAYERSETUSAGE" | "IFCMATERIALPROFILESETUSAGE" => match a.first().and_then(Arg::as_ref) {
                    Some(next) => id = next,
                    None => return Vec::new(),
                },
                "IFCMATERIALLAYERSET" => {
                    let layers: Vec<(Option<u64>, f64)> =
                        list(s, &a, 0).iter().map(|la| (la.first().and_then(Arg::as_ref), la.get(1).and_then(Arg::num).unwrap_or(0.0) * unit)).collect();
                    let total: f64 = layers.iter().map(|l| l.1).sum();
                    return layers.iter().filter_map(|(m, t)| material((*m)?, (total > 1e-9).then(|| t / total))).collect();
                }
                "IFCMATERIALCONSTITUENTSET" => {
                    return list(s, &a, 2).iter().filter_map(|ca| material(ca.get(2).and_then(Arg::as_ref)?, ca.get(3).and_then(Arg::num))).collect();
                }
                "IFCMATERIALPROFILESET" => return list(s, &a, 2).iter().filter_map(|pa| material(pa.get(2).and_then(Arg::as_ref)?, None)).collect(),
                "IFCMATERIALLIST" => return a.first().map(Arg::refs).unwrap_or_default().into_iter().filter_map(|m| material(m, None)).collect(),
                _ => return Vec::new(),
            }
        }
        Vec::new()
    };
    let mut out: HashMap<u64, Vec<ImportedMaterial>> = HashMap::new();
    for rel in s.of_class("IFCRELASSOCIATESMATERIAL").collect::<Vec<_>>() {
        let Some((_, a)) = s.get(rel) else { continue };
        let Some(m) = a.get(5).and_then(Arg::as_ref) else { continue };
        let mats = resolve(m);
        if mats.is_empty() {
            continue;
        }
        for o in a.get(4).map(Arg::refs).unwrap_or_default() {
            out.entry(o).or_insert_with(|| mats.clone());
        }
    }
    // An object with none of its own takes its type's.
    for rel in s.of_class("IFCRELDEFINESBYTYPE").collect::<Vec<_>>() {
        let Some((_, a)) = s.get(rel) else { continue };
        let Some(mats) = a.get(5).and_then(Arg::as_ref).and_then(|t| out.get(&t)).cloned() else { continue };
        for o in a.get(4).map(Arg::refs).unwrap_or_default() {
            out.entry(o).or_insert_with(|| mats.clone());
        }
    }
    out
}

/// The schema a file declares (`FILE_SCHEMA(('IFC4'))`), as "IFC4".
pub fn schema(bytes: &[u8]) -> String {
    let head = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(head);
    text.find("FILE_SCHEMA")
        .and_then(|i| {
            let rest = &text[i..];
            let a = rest.find('\'')? + 1;
            let b = rest[a..].find('\'')? + a;
            Some(rest[a..b].to_string())
        })
        .unwrap_or_else(|| "IFC".to_string())
}

/// Reads a file: its storeys, the spaces and every physical product as a shape.
pub fn read(bytes: &[u8]) -> Result<Read, String> {
    let s = Step::index(bytes).map_err(|e| bimopen_i18n::tr_dyn(&e).to_string())?;
    let (unit, angle) = units(&s);
    let g = Geo::new(&s, unit, angle);
    let r = Reader { g: &g };
    let mut levels: Vec<(u32, String, f64)> = Vec::new();
    let mut report = ImportReport::default();
    // Storeys, and what each contains (directly, or as a part of what it contains).
    for id in s.of_class("IFCBUILDINGSTOREY") {
        let Some((_, a)) = s.get(id) else { continue };
        let pl = g.placement(a.get(5).and_then(Arg::as_ref), 0);
        let elevation = a.get(9).and_then(Arg::num).map(|v| v * unit).unwrap_or(pl.t.z);
        let name = a.get(2).and_then(Arg::text).unwrap_or_else(|| format!("{} {}", bimopen_i18n::tr("Livello"), levels.len()));
        levels.push((id as u32, name, elevation));
    }
    let props = properties(&s, unit);
    let mats = materials(&s, &g, unit);
    let mut storey_of: HashMap<u64, u32> = HashMap::new();
    let mut whole_of: HashMap<u64, u64> = HashMap::new();
    for id in s.of_class("IFCRELCONTAINEDINSPATIALSTRUCTURE").chain(s.of_class("IFCRELAGGREGATES")).collect::<Vec<_>>() {
        let Some((c, a)) = s.get(id) else { continue };
        let (parts, whole) = if c == "IFCRELCONTAINEDINSPATIALSTRUCTURE" { (a.get(4), a.get(5)) } else { (a.get(5), a.get(4)) };
        let Some(w) = whole.and_then(Arg::as_ref) else { continue };
        let is_storey = levels.iter().any(|l| l.0 == w as u32);
        for p in parts.map(Arg::refs).unwrap_or_default() {
            if is_storey {
                storey_of.insert(p, w as u32);
            } else {
                whole_of.insert(p, w);
            }
        }
    }
    let storey = |mut id: u64| -> Option<u32> {
        for _ in 0..16 {
            if let Some(st) = storey_of.get(&id) {
                return Some(*st);
            }
            id = *whole_of.get(&id)?;
        }
        None
    };
    let mut spaces = Vec::new();
    let mut shapes = Vec::new();
    for id in products(&s) {
        let Some((c, a)) = s.get(id) else { continue };
        let c = c.to_string();
        *report.products.entry(c.clone()).or_default() += 1;
        let space = c == "IFCSPACE";
        if NOT_PHYSICAL.contains(&c.as_str()) && !space {
            *report.not_physical.entry(c).or_default() += 1;
            continue;
        }
        let m = g.placement(a.get(5).and_then(Arg::as_ref), 0);
        let pl = Xf::of(&m);
        let upright = m.z.z > 0.999;
        let level = storey(id);
        let name = a.get(2).and_then(Arg::text).unwrap_or_default();
        if space {
            let point = match r.body(&a) {
                Some((outline, _, _)) => {
                    let pts: Vec<V2> = outline.iter().map(|p| pl.point(*p)).collect();
                    Some(pts.iter().fold(V2::ZERO, |s, p| s + *p) * (1.0 / pts.len() as f64))
                }
                // A space of another shape: the middle of its body.
                None => {
                    let mut all = bimopen_geom::Mesh::default();
                    r.shape(&a, &m).iter().for_each(|p| all.extend(&p.mesh));
                    all.bounds().map(|(lo, hi)| ((lo + hi) * 0.5).xy())
                }
            };
            let Some(point) = point else {
                *report.without_3d.entry(c).or_default() += 1;
                continue;
            };
            report.native += 1;
            let long = a.get(7).and_then(Arg::text).unwrap_or_default();
            spaces.push(ISpace { storey: level, point, z: pl.z, number: name, name: long });
            continue;
        }
        let Some(mut sh) = shape_of(&r, id, level) else {
            *report.without_3d.entry(c.clone()).or_default() += 1;
            continue;
        };
        report.triangles += sh.parts.iter().map(|p| p.triangles().len()).sum::<usize>();
        sh.properties = props.get(&id).cloned().unwrap_or_default();
        // "ObjectType", when it says casework exported as furniture: kept for the proposal.
        if let Some(ot) = a.get(4).and_then(Arg::text).filter(|t| casework_name(t)) {
            sh.properties.insert(0, ("IFC.ObjectType".to_string(), ot));
        }
        sh.materials = mats.get(&id).cloned().unwrap_or_default();
        // A wall's axis, for its length when it is rebuilt (its body reaches into its joins).
        if c.starts_with("IFCWALL")
            && upright
            && let Some((p, q)) = r.axis_line(&a)
        {
            let (p, q) = (pl.point(p), pl.point(q));
            sh.properties.push((AXIS_PROPERTY.to_string(), format!("{:?} {:?} {:?} {:?}", p.x, p.y, q.x, q.y)));
        }
        sh.parent = whole_of
            .get(&id)
            .copied()
            .filter(|w| is_part_whole(&s, *w))
            .and_then(|w| s.get(w))
            .and_then(|(_, wa)| wa.first().and_then(Arg::text))
            .unwrap_or_default();
        report.generic += 1;
        shapes.push(sh);
    }
    // The wholes with no shape of their own whose parts were kept as shapes (a stair and its
    // flights, a curtain wall and its panels): kept too, without geometry, so that the parts
    // can be found and converted with them.
    let kept: std::collections::HashSet<String> = shapes.iter().map(|sh: &IShape| sh.guid.clone()).collect();
    let mut wholes: Vec<u64> = whole_of
        .iter()
        .filter(|(p, _)| s.get(**p).and_then(|(_, a)| a.first().and_then(Arg::text)).is_some_and(|g| kept.contains(&g)))
        .map(|(_, w)| *w)
        .collect();
    wholes.sort();
    wholes.dedup();
    for w in wholes {
        let Some((wc, wa)) = s.get(w) else { continue };
        let guid = wa.first().and_then(Arg::text).unwrap_or_default();
        if !is_part_whole(&s, w) || kept.contains(&guid) {
            continue;
        }
        shapes.push(IShape {
            storey: storey(w),
            class: wc.to_string(),
            name: wa.get(2).and_then(Arg::text).unwrap_or_default(),
            guid,
            parts: Vec::new(),
            parent: whole_of
                .get(&w)
                .copied()
                .filter(|x| is_part_whole(&s, *x))
                .and_then(|x| s.get(x))
                .and_then(|(_, xa)| xa.first().and_then(Arg::text))
                .unwrap_or_default(),
            properties: props.get(&w).cloned().unwrap_or_default(),
            materials: mats.get(&w).cloned().unwrap_or_default(),
        });
    }
    let stats = g.stats.into_inner();
    for (k, n) in stats.approximated {
        *report.approximated.entry(k).or_default() += n;
    }
    report.unsupported = stats.unsupported;
    Ok(Read { levels, spaces, shapes, report })
}

/// Whether a name says casework: cabinets, counters, cupboards, vanity units, kitchens (in
/// English and Italian, any case).
pub fn casework_name(name: &str) -> bool {
    const WORDS: [&str; 14] = [
        "casework",
        "cabinet",
        "cupboard",
        "counter",
        "vanity",
        "kitchen",
        "arredi fissi",
        "arredo fisso",
        "pensile",
        "cucina",
        "mobile base",
        "mobile bagno",
        "armadio a muro",
        "dispensa",
    ];
    let n = name.to_lowercase();
    WORDS.iter().any(|w| n.contains(w))
}

/// Family names of the program a file comes from that say nothing of the type (a wall is a wall).
const SYSTEM_FAMILIES: [&str; 18] = [
    "muro di base",
    "basic wall",
    "muro sovrapposto",
    "stacked wall",
    "facciata continua",
    "curtain wall",
    "pavimento",
    "floor",
    "tetto di base",
    "basic roof",
    "controsoffitto",
    "compound ceiling",
    "ringhiera",
    "railing",
    "scala",
    "stair",
    "solaio",
    "slab",
];

/// An object's name without what only the program it comes from needs: "Family:Type:id" (the
/// id a number) becomes the type's name, or the family's and the type's when the family says
/// something the type does not ("Tuscan Column:16\"" gives "Tuscan Column 16\""; a basic wall
/// family and its type with an id give the type; "Bed05:Bed05:51457" gives
/// "Bed05"). Other names stay as they are.
pub fn clean_name(name: &str) -> String {
    let mut parts: Vec<&str> = name.split(':').map(str::trim).collect();
    if parts.len() < 2 {
        return name.to_string();
    }
    if parts.last().is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        parts.pop();
    }
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    match parts.as_slice() {
        [a] => a.to_string(),
        [a, ""] => a.to_string(),
        [a, b] if a.eq_ignore_ascii_case(b) || a.is_empty() => b.to_string(),
        [a, b] if SYSTEM_FAMILIES.iter().any(|f| a.to_lowercase() == *f) => b.to_string(),
        [a, b] => {
            // The type repeats most of the family's words: the type alone.
            let (wa, wb) = (words(a), words(b));
            let shared = wa.iter().filter(|w| wb.contains(w)).count();
            // The family says all the type says: the family.
            if !wb.is_empty() && wb.iter().all(|w| wa.contains(w)) {
                a.to_string()
            } else if wa.is_empty() || shared * 2 >= wa.len() {
                b.to_string()
            } else {
                format!("{a} {b}")
            }
        }
        _ => name.to_string(),
    }
}

/// An IFC class as its schema writes it (`IFCFLOWSEGMENT` → `IfcFlowSegment`), for the known
/// words; otherwise as read.
pub fn class_name(upper: &str) -> String {
    const WORDS: &[&str] = &[
        "Electric",
        "Appliance",
        "Valve",
        "Pump",
        "Fan",
        "Tank",
        "Sensor",
        "Alarm",
        "Outlet",
        "Lamp",
        "Motor",
        "Boiler",
        "Building",
        "Element",
        "Assembly",
        "Proxy",
        "Flow",
        "Segment",
        "Fitting",
        "Terminal",
        "Controller",
        "Moving",
        "Storage",
        "Treatment",
        "Distribution",
        "Energy",
        "Conversion",
        "Device",
        "Furnishing",
        "System",
        "Furniture",
        "Covering",
        "Curtain",
        "Wall",
        "Standard",
        "Case",
        "Elemented",
        "Column",
        "Beam",
        "Member",
        "Plate",
        "Railing",
        "Ramp",
        "Stair",
        "Flight",
        "Roof",
        "Slab",
        "Footing",
        "Pile",
        "Window",
        "Door",
        "Space",
        "Site",
        "Chimney",
        "Shading",
        "Transport",
        "Duct",
        "Pipe",
        "Cable",
        "Carrier",
        "Tray",
        "Air",
        "Sanitary",
        "Light",
        "Fixture",
        "Fastener",
        "Mechanical",
        "Discrete",
        "Accessory",
        "Part",
        "Reinforcing",
        "Bar",
        "Mesh",
        "Geographic",
    ];
    let Some(rest) = upper.strip_prefix("IFC") else { return upper.to_string() };
    let mut out = String::from("Ifc");
    let mut i = 0;
    let lower = rest.to_ascii_lowercase();
    'outer: while i < lower.len() {
        let mut best: Option<&str> = None;
        for &w in WORDS {
            if lower[i..].starts_with(&w.to_ascii_lowercase()) && best.is_none_or(|b| w.len() > b.len()) {
                best = Some(w);
            }
        }
        match best {
            Some(w) => {
                out.push_str(w);
                i += w.len();
            }
            None => {
                // An unknown word: the rest as read.
                out.push_str(&rest[i..]);
                break 'outer;
            }
        }
    }
    out
}
