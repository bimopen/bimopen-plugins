// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DXF and DWG written through acadrust from what a view or sheet draws (a display list): one
//! layer per category, in the unit and release chosen.

use crate::dxf::CadUnit;
use acadrust::entities::hatch::{BoundaryEdge, BoundaryPath, Hatch, PolylineEdge};
use acadrust::{CadDocument, Color, DwgWriter, DxfVersion, DxfWriter, EntityType, Layer, Vector2, Vector3};
use bimopen_geom::V2;
use bimopen_regen::plan::{Align, DisplayList, Item, Pen, Prim};
use std::collections::HashMap;

/// DXF (text) or DWG (binary).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CadFormat {
    /// Text.
    Dxf,
    /// Binary.
    Dwg,
}

impl CadFormat {
    /// The format of a file extension, ignoring case.
    pub fn from_extension(ext: &str) -> Option<CadFormat> {
        match ext.to_ascii_lowercase().as_str() {
            "dxf" => Some(CadFormat::Dxf),
            "dwg" => Some(CadFormat::Dwg),
            _ => None,
        }
    }
}

/// The DWG release the file is written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CadVersion {
    /// Release 2000.
    R2000,
    /// Release 2004.
    R2004,
    /// Release 2007.
    R2007,
    /// Release 2010.
    R2010,
    /// Release 2013.
    R2013,
    /// Release 2018.
    #[default]
    R2018,
}

impl CadVersion {
    /// Every release, oldest first.
    pub const ALL: [CadVersion; 6] = [CadVersion::R2000, CadVersion::R2004, CadVersion::R2007, CadVersion::R2010, CadVersion::R2013, CadVersion::R2018];
    /// Its name in the dialog.
    pub fn label(self) -> &'static str {
        match self {
            CadVersion::R2000 => "DWG 2000",
            CadVersion::R2004 => "DWG 2004",
            CadVersion::R2007 => "DWG 2007",
            CadVersion::R2010 => "DWG 2010",
            CadVersion::R2013 => "DWG 2013",
            CadVersion::R2018 => "DWG 2018",
        }
    }
    /// The release named by `s` ("2013", "r2013" or its label).
    pub fn parse(s: &str) -> Option<CadVersion> {
        let s = s.trim().to_ascii_lowercase();
        CadVersion::ALL.into_iter().find(|v| v.label().to_ascii_lowercase() == s || v.label().ends_with(&s) || format!("r{}", &v.label()[4..]) == s)
    }
    fn dxf(self) -> DxfVersion {
        match self {
            CadVersion::R2000 => DxfVersion::AC1015,
            CadVersion::R2004 => DxfVersion::AC1018,
            CadVersion::R2007 => DxfVersion::AC1021,
            CadVersion::R2010 => DxfVersion::AC1024,
            CadVersion::R2013 => DxfVersion::AC1027,
            CadVersion::R2018 => DxfVersion::AC1032,
        }
    }
}

/// How a drawing is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WriteOptions {
    /// DXF or DWG.
    pub format: CadFormat,
    /// The release.
    pub version: CadVersion,
    /// What one unit of the file is.
    pub unit: CadUnit,
    /// How the colours go to layers.
    pub layers: LayerMode,
    /// "Colors": the 255 indices of the colour table instead of true colours.
    pub aci: bool,
    /// Shared coordinates: every point turned by `angle` (radians) about the
    /// origin, then moved by `offset` (metres); `None` keeps the project's own coordinates.
    pub transform: Option<(V2, f64)>,
    /// "Linetype scale": LTSCALE, and PSLTSCALE (scaled in paper space).
    pub ltscale: (f64, bool),
    /// "Text treatment": editable multiline texts rather than single-line texts.
    pub mtext: bool,
}

impl WriteOptions {
    /// The options of a file in `format`, `version` and `unit`, the rest by default.
    pub fn new(format: CadFormat, version: CadVersion, unit: CadUnit) -> WriteOptions {
        WriteOptions { format, version, unit, layers: LayerMode::default(), aci: false, transform: None, ltscale: (1.0, true), mtext: false }
    }
}

/// "Layers and properties": how the colours that differ from their category's go out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LayerMode {
    /// The category's layer, the other colours on the entities.
    #[default]
    ByEntity,
    /// Everything in its layer's colour; the overrides are dropped.
    AllByLayer,
    /// Everything in its layer's colour; an item of another colour goes on a layer of its own.
    NewLayers,
}

impl LayerMode {
    /// Every mode.
    pub const ALL: [LayerMode; 3] = [LayerMode::ByEntity, LayerMode::AllByLayer, LayerMode::NewLayers];
}

