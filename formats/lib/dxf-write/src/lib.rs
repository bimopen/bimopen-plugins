// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DWG and DXF written from display lists and 3D parts, with the export settings; the file units.

pub mod write;

pub use write::*;

use serde_json::Value;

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
    pub fn insunits(self) -> i16 {
        match self {
            CadUnit::Inch => 1,
            CadUnit::Foot => 2,
            CadUnit::Millimetre => 4,
            CadUnit::Centimetre => 5,
            CadUnit::Metre => 6,
            CadUnit::Decimetre => 14,
        }
    }
    /// The unit of a $INSUNITS code.
    pub fn from_insunits(code: i16) -> Option<CadUnit> {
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

/// The options of a DWG or DXF.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CadSettings {
    /// The release written.
    pub version: CadVersion,
    /// What one unit of the file is.
    pub unit: CadUnit,
    /// "Layers and properties".
    pub layers: LayerMode,
    /// "Colors": the colour table's indices instead of RGB.
    pub aci: bool,
    /// Shared coordinates rather than the project's own (views only).
    pub shared: bool,
    /// The phase status as the layers' suffix (-EXST, -DEMO, -NEWW, -TEMP).
    pub phase_layers: bool,
    /// "Linetype scale".
    pub line_scale: LineScale,
    /// "Text treatment": editable multiline texts rather than texts that keep their look.
    pub mtext: bool,
    /// "Export rooms and areas as polylines".
    pub room_polylines: bool,
    /// How a 3D view's elements go out.
    pub solids: Solids,
}

/// "Linetype scale": how dashes are scaled in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineScale {
    /// Model space: LTSCALE the view's scale, PSLTSCALE 0.
    Modelspace,
    /// Paper space: LTSCALE 1, PSLTSCALE 1.
    #[default]
    Paperspace,
    /// Scaled linetype definitions: LTSCALE 1, PSLTSCALE 0.
    Scaled,
}

impl LineScale {
    /// Every option.
    pub const ALL: [LineScale; 3] = [LineScale::Modelspace, LineScale::Paperspace, LineScale::Scaled];
    /// Its argument value.
    pub fn key(self) -> &'static str {
        match self {
            LineScale::Modelspace => "modelspace",
            LineScale::Paperspace => "paperspace",
            LineScale::Scaled => "scaled",
        }
    }
    /// LTSCALE and PSLTSCALE for a view at 1:`scale`.
    pub fn header(self, scale: f64) -> (f64, bool) {
        match self {
            LineScale::Modelspace => (scale, false),
            LineScale::Paperspace => (1.0, true),
            LineScale::Scaled => (1.0, false),
        }
    }
}

impl CadSettings {
    /// The settings an `export` command's arguments give.
    pub fn from_args(a: &Value) -> CadSettings {
        let s = |k: &str| a.get(k).and_then(Value::as_str);
        CadSettings {
            version: s("version").and_then(CadVersion::parse).unwrap_or_default(),
            unit: s("unit").and_then(CadUnit::parse).unwrap_or_default(),
            layers: match s("layers") {
                Some("bylayer") => LayerMode::AllByLayer,
                Some("newlayers") => LayerMode::NewLayers,
                _ => LayerMode::ByEntity,
            },
            aci: s("colors") == Some("aci"),
            shared: s("coordinates") == Some("shared"),
            phase_layers: a.get("phase_layers").and_then(Value::as_bool).unwrap_or(false),
            line_scale: s("linetype_scale").and_then(|k| LineScale::ALL.into_iter().find(|l| l.key() == k)).unwrap_or_default(),
            mtext: s("text") == Some("editable"),
            room_polylines: a.get("room_polylines").and_then(Value::as_bool).unwrap_or(false),
            solids: if s("solids") == Some("acis") { Solids::Acis } else { Solids::Polymesh },
        }
    }
}
