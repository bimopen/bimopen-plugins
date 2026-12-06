// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DXF and DWG read through acadrust as plain 2D data: layers and shapes in metres. The reader
//! returns plain data and never edits a document.

use acadrust::entities::hatch::BoundaryEdge;
use acadrust::{CadDocument, DwgReader, DxfReader, EntityType, Vector3};
use bimopen_cad::{CadDrawing, CadItem, CadLayer, CadShape};
use bimopen_geom::{V2, V3};
use bimopen_model::Curve2;
use std::collections::HashMap;
use std::io::Cursor;

/// What one unit of the file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CadUnit {
    #[default]
    /// Millimetres.
    Millimetre,
    /// Centimetres.
    Centimetre,
    /// Decimetres.
    Decimetre,
    /// Metres.
    Metre,
    /// Inches.
    Inch,
    /// Feet.
    Foot,
}

impl CadUnit {
    /// Every unit, from the smallest metric one.
    pub const ALL: [CadUnit; 6] = [CadUnit::Millimetre, CadUnit::Centimetre, CadUnit::Decimetre, CadUnit::Metre, CadUnit::Inch, CadUnit::Foot];
    /// Metres in one unit.
    pub fn metres(self) -> f64 {
        match self {
            CadUnit::Millimetre => 0.001,
            CadUnit::Centimetre => 0.01,
            CadUnit::Decimetre => 0.1,
            CadUnit::Metre => 1.0,
            CadUnit::Inch => 0.0254,
            CadUnit::Foot => 0.3048,
        }
    }
    /// The code of $INSUNITS.
    pub(crate) fn insunits(self) -> i16 {
        match self {
            CadUnit::Inch => 1,
            CadUnit::Foot => 2,
            CadUnit::Millimetre => 4,
            CadUnit::Centimetre => 5,
            CadUnit::Metre => 6,
            CadUnit::Decimetre => 14,
        }
    }
    fn from_insunits(code: i16) -> Option<CadUnit> {
        CadUnit::ALL.into_iter().find(|u| u.insunits() == code)
    }
    /// Its short name ("mm", "cm", …).
    pub fn key(self) -> &'static str {
        match self {
            CadUnit::Millimetre => "mm",
            CadUnit::Centimetre => "cm",
            CadUnit::Decimetre => "dm",
            CadUnit::Metre => "m",
            CadUnit::Inch => "in",
            CadUnit::Foot => "ft",
        }
    }
    /// The unit whose short name is `s`, ignoring case and spaces.
    pub fn parse(s: &str) -> Option<CadUnit> {
        let s = s.trim().to_ascii_lowercase();
        CadUnit::ALL.into_iter().find(|u| u.key() == s)
    }
}

/// What a read gives: the drawing in metres and the unit the file declared (if any).
pub struct ReadResult {
    /// The drawing, already in metres.
    pub drawing: CadDrawing,
    /// The unit the file declares ($INSUNITS), if any.
    pub declared: Option<CadUnit>,
}

/// Whether the bytes are a DWG (its header starts with the release code `AC10…`).
pub fn is_dwg(bytes: &[u8]) -> bool {
    bytes.starts_with(b"AC10") || bytes.starts_with(b"AC1.")
}

/// Reads a DXF or DWG: the shapes of model space (blocks expanded), with the heights of lines,
/// polylines and points kept in [`CadItem::z`]. `unit` is the
/// file's unit chosen by the user; `None` takes the one the file declares, else millimetres.
pub fn read(bytes: &[u8], unit: Option<CadUnit>) -> Result<ReadResult, String> {
    read_mapped(bytes, unit, &crate::maps::current())
}