/// The layer of an item and its colour: chosen by the caller (by category).
pub struct CadLayerOf {
    /// The layer's name.
    pub name: String,
    /// The layer's colour.
    pub color: [u8; 3],
}

/// Writes what a view or sheet draws.
pub fn write(dl: &DisplayList, opts: &WriteOptions, layer_of: &dyn Fn(&Item) -> CadLayerOf, color_of: &dyn Fn(&Item) -> [u8; 3]) -> Result<Vec<u8>, String> {
    let mut doc = CadDocument::with_version(opts.version.dxf());
    doc.header.insertion_units = opts.unit.insunits();
    doc.header.linetype_scale = opts.ltscale.0;
    doc.header.paper_space_linetype_scaling = opts.ltscale.1;
    let k = 1.0 / opts.unit.metres();
    let (offset, turn) = opts.transform.unwrap_or((V2::ZERO, 0.0));
    let (ts, tc) = turn.sin_cos();
    let at = move |p: V2| V2::new(p.x * tc - p.y * ts, p.x * ts + p.y * tc) + offset;
    let p3 = |p: V2| {
        let p = at(p);
        Vector3::new(p.x * k, p.y * k, 0.0)
    };
    let p2 = |p: V2| {
        let p = at(p);
        Vector2::new(p.x * k, p.y * k)
    };
    let rgb = |c: [u8; 3]| {
        let col = Color::from_rgb(c[0], c[1], c[2]);
        if opts.aci { Color::from_index(col.approximate_index()) } else { col }
    };
    let mut layers: HashMap<String, [u8; 3]> = HashMap::new();
    let (mut lo, mut hi) = (V2::new(f64::MAX, f64::MAX), V2::new(f64::MIN, f64::MIN));
    // Fills under the lines, as on screen.
    let mut items: Vec<&Item> = dl.items.iter().filter(|it| !matches!(it.pen, Pen::Hit | Pen::Region)).collect();
    if !dl.ordered {
        items.sort_by_key(|it| !matches!(it.prim, Prim::Fill(_)));
    }
    for it in items {
        let layer = layer_of(it);
        let c = color_of(it);
        let mut name = if matches!(it.prim, Prim::Fill(_)) { format!("{}-PATT", layer.name) } else { layer.name.clone() };
        let mut layer_color = layer.color;
        // "New layers for overrides": an item of another colour on its own layer.
        if opts.layers == LayerMode::NewLayers && c != layer.color {
            name = format!("{name}-{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
            layer_color = c;
        }
        if !layers.contains_key(&name) {
            doc.layers.add(Layer::with_color(&name, rgb(layer_color))).ok();
            layers.insert(name.clone(), layer_color);
        }
        let color = if layers.get(&name) == Some(&c) || opts.layers != LayerMode::ByEntity { Color::ByLayer } else { rgb(c) };
        let mut grow = |p: V2| {
            lo = V2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = V2::new(hi.x.max(p.x), hi.y.max(p.y));
        };
        let mut e: EntityType = match &it.prim {
            Prim::Line(a, b) => {
                grow(*a);
                grow(*b);
                let (a, b) = (p3(*a), p3(*b));
                EntityType::Line(acadrust::Line::from_coords(a.x, a.y, 0.0, b.x, b.y, 0.0))
            }
            Prim::Polyline { pts, closed } => {
                let mut pl = acadrust::LwPolyline::new();
                for p in pts {
                    grow(*p);
                    pl.add_point(p2(*p));
                }
                if *closed {
                    pl.close();
                }
                EntityType::LwPolyline(pl)
            }
            // Raster images do not go to the drawing.
            Prim::Image { .. } => continue,
            Prim::Fill(pts) => {
                if pts.len() < 3 {
                    continue;
                }
                pts.iter().for_each(|p| grow(*p));
                let mut h = Hatch::solid();
                let mut path = BoundaryPath::external();
                let mut edge = PolylineEdge::new(Vec::new(), true);
                for p in pts {
                    edge.add_vertex(p2(*p), 0.0);
                }
                path.add_edge(BoundaryEdge::Polyline(edge));
                h.add_path(path);
                EntityType::Hatch(Box::new(h))
            }
            Prim::Arc { c, r, a0, a1 } => {
                grow(*c - V2::new(*r, *r));
                grow(*c + V2::new(*r, *r));
                let mut a = acadrust::Arc::new();
                a.center = p3(*c);
                a.radius = r * k;
                a.start_angle = *a0 + turn;
                a.end_angle = *a1 + turn;
                EntityType::Arc(a)
            }
            Prim::Circle { c, r } => {
                grow(*c - V2::new(*r, *r));
                grow(*c + V2::new(*r, *r));
                let mut ci = acadrust::Circle::new();
                ci.center = p3(*c);
                ci.radius = r * k;
                EntityType::Circle(ci)
            }
            Prim::Text { p, height, text, align, angle, .. } if opts.mtext => {
                grow(*p);
                use acadrust::entities::mtext::AttachmentPoint as A;
                let mut t = acadrust::MText::with_value(text.clone(), p3(*p)).with_height(height * k);
                t.rotation = *angle + turn;
                t.attachment_point = match align {
                    Align::Left => A::BottomLeft,
                    Align::Center => A::BottomCenter,
                    Align::Right => A::BottomRight,
                };
                EntityType::MText(Box::new(t))
            }
            Prim::Text { p, height, text, align, angle, .. } => {
                grow(*p);
                let mut t = acadrust::Text::with_value(text.clone(), p3(*p)).with_height(height * k).with_rotation(*angle + turn);
                use acadrust::entities::text::{TextHorizontalAlignment as H, TextVerticalAlignment as V};
                t.horizontal_alignment = match align {
                    Align::Left => H::Left,
                    Align::Center => H::Center,
                    Align::Right => H::Right,
                };
                t.vertical_alignment = V::Baseline;
                if !matches!(align, Align::Left) {
                    t.alignment_point = Some(p3(*p));
                }
                EntityType::Text(t)
            }
        };
        let common = e.as_entity_mut().common_mut();
        common.layer = name;
        common.color = color;
        doc.add_entity(e).map_err(|e| e.to_string())?;
    }
    if lo.x <= hi.x {
        doc.header.model_space_extents_min = p3(lo);
        doc.header.model_space_extents_max = p3(hi);
    }
    match opts.format {
        CadFormat::Dxf => DxfWriter::new(&doc).write_to_vec().map_err(|e| e.to_string()),
        CadFormat::Dwg => DwgWriter::write_to_vec(&doc).map_err(|e| e.to_string()),
    }
}

/// How a 3D view's elements go out: "Polymesh" (3D faces) or "ACIS solids".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Solids {
    /// One 3D face per triangle.
    #[default]
    Polymesh,
    /// One 3D solid per element.
    Acis,
}

