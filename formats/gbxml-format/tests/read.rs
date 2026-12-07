// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The plugin reads a gbXML file in metres and watts.

    /// Two spaces side by side, in feet, a heating and a cooling load on the first.
const SAMPLE: &str = r#"<?xml version="1.0"?>
<gbXML xmlns="http://www.gbxml.org/schema" lengthUnit="Feet" areaUnit="SquareFeet" volumeUnit="CubicFeet" version="0.37">
 <Campus id="c"><Building id="b" buildingType="Office">
  <Space id="sp1"><Name>Office 1</Name><Area>100</Area><Volume>1000</Volume>
   <Results resultsType="HeatLoad" unit="Watt"><Value>1500</Value></Results>
   <Results resultsType="CoolLoad" unit="KiloWatt"><Value>2</Value></Results></Space>
  <Space id="sp2"><Name>Office 2</Name></Space>
 </Building>
 <Surface id="f1" surfaceType="SlabOnGrade"><AdjacentSpaceId spaceIdRef="sp1"/><PlanarGeometry><PolyLoop>
  <CartesianPoint><Coordinate>0</Coordinate><Coordinate>0</Coordinate><Coordinate>0</Coordinate></CartesianPoint>
  <CartesianPoint><Coordinate>0</Coordinate><Coordinate>10</Coordinate><Coordinate>0</Coordinate></CartesianPoint>
  <CartesianPoint><Coordinate>10</Coordinate><Coordinate>10</Coordinate><Coordinate>0</Coordinate></CartesianPoint>
  <CartesianPoint><Coordinate>10</Coordinate><Coordinate>0</Coordinate><Coordinate>0</Coordinate></CartesianPoint></PolyLoop></PlanarGeometry></Surface>
 <Surface id="w1" surfaceType="InteriorWall"><AdjacentSpaceId spaceIdRef="sp1"/><AdjacentSpaceId spaceIdRef="sp2"/><PlanarGeometry><PolyLoop>
  <CartesianPoint><Coordinate>10</Coordinate><Coordinate>0</Coordinate><Coordinate>0</Coordinate></CartesianPoint>
  <CartesianPoint><Coordinate>10</Coordinate><Coordinate>10</Coordinate><Coordinate>0</Coordinate></CartesianPoint>
  <CartesianPoint><Coordinate>10</Coordinate><Coordinate>10</Coordinate><Coordinate>10</Coordinate></CartesianPoint></PolyLoop></PlanarGeometry></Surface>
 </Campus>
</gbXML>"#;


#[test]
fn a_file_is_read_in_metres_and_watts() {
    let m = gbxml_format::read(SAMPLE.as_bytes()).expect("read");
    let s = &m["spaces"][0];
    assert_eq!((m["spaces"].as_array().unwrap().len(), s["name"].as_str()), (2, Some("Office 1")));
    assert!((s["area"].as_f64().unwrap() - 9.290304).abs() < 1e-6);
    assert!((s["loads"]["heating"].as_f64().unwrap() - 1500.0).abs() < 1e-9 && (s["loads"]["cooling"].as_f64().unwrap() - 2000.0).abs() < 1e-9);
    let su = m["surfaces"].as_array().unwrap();
    assert_eq!(su.len(), 2);
    assert!((su[0]["pts"][2][0].as_f64().unwrap() - 3.048).abs() < 1e-9);
    assert_eq!(su[1]["spaces"], serde_json::json!(["sp1", "sp2"]));
    assert!(gbxml_format::read(b"<root/>").is_err());
}