/// As [`read`], with the line-weight and font maps.
pub fn read_mapped(bytes: &[u8], unit: Option<CadUnit>, maps: &crate::maps::ImportMaps) -> Result<ReadResult, String> {
    let doc = if is_dwg(bytes) {
        DwgReader::from_stream(Cursor::new(bytes.to_vec())).read().map_err(|e| e.to_string())?
    } else {
        DxfReader::from_reader(Cursor::new(bytes.to_vec())).map_err(|e| e.to_string())?.read().map_err(|e| e.to_string())?
    };
    let declared = CadUnit::from_insunits(doc.header.insertion_units);
    let unit = unit.or(declared).unwrap_or_default();
    let mut drawing = CadDrawing::default();
    let mut index: HashMap<String, u32> = HashMap::new();
    for l in doc.layers.iter() {
        let (r, g, b) = l.color.rgb().unwrap_or((0, 0, 0));
        index.insert(l.name.clone(), drawing.layers.len() as u32);
        drawing.layers.push(CadLayer {
            visible: !l.is_off(),
            frozen: l.is_frozen(),
            locked: l.is_locked(),
            linetype: if l.line_type.is_empty() { bimopen_cad::CONTINUOUS.into() } else { l.line_type.clone() },
            lineweight: l.line_weight.value(),
            plot: l.is_plottable,
            ..CadLayer::new(l.name.clone(), [r, g, b])
        });
    }
    // A DWG names its current layer by handle only.
    let by_handle =
        doc.layers.iter().find(|l| !doc.header.current_layer_handle.is_null() && l.handle == doc.header.current_layer_handle).map(|l| l.name.clone());
    let named = Some(doc.header.current_layer_name.clone()).filter(|n| !n.is_empty() && n != "0");
    drawing.current = named.or(by_handle).unwrap_or_else(|| "0".into());
    let mut out = Reader { block: None, blocks: 0, doc: &doc, drawing: &mut drawing, index: &mut index, maps };
    for e in doc.model_space_entities() {
        out.entity(e, None, 0);
    }
    drawing.scale(unit.metres());
    Ok(ReadResult { drawing, declared })
}

struct Reader<'a> {
    /// The top-level block being read, and how many have been.
    block: Option<u32>,
    blocks: u32,
    doc: &'a CadDocument,
    drawing: &'a mut CadDrawing,
    index: &'a mut HashMap<String, u32>,
    maps: &'a crate::maps::ImportMaps,
}

fn v2(p: &Vector3) -> V2 {
    V2::new(p.x, p.y)
}

fn v3(p: &Vector3) -> V3 {
    V3::new(p.x, p.y, p.z)
}

/// The points of a polyline with bulges, its arcs as short chords.
fn bulged(pts: &[(V2, f64)], closed: bool) -> Vec<V2> {
    let mut out = Vec::new();
    let n = pts.len();
    for i in 0..n {
        let (a, bulge) = pts[i];
        out.push(a);
        if i + 1 == n && !closed {
            break;
        }
        let b = pts[(i + 1) % n].0;
        if bulge.abs() > 1e-9
            && let Some((c, r, a0, sweep)) = bimopen_geom::bulge_arc(a, b, bulge)
        {
            let steps = ((sweep.abs() / (std::f64::consts::PI / 24.0)).ceil() as usize).max(2);
            for s in 1..steps {
                let t = a0 + sweep * s as f64 / steps as f64;
                out.push(c + V2::new(t.cos(), t.sin()) * r);
            }
        }
    }
    out
}

/// «Correct lines that are slightly off axis»: a line or polyline segment less than 0.1° off the
/// horizontal or the vertical is made exactly so (its first end stays).
pub fn straighten(drawing: &mut CadDrawing) -> usize {
    let tol = 0.1f64.to_radians();
    let fix = |a: V2, b: V2| -> Option<V2> {
        let d = b - a;
        if d.len() < 1e-9 {
            return None;
        }
        let ang = d.y.atan2(d.x).rem_euclid(std::f64::consts::FRAC_PI_2);
        let off = ang.min(std::f64::consts::FRAC_PI_2 - ang);
        if off < 1e-12 || off >= tol {
            return None;
        }
        Some(if d.x.abs() >= d.y.abs() { V2::new(b.x, a.y) } else { V2::new(a.x, b.y) })
    };
    let mut n = 0;
    for it in &mut drawing.items {
        match &mut it.shape {
            CadShape::Curve { curve: Curve2::Line { a, b } } => {
                if let Some(q) = fix(*a, *b) {
                    *b = q;
                    n += 1;
                }
            }
            CadShape::Polyline { pts, .. } => {
                for i in 1..pts.len() {
                    if let Some(q) = fix(pts[i - 1], pts[i]) {
                        pts[i] = q;
                        n += 1;
                    }
                }
            }
            _ => {}
        }
    }
    n
}

