// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The CAD layer names of the 2D exports: the project's export layers, else the usual AIA names
//! by category, and the layer standards; categories by key and label.

use serde_json::Value;

/// The layer of an item: the project's export layers, else by its category (the usual AIA
/// names).
/// `cat`: its category (key and label); `style`: a model line's line style; `cut`: a cut line;
/// `text`, `grid`: what an item of no element is.
pub fn cad_layer(map: Option<&Value>, cat: Option<(&str, &str)>, style: Option<&str>, cut: bool, text: bool, grid: bool) -> String {
    // A modifier first: the category's cut or projection lines on their own layer.
    let modifier = if cut { "cut" } else { "projection" };
    if let Some((k, _)) = cat
        && let Some(name) = map
            .and_then(|m| m.get(format!("{k}:{modifier}"))?.as_str().map(str::to_string))
            .or_else(|| map.and_then(|m| m.get(k)?.as_str().map(str::to_string)))
    {
        return name;
    }
    if let Some(("ModelLine", _)) = cat {
        // A 3D line on the model layer of its line style.
        return format!("A-MODL-{}", ascii_layer(style.unwrap_or_default()));
    }
    match cat {
        Some((k, l)) => aia_layer(k, l),
        None if text => "A-ANNO-TEXT".into(),
        None if grid => "S-GRID".into(),
        None => "0".into(),
    }
}

/// A category's layer by the usual AIA names (discipline, major group, minor group).
/// `key`: the category's key; `label`: its name, for the categories with no AIA name.
pub fn aia_layer(key: &str, label: &str) -> String {
    let name = match key {
        "Wall" => "A-WALL",
        "Door" => "A-DOOR",
        "Window" => "A-GLAZ",
        "CurtainPanel" => "A-GLAZ-CWMG",
        "CurtainMullion" => "A-GLAZ-MULL",
        "Floor" => "A-FLOR",
        "Stair" => "A-FLOR-STRS",
        "Ramp" => "A-FLOR-RAMP",
        "Railing" => "A-FLOR-HRAL",
        "Column" | "ArchColumn" => "S-COLS",
        "Beam" => "S-BEAM",
        "Room" | "RoomSeparation" => "A-AREA-IDEN",
        "Roof" => "A-ROOF",
        "Furniture" => "I-FURN",
        "Plumbing" => "P-SANR-FIXT",
        "Casework" => "A-FLOR-CASE",
        "GenericModel" => "A-GENM",
        "ModelLine" => "A-MODL",
        "Area" | "AreaBoundary" => "A-AREA",
        "Grid" => "S-GRID",
        "Level" => "A-ANNO-LEVL",
        "Dimension" => "A-ANNO-DIMS",
        "TextNote" => "A-ANNO-TEXT",
        "Tag" => "A-ANNO-TAGS",
        "DetailLine" | "DetailComponent" | "RepeatingDetail" | "Insulation" => "A-DETL",
        "FilledRegion" => "A-DETL-PATT",
        "SectionView" | "DetailView" => "A-ANNO-SYMB",
        "RefPlane" => "A-ANNO-REFR",
        "TitleBlock" => "A-ANNO-TTLB",
        "Viewport" => "A-ANNO-VPRT",
        "CadImport" => "A-XREF",
        _ => return format!("A-{}", ascii_layer(label)),
    };
    name.to_string()
}

/// A layer naming standard of «Export layers».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerStandard {
    /// AIA: discipline, major and minor group (`A-WALL`).
    Aia,
    /// ISO 13567: fixed fields agent (2), element (6), presentation (2) (`A-WALL--M-`).
    Iso13567,
    /// BS 1192: role, classification, presentation and description (`A-WALL-M_Walls`).
    Bs1192,
}

impl LayerStandard {
    /// The standard of a command's key.
    pub fn parse(key: &str) -> Option<LayerStandard> {
        match key.to_ascii_lowercase().replace([' ', '_', '-'], "").as_str() {
            "aia" => Some(LayerStandard::Aia),
            "iso13567" | "iso" => Some(LayerStandard::Iso13567),
            "bs1192" | "bs" => Some(LayerStandard::Bs1192),
            _ => None,
        }
    }

    /// A category's layer (`key`, `label` as for [`aia_layer`]) by this standard, derived from
    /// its AIA fields.
    pub fn layer(self, key: &str, label: &str) -> String {
        let aia = aia_layer(key, label);
        let mut parts = aia.splitn(3, '-');
        let (agent, major, minor) = (parts.next().unwrap_or("A"), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        match self {
            LayerStandard::Aia => aia,
            LayerStandard::Iso13567 => {
                let element: String = format!("{major}{minor}").chars().chain(std::iter::repeat('-')).take(6).collect();
                format!("{:-<2}{element}M-", agent)
            }
            LayerStandard::Bs1192 => format!("{agent}-{major}-M_{key}"),
        }
    }
}

/// A category's name as layer letters: upper case, no accents, no spaces.
pub fn ascii_layer(label: &str) -> String {
    label
        .chars()
        .map(|c| match c {
            'à' | 'á' => 'A',
            'è' | 'é' => 'E',
            'ì' | 'í' => 'I',
            'ò' | 'ó' => 'O',
            'ù' | 'ú' => 'U',
            c if c.is_ascii_alphanumeric() => c.to_ascii_uppercase(),
            _ => '-',
        })
        .collect()
}