/// Writes a 3D view's parts: each on its category's layer, as 3D faces or ACIS solids.
pub fn write_3d(parts: &[crate::solids::Part], opts: &WriteOptions, solids: Solids) -> Result<Vec<u8>, String> {
    let mut doc = CadDocument::with_version(opts.version.dxf());
    doc.header.insertion_units = opts.unit.insunits();
    doc.header.linetype_scale = opts.ltscale.0;
    doc.header.paper_space_linetype_scaling = opts.ltscale.1;
    let k = 1.0 / opts.unit.metres();
    let v = |p: bimopen_geom::V3| Vector3::new(p.x * k, p.y * k, p.z * k);
    let mut layers: Vec<String> = Vec::new();
    for part in parts {
        let name = format!("A-{}", crate::export::ascii_layer(&part.category));
        let c = part.color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        if !layers.contains(&name) {
            let col = Color::from_rgb(c[0], c[1], c[2]);
            doc.layers.add(Layer::with_color(&name, if opts.aci { Color::from_index(col.approximate_index()) } else { col })).ok();
            layers.push(name.clone());
        }
        let mut add = |mut e: EntityType| -> Result<(), String> {
            e.as_entity_mut().common_mut().layer = name.clone();
            doc.add_entity(e).map(|_| ()).map_err(|e| e.to_string())
        };
        match solids {
            Solids::Polymesh => {
                for t in &part.tris {
                    add(EntityType::Face3D(acadrust::entities::Face3D::new(v(t[0]), v(t[1]), v(t[2]), v(t[2]))))?;
                }
            }
            Solids::Acis => {
                let tris: Vec<[bimopen_geom::V3; 3]> = part.tris.iter().map(|t| t.map(|p| bimopen_geom::V3::new(p.x * k, p.y * k, p.z * k))).collect();
                let sat = crate::acis::body(&[tris]).to_sat_string();
                add(EntityType::Solid3D(acadrust::entities::Solid3D::from_sat(&sat)))?;
            }
        }
    }
    match opts.format {
        CadFormat::Dxf => DxfWriter::new(&doc).write_to_vec().map_err(|e| e.to_string()),
        CadFormat::Dwg => DwgWriter::write_to_vec(&doc).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dxf::{is_dwg, read};
    use bimopen_cad::CadShape;
    use bimopen_model::Curve2;

    fn sample() -> DisplayList {
        let mut dl = DisplayList::default();
        let item = |prim| Item { id: None, pen: Pen::Cut, prim, look: None, pens: 0 };
        dl.items.push(item(Prim::Line(V2::new(0.0, 0.0), V2::new(5.0, 0.0))));
        dl.items.push(item(Prim::Polyline { pts: vec![V2::new(0.0, 0.0), V2::new(5.0, 0.0), V2::new(5.0, 3.0)], closed: true }));
        dl.items.push(item(Prim::Arc { c: V2::new(2.0, 2.0), r: 1.0, a0: 0.0, a1: 1.5 }));
        dl.items.push(item(Prim::Circle { c: V2::new(3.0, 1.0), r: 0.5 }));
        dl.items.push(item(Prim::Fill(vec![V2::new(0.0, 0.0), V2::new(1.0, 0.0), V2::new(1.0, 1.0)])));
        dl.items.push(item(Prim::Text {
            p: V2::new(1.0, 1.0),
            height: 0.25,
            text: "Soggiorno".into(),
            align: Align::Center,
            angle: 0.0,
            italic: false,
            face: Default::default(),
        }));
        dl
    }

    fn roundtrip(format: CadFormat) {
        let opts = WriteOptions::new(format, CadVersion::R2018, CadUnit::Millimetre);
        let bytes = write(&sample(), &opts, &|_| CadLayerOf { name: "A-WALL".into(), color: [10, 20, 30] }, &|_| [10, 20, 30]).expect("written");
        assert_eq!(is_dwg(&bytes), format == CadFormat::Dwg);
        let back = read(&bytes, None).expect("read back");
        assert_eq!(back.declared, Some(CadUnit::Millimetre));
        let d = back.drawing;
        assert!(d.layers.iter().any(|l| l.name == "A-WALL" && l.color == [10, 20, 30]), "{:?}", d.layers);
        assert!(d.layers.iter().any(|l| l.name == "A-WALL-PATT"));
        let lines = d.items.iter().filter(|i| matches!(i.shape, CadShape::Curve { curve: Curve2::Line { .. } })).count();
        assert_eq!(lines, 1, "{:?}", d.items);
        // Back in metres.
        let (lo, hi) = d.bounds().expect("shapes");
        assert!(lo.x.abs() < 1e-6 && (hi.x - 5.0).abs() < 1e-6 && (hi.y - 3.0).abs() < 1e-6, "{lo:?} {hi:?}");
        assert!(d.items.iter().any(|i| matches!(&i.shape, CadShape::Text { text, .. } if text == "Soggiorno")));
        assert!(d.items.iter().any(|i| matches!(i.shape, CadShape::Fill { .. })));
        assert!(d.items.iter().any(|i| matches!(i.shape, CadShape::Curve { curve: Curve2::Arc { .. } })));
        assert!(d.items.iter().any(|i| matches!(i.shape, CadShape::Curve { curve: Curve2::Circle { .. } })));
    }

    #[test]
    fn a_view_goes_to_dxf_and_back() {
        roundtrip(CadFormat::Dxf);
    }

    #[test]
    fn a_view_goes_to_dwg_and_back() {
        roundtrip(CadFormat::Dwg);
    }

    #[test]
    fn layer_modes_colours_and_shared_coordinates() {
        let mut dl = DisplayList::default();
        dl.items.push(Item { id: None, pen: Pen::Cut, prim: Prim::Line(V2::new(1.0, 0.0), V2::new(2.0, 0.0)), look: None, pens: 0 });
        let layer = |_: &Item| CadLayerOf { name: "A-WALL".into(), color: [255, 0, 0] };
        let blue = |_: &Item| [0, 0, 255];
        // A colour of its own: on its own layer with "NewLayers".
        let mut o = WriteOptions::new(CadFormat::Dxf, CadVersion::R2013, CadUnit::Metre);
        o.layers = LayerMode::NewLayers;
        let d = read(&write(&dl, &o, &layer, &blue).unwrap(), None).unwrap().drawing;
        assert!(d.layers.iter().any(|l| l.name == "A-WALL-0000FF" && l.color == [0, 0, 255]), "{:?}", d.layers);
        assert!(d.items.iter().all(|i| i.color.is_none()), "by layer");
        // Colour indices, and the points turned by 90° and moved.
        o.layers = LayerMode::ByEntity;
        o.aci = true;
        o.transform = Some((V2::new(100.0, 0.0), std::f64::consts::FRAC_PI_2));
        let d = read(&write(&dl, &o, &layer, &blue).unwrap(), None).unwrap().drawing;
        assert_eq!(d.items[0].color, Some([0, 0, 255]), "blue is index 5");
        let CadShape::Curve { curve: Curve2::Line { a, b } } = &d.items[0].shape else { panic!() };
        assert!(a.dist(V2::new(100.0, 1.0)) < 1e-6 && b.dist(V2::new(100.0, 2.0)) < 1e-6, "{a:?} {b:?}");
    }
}