/// The text of an MText without its formatting codes.
fn plain(mtext: &str) -> String {
    let mut out = String::new();
    let mut chars = mtext.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P') | Some('n') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                // A code with a value up to «;» (font, height, colour…).
                Some(_) => {
                    for d in chars.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                None => {}
            },
            _ => out.push(c),
        }
    }
    out
}

impl Reader<'_> {
    fn layer(&mut self, name: &str) -> u32 {
        if let Some(i) = self.index.get(name) {
            return *i;
        }
        let i = self.drawing.layers.len() as u32;
        self.drawing.layers.push(CadLayer::new(name, [0, 0, 0]));
        self.index.insert(name.to_string(), i);
        i
    }

    /// 3D triangles of entity `e`, on its layer.
    fn face(&mut self, e: &EntityType, block_layer: Option<&str>, tris: Vec<[V3; 3]>) {
        if tris.is_empty() {
            return;
        }
        let name = match block_layer {
            Some(b) if e.common().layer == "0" => b.to_string(),
            _ => e.common().layer.clone(),
        };
        let layer = self.layer(&name);
        self.drawing.faces.push((layer as usize, tris));
    }

    fn push(&mut self, e: &EntityType, block_layer: Option<&str>, shape: CadShape) {
        self.push_z(e, block_layer, shape, Vec::new());
    }

    /// As `push`, with the elevations of the shape's points (dropped when all are zero).
    fn push_z(&mut self, e: &EntityType, block_layer: Option<&str>, shape: CadShape, z: Vec<f64>) {
        let z = if z.iter().all(|h| h.abs() < 1e-12) { Vec::new() } else { z };
        let common = e.common();
        // Entities of a block on layer «0» take the layer of the block's insertion.
        let name = match block_layer {
            Some(b) if common.layer == "0" => b.to_string(),
            _ => common.layer.clone(),
        };
        let layer = self.layer(&name);
        let color = common.color.rgb().map(|(r, g, b)| [r, g, b]);
        let by = |t: &str| t.is_empty() || t.eq_ignore_ascii_case("ByLayer");
        let linetype = (!by(&common.linetype)).then(|| common.linetype.clone());
        let lineweight = Some(common.line_weight.value()).filter(|w| *w >= 0);
        let aci = common.color.index().filter(|c| (1..=255).contains(c)).or_else(|| self.doc.layers.get(&name).and_then(|l| l.color.index()));
        let weight = aci.and_then(|c| self.maps.pen(c));
        let style = match e {
            EntityType::Text(t) => Some(t.style.as_str()),
            EntityType::MText(m) => Some(m.style.as_str()),
            _ => None,
        };
        let font = style.and_then(|s| self.doc.text_styles.get(s)).and_then(|s| self.maps.font(&s.font_file));
        self.drawing.items.push(CadItem { block: self.block, weight, font, linetype, lineweight, layer, color, shape, z });
    }

    fn entity(&mut self, e: &EntityType, block_layer: Option<&str>, depth: usize) {
        let curve = |c: Curve2| CadShape::Curve { curve: c };
        match e {
            EntityType::Line(l) => self.push_z(e, block_layer, curve(Curve2::Line { a: v2(&l.start), b: v2(&l.end) }), vec![l.start.z, l.end.z]),
            // A surveyed point: a polyline of one point, at its height.
            EntityType::Point(pt) => self.push_z(e, block_layer, CadShape::Polyline { pts: vec![v2(&pt.location)], closed: false }, vec![pt.location.z]),
            EntityType::Circle(c) => self.push(e, block_layer, curve(Curve2::Circle { c: v2(&c.center), r: c.radius })),
            EntityType::Arc(a) => {
                // An arc seen from below (normal −Z) runs the other way.
                let (a0, a1) =
                    if a.normal.z < 0.0 { (std::f64::consts::PI - a.end_angle, std::f64::consts::PI - a.start_angle) } else { (a.start_angle, a.end_angle) };
                let c = if a.normal.z < 0.0 { V2::new(-a.center.x, a.center.y) } else { v2(&a.center) };
                self.push(e, block_layer, curve(Curve2::Arc { c, r: a.radius, a0, a1 }))
            }
            EntityType::Ellipse(el) => {
                let major = v2(&el.major_axis);
                let rx = major.len();
                if rx > 1e-12 {
                    let shape = curve(Curve2::Ellipse {
                        c: v2(&el.center),
                        rx,
                        ry: rx * el.minor_axis_ratio,
                        rot: major.y.atan2(major.x),
                        a0: el.start_parameter,
                        a1: el.end_parameter,
                    });
                    self.push(e, block_layer, shape);
                }
            }
            EntityType::LwPolyline(p) => {
                let pts: Vec<(V2, f64)> = p.vertices.iter().map(|v| (V2::new(v.location.x, v.location.y), v.bulge)).collect();
                if pts.len() >= 2 {
                    let pts = bulged(&pts, p.is_closed);
                    let z = vec![p.elevation; pts.len()];
                    self.push_z(e, block_layer, CadShape::Polyline { pts, closed: p.is_closed }, z);
                }
            }
            EntityType::Spline(s) => {
                let pts: Vec<V2> = if s.fit_points.len() >= 2 { s.fit_points.iter().map(v2).collect() } else { s.control_points.iter().map(v2).collect() };
                if pts.len() >= 2 {
                    self.push(e, block_layer, curve(Curve2::Spline { pts }));
                }
            }
            EntityType::Text(t) => {
                if !t.value.trim().is_empty() {
                    let at = t
                        .alignment_point
                        .as_ref()
                        .filter(|_| t.horizontal_alignment != acadrust::entities::text::TextHorizontalAlignment::Left)
                        .map_or(v2(&t.insertion_point), v2);
                    self.push(e, block_layer, CadShape::Text { at, height: t.height, angle: t.rotation, text: t.value.clone() });
                }
            }
            EntityType::MText(m) => {
                let text = plain(&m.value);
                if !text.trim().is_empty() {
                    self.push(e, block_layer, CadShape::Text { at: v2(&m.insertion_point), height: m.height, angle: m.rotation, text });
                }
            }
            EntityType::Hatch(h) if h.is_solid => {
                let mut loops = Vec::new();
                for path in &h.paths {
                    let mut pts: Vec<(V2, f64)> = Vec::new();
                    for edge in &path.edges {
                        match edge {
                            BoundaryEdge::Polyline(pl) => pts.extend(pl.vertices.iter().map(|v| (V2::new(v.x, v.y), v.z))),
                            BoundaryEdge::Line(l) => pts.push((V2::new(l.start.x, l.start.y), 0.0)),
                            BoundaryEdge::CircularArc(a) => {
                                let (s, t) = if a.counter_clockwise { (a.start_angle, a.end_angle) } else { (-a.start_angle, -a.end_angle) };
                                let c = V2::new(a.center.x, a.center.y);
                                let mut sweep = t - s;
                                if a.counter_clockwise && sweep < 0.0 {
                                    sweep += std::f64::consts::TAU;
                                }
                                for i in 0..=12 {
                                    let u = s + sweep * i as f64 / 12.0;
                                    pts.push((c + V2::new(u.cos(), u.sin()) * a.radius, 0.0));
                                }
                            }
                            _ => {}
                        }
                    }
                    if pts.len() >= 3 {
                        loops.push(bulged(&pts, true));
                    }
                }
                if !loops.is_empty() {
                    self.push(e, block_layer, CadShape::Fill { loops });
                }
            }
            EntityType::Solid(s) => {
                let pts = vec![v2(&s.first_corner), v2(&s.second_corner), v2(&s.fourth_corner), v2(&s.third_corner)];
                self.push(e, block_layer, CadShape::Fill { loops: vec![pts] });
            }
            EntityType::Face3D(f) => {
                let pts = vec![v2(&f.first_corner), v2(&f.second_corner), v2(&f.third_corner), v2(&f.fourth_corner)];
                self.push(e, block_layer, CadShape::Polyline { pts, closed: true });
                let c = [&f.first_corner, &f.second_corner, &f.third_corner, &f.fourth_corner].map(v3);
                let mut tris = vec![[c[0], c[1], c[2]]];
                if c[3] != c[2] {
                    tris.push([c[0], c[2], c[3]]);
                }
                self.face(e, block_layer, tris);
            }
            EntityType::Mesh(m) => {
                let v: Vec<V3> = m.vertices.iter().map(v3).collect();
                let tris = m
                    .faces
                    .iter()
                    .flat_map(|f| (1..f.vertices.len().saturating_sub(1)).map(move |i| [f.vertices[0], f.vertices[i], f.vertices[i + 1]]))
                    .filter_map(|t| Some([*v.get(t[0])?, *v.get(t[1])?, *v.get(t[2])?]))
                    .collect();
                self.face(e, block_layer, tris);
            }
            EntityType::Solid3D(sol) if !sol.acis_data.sat_data.is_empty() => {
                if let Ok(lumps) = crate::acis::read_sat(&sol.acis_data.sat_data) {
                    self.face(e, block_layer, lumps.into_iter().flatten().collect());
                }
            }
            EntityType::Insert(ins) if depth < 8 => {
                if depth == 0 {
                    self.block = Some(self.blocks);
                    self.blocks += 1;
                }
                let layer = if ins.common.layer == "0" { block_layer.map(str::to_string) } else { Some(ins.common.layer.clone()) };
                for sub in ins.explode_from_document(self.doc) {
                    self.entity(&sub, layer.as_deref(), depth + 1);
                }
                if depth == 0 {
                    self.block = None;
                }
            }
            // Polylines of the older kind, dimensions, leaders, meshes: their pieces.
            EntityType::Polyline(_)
            | EntityType::Polyline2D(_)
            | EntityType::Polyline3D(_)
            | EntityType::Dimension(_)
            | EntityType::Leader(_)
            | EntityType::MLine(_)
                if depth < 8 =>
            {
                for sub in e.explode() {
                    let layer = block_layer.map(str::to_string);
                    self.entity_on(&sub, e.common().layer.clone(), layer.as_deref(), depth + 1);
                }
            }
            _ => {}
        }
    }

    /// A piece of an exploded entity: on the entity's layer.
    fn entity_on(&mut self, sub: &EntityType, layer: String, block_layer: Option<&str>, depth: usize) {
        let mut sub = sub.clone();
        if sub.common().layer == "0" || sub.common().layer.is_empty() {
            sub.as_entity_mut().common_mut().layer = layer;
        }
        self.entity(&sub, block_layer, depth);
    }
}

