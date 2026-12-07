// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The DWG/DXF writer read back by the reader.

use crate::dxf::{is_dwg, read};
use bimopen_cad::CadShape;
use bimopen_dxf_write::*;
use bimopen_geom::V2;
use bimopen_model::Curve2;
use bimopen_regen::plan::{Align, DisplayList, Item, Pen, Prim};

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