/// A survey of a 12 × 9 m plan for the tests: walls (60 lines), door swings and room names on
/// the layers A-WALL, A-DOOR and A-ANNO-TEXT.
pub fn test_drawing() -> CadDrawing {
    let layer = |name: &str, color| CadLayer::new(name, color);
    let mut d = CadDrawing {
        layers: vec![layer("A-WALL", [255, 255, 255]), layer("A-DOOR", [255, 255, 0]), layer("A-ANNO-TEXT", [0, 255, 0])],
        items: Vec::new(),
        ..Default::default()
    };
    let line = |a: V2, b: V2| CadShape::Curve { curve: Curve2::Line { a, b } };
    for i in 0..15 {
        let x = i as f64 * 12.0 / 14.0;
        d.items.push(CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer: 0,
            color: None,
            shape: line(V2::new(x, 0.0), V2::new(x, 9.0)),
            z: Vec::new(),
        });
        d.items.push(CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer: 0,
            color: None,
            shape: line(V2::new(0.0, x * 0.75), V2::new(12.0, x * 0.75)),
            z: Vec::new(),
        });
        d.items.push(CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer: 0,
            color: None,
            shape: line(V2::new(x, 0.0), V2::new(x + 0.3, 0.0)),
            z: Vec::new(),
        });
        d.items.push(CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer: 0,
            color: None,
            shape: line(V2::new(x, 9.0), V2::new(x + 0.3, 9.0)),
            z: Vec::new(),
        });
    }
    for i in 0..4 {
        d.items.push(CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer: 1,
            color: None,
            shape: CadShape::Curve { curve: Curve2::Circle { c: V2::new(2.0 + 3.0 * i as f64, 4.5), r: 0.4 } },
            z: Vec::new(),
        });
        let text = CadShape::Text { at: V2::new(1.0 + 3.0 * i as f64, 2.0), height: 0.25, angle: 0.0, text: format!("Vano {i}") };
        d.items.push(CadItem { block: None, weight: None, font: None, linetype: None, lineweight: None, layer: 2, color: None, shape: text, z: Vec::new() });
    }
    d
}

/// A linetype's definition: dash (+), gap (−) and dot (0) lengths in millimetres.
fn linetype_def(name: &str) -> acadrust::LineType {
    use acadrust::tables::linetype::LineTypeElement as El;
    let mut t = acadrust::LineType::new(name);
    let pat: &[f64] = match name.to_ascii_uppercase().as_str() {
        "DASHED" => &[12.7, -6.35],
        "CENTER" => &[31.75, -6.35, 6.35, -6.35],
        "HIDDEN" => &[6.35, -3.175],
        _ => &[],
    };
    for d in pat {
        t.add_element(if *d > 0.0 {
            El::dash(*d)
        } else if *d < 0.0 {
            El::space(-d)
        } else {
            El::dot()
        });
    }
    t
}

/// A drawing written as DXF or DWG (millimetres): every shape, the layers' state and each
/// shape's own colour, linetype and lineweight.
pub fn write_drawing(d: &CadDrawing, dwg: bool) -> Result<Vec<u8>, String> {
    use acadrust::entities::hatch::{BoundaryEdge as Be, BoundaryPath, HatchPattern, PolylineEdge};
    use acadrust::{Color, DwgWriter, DxfVersion, DxfWriter, Layer, LineWeight, Vector2};
    let mut doc = CadDocument::with_version(DxfVersion::AC1027);
    doc.header.insertion_units = CadUnit::Millimetre.insunits();
    let p3 = |p: V2| Vector3::new(p.x * 1000.0, p.y * 1000.0, 0.0);
    let p2 = |p: V2| Vector2::new(p.x * 1000.0, p.y * 1000.0);
    let mut types: Vec<String> = d.layers.iter().map(|l| l.linetype.clone()).chain(d.items.iter().filter_map(|i| i.linetype.clone())).collect();
    types.sort();
    types.dedup();
    for t in types.iter().filter(|t| !["continuous", "bylayer", "byblock"].contains(&t.to_ascii_lowercase().as_str())) {
        if doc.line_types.get(t).is_none() {
            doc.line_types.add(linetype_def(t)).ok();
        }
    }
    for l in &d.layers {
        let mut layer = Layer::with_color(&l.name, Color::from_rgb(l.color[0], l.color[1], l.color[2]));
        layer.flags.off = !l.visible;
        layer.flags.frozen = l.frozen;
        layer.flags.locked = l.locked;
        layer.line_type = l.linetype.clone();
        layer.line_weight = LineWeight::from_value(l.lineweight);
        layer.is_plottable = l.plot;
        match doc.layers.get_mut(&l.name) {
            Some(have) => *have = Layer { handle: have.handle, ..layer },
            None => {
                doc.layers.add(layer).ok();
            }
        }
    }
    if !d.current.is_empty() {
        doc.header.current_layer_name = d.current.clone();
        if doc.layers.get(&d.current).is_some_and(|l| l.handle.is_null()) {
            let h = doc.allocate_handle();
            if let Some(l) = doc.layers.get_mut(&d.current) {
                l.handle = h;
            }
        }
        if let Some(l) = doc.layers.get(&d.current) {
            doc.header.current_layer_handle = l.handle;
        }
    }
    let lw = |pts: &[V2], closed: bool| {
        let mut pl = acadrust::LwPolyline::from_points(pts.iter().map(|p| p2(*p)).collect());
        pl.is_closed = closed;
        EntityType::LwPolyline(pl)
    };
    for it in &d.items {
        let mut e: EntityType = match &it.shape {
            CadShape::Curve { curve: Curve2::Line { a, b } } => {
                let (a, b) = (p3(*a), p3(*b));
                EntityType::Line(acadrust::Line::from_coords(a.x, a.y, 0.0, b.x, b.y, 0.0))
            }
            CadShape::Curve { curve: Curve2::Circle { c, r } } => {
                let mut ci = acadrust::Circle::new();
                ci.center = p3(*c);
                ci.radius = r * 1000.0;
                EntityType::Circle(ci)
            }
            CadShape::Curve { curve: Curve2::Arc { c, r, a0, a1 } } => {
                let (s, t) = if a1 >= a0 { (*a0, *a1) } else { (*a1, *a0) };
                EntityType::Arc(acadrust::Arc::from_center_radius_angles(p3(*c), r * 1000.0, s, t))
            }
            CadShape::Curve { curve } => lw(&curve.tessellate(32), false),
            CadShape::Polyline { pts, .. } if pts.len() == 1 => EntityType::Point(acadrust::Point::from_coords(pts[0].x * 1000.0, pts[0].y * 1000.0, 0.0)),
            CadShape::Polyline { pts, closed } => lw(pts, *closed),
            CadShape::Fill { loops } => {
                let mut h = acadrust::entities::Hatch::new();
                h.pattern = HatchPattern::solid();
                h.is_solid = true;
                for l in loops {
                    let mut path = BoundaryPath::new();
                    path.add_edge(Be::Polyline(PolylineEdge::new(l.iter().map(|p| p2(*p)).collect(), true)));
                    h.add_path(path);
                }
                EntityType::Hatch(Box::new(h))
            }
            CadShape::Text { at, height, angle, text } => {
                EntityType::Text(acadrust::Text::with_value(text.clone(), p3(*at)).with_height(height * 1000.0).with_rotation(*angle))
            }
        };
        let c = e.as_entity_mut().common_mut();
        c.layer = d.layers.get(it.layer as usize).map(|l| l.name.clone()).unwrap_or_else(|| "0".into());
        c.color = it.color.map(|[r, g, b]| Color::from_rgb(r, g, b)).unwrap_or(Color::ByLayer);
        c.linetype = it.linetype.clone().unwrap_or_else(|| "ByLayer".into());
        c.line_weight = it.lineweight.map(LineWeight::from_value).unwrap_or(LineWeight::ByLayer);
        doc.add_entity(e).map_err(|e| e.to_string())?;
    }
    if dwg { DwgWriter::write_to_vec(&doc).map_err(|e| e.to_string()) } else { DxfWriter::new(&doc).write_to_vec().map_err(|e| e.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(dwg: bool) {
        let line = |layer, a: V2, b: V2| CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer,
            color: None,
            shape: CadShape::Curve { curve: Curve2::Line { a, b } },
            z: Vec::new(),
        };
        let d = CadDrawing {
            faces: Vec::new(),
            layers: vec![CadLayer::new("A-WALL", [10, 20, 30])],
            current: String::new(),
            items: vec![
                line(0, V2::new(0.0, 0.0), V2::new(5.0, 0.0)),
                line(0, V2::new(5.0, 0.0), V2::new(5.0, 3.0)),
                CadItem {
                    block: None,
                    weight: None,
                    font: None,
                    linetype: None,
                    lineweight: None,
                    layer: 0,
                    color: None,
                    shape: CadShape::Text { at: V2::new(1.0, 1.0), height: 0.25, angle: 0.0, text: "Soggiorno".into() },
                    z: Vec::new(),
                },
            ],
        };
        let bytes = write_drawing(&d, dwg).expect("written");
        assert_eq!(is_dwg(&bytes), dwg);
        let back = read(&bytes, None).expect("read back");
        assert_eq!(back.declared, Some(CadUnit::Millimetre));
        assert!(back.drawing.layers.iter().any(|l| l.name == "A-WALL" && l.color == [10, 20, 30]), "{:?}", back.drawing.layers);
        let (lo, hi) = back.drawing.bounds().expect("shapes");
        assert!(lo.x.abs() < 1e-6 && (hi.x - 5.0).abs() < 1e-6 && (hi.y - 3.0).abs() < 1e-6, "{lo:?} {hi:?}");
        assert!(back.drawing.items.iter().any(|i| matches!(&i.shape, CadShape::Text { text, .. } if text == "Soggiorno")));
    }

    #[test]
    fn a_drawing_goes_to_dxf_and_back() {
        roundtrip(false);
    }

    #[test]
    fn a_drawing_goes_to_dwg_and_back() {
        roundtrip(true);
    }

    #[test]
    fn lines_slightly_off_axis_are_straightened() {
        let mut d = CadDrawing::default();
        let line = |b: V2| CadItem {
            block: None,
            weight: None,
            font: None,
            linetype: None,
            lineweight: None,
            layer: 0,
            color: None,
            shape: CadShape::Curve { curve: Curve2::Line { a: V2::ZERO, b } },
            z: Vec::new(),
        };
        d.items.push(line(V2::new(10.0, 0.01)));
        d.items.push(line(V2::new(10.0, 1.0)));
        assert_eq!(straighten(&mut d), 1);
        assert!(matches!(d.items[0].shape, CadShape::Curve { curve: Curve2::Line { b, .. } } if b.y == 0.0));
    }

    #[test]
    fn mtext_codes_are_left_out() {
        assert_eq!(plain("{\\fArial|b0;Piano}\\Pterra"), "Piano\nterra");
    }

    #[test]
    fn bulges_become_arcs() {
        let pts = bulged(&[(V2::new(0.0, 0.0), 1.0), (V2::new(2.0, 0.0), 0.0)], false);
        assert!(pts.len() > 4 && pts.iter().all(|p| (p.dist(V2::new(1.0, 0.0)) - 1.0).abs() < 1e-9));
    }
}

#[cfg(test)]
mod layer_state {
    use super::*;

    #[test]
    fn layer_state_and_overrides_round_trip() {
        for dwg in [false, true] {
            let mut d = test_drawing();
            d.layers[1].visible = false;
            d.layers[1].frozen = true;
            d.layers[1].locked = true;
            d.layers[1].linetype = "DASHED".into();
            d.layers[1].lineweight = 35;
            d.layers[1].plot = false;
            d.current = "A-WALL".into();
            d.items[0].color = Some([255, 0, 0]);
            d.items[0].linetype = Some("CENTER".into());
            d.items[0].lineweight = Some(50);
            d.items.push(CadItem {
                block: None,
                linetype: None,
                lineweight: None,
                weight: None,
                font: None,
                layer: 0,
                color: None,
                shape: CadShape::Curve { curve: Curve2::Arc { c: V2::new(1.0, 1.0), r: 0.9, a0: 0.0, a1: 1.5 } },
                z: Vec::new(),
            });
            d.items.push(CadItem {
                block: None,
                linetype: None,
                lineweight: None,
                weight: None,
                font: None,
                layer: 0,
                color: None,
                shape: CadShape::Polyline { pts: vec![V2::ZERO, V2::new(1.0, 0.0), V2::new(1.0, 1.0)], closed: true },
                z: Vec::new(),
            });
            let back = read(&write_drawing(&d, dwg).unwrap(), None).unwrap().drawing;
            let l = back.layers.iter().find(|l| l.name == "A-DOOR").unwrap();
            assert!(!l.visible && l.frozen && l.locked && !l.plot, "{dwg} {l:?}");
            assert_eq!((l.linetype.to_uppercase().as_str(), l.lineweight), ("DASHED", 35), "{dwg}");
            assert_eq!(back.current, "A-WALL", "{dwg}");
            assert!(
                back.items.iter().any(|i| i.lineweight == Some(50)
                    && i.linetype.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("CENTER"))
                    && i.color == Some([255, 0, 0])),
                "{dwg}"
            );
            assert!(back.items.iter().any(|i| matches!(i.shape, CadShape::Curve { curve: Curve2::Arc { .. } })), "{dwg}");
            assert!(back.items.iter().any(|i| matches!(&i.shape, CadShape::Polyline { pts, closed: true } if pts.len() == 3)), "{dwg}");
        }
    }
}
