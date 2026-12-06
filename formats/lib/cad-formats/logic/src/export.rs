// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! "Export CAD Formats": the open plan, section or sheet as a DWG or DXF, one layer per
//! category; the `export` command's `.dxf` and `.dwg`.

use crate::dxf::CadUnit;
use crate::dxf_write::{CadFormat, CadLayerOf, CadVersion, LayerMode, Solids, WriteOptions, write, write_3d};
use bimopen_model::{Category, Document};
use bimopen_regen::plan::{Item, Pen, Prim};
use bimopen_render::Theme;
use serde_json::Value;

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

/// DWG and DXF among the formats `export` writes.
pub static FORMAT: bimopen_io::format::FormatPlugin =
    bimopen_io::format::FormatPlugin { name: "DWG / DXF", extensions: &["dxf", "dwg"], open: None, import: None, save: None, export: Some(write_format) };

fn write_format(doc: &Document, name: &str, opts: &bimopen_io::ExportOptions) -> std::result::Result<Vec<u8>, bimopen_io::IoError> {
    export(doc, name, opts, &CadSettings::from_args(&opts.args)).map_err(bimopen_io::IoError::Other)
}

/// The sheet, section or plan `opts` names as a DWG or DXF (by the extension of `name`).
pub fn export(doc: &Document, name: &str, opts: &bimopen_io::ExportOptions, cad: &CadSettings) -> std::result::Result<Vec<u8>, String> {
    let ext = std::path::Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or_default();
    let format = CadFormat::from_extension(ext).ok_or_else(|| format!(".{ext}"))?;
    if opts.view3d.is_some() && opts.sheets.is_empty() && opts.section.is_none() {
        let mut o = WriteOptions::new(format, cad.version, cad.unit);
        o.aci = cad.aci;
        o.ltscale = cad.line_scale.header(doc.view_props(opts.view3d_view).scale.max(1) as f64);
        return write_3d(&crate::solids::parts(doc, opts), &o, cad.solids);
    }
    let r = bimopen_regen::regen(doc);
    let level = || opts.level.or_else(|| doc.levels().first().map(|l| l.0)).ok_or_else(|| bimopen_i18n::tr("il progetto non ha livelli").to_string());
    let mut dl = if let Some(&id) = opts.sheets.first() {
        bimopen_regen::sheet::sheet_for_print(doc, &r, id, None)
    } else if let Some(id) = opts.section {
        bimopen_regen::section::view_for_print(doc, &r, id)
    } else {
        bimopen_regen::plan::plan(doc, &r, level()?)
    };
    let scale = match (opts.sheets.first(), opts.section) {
        (Some(_), _) => 1.0,
        (None, Some(id)) => doc.view_props(Some(id)).scale.max(1) as f64,
        (None, None) => doc.view_props(level().ok()).scale.max(1) as f64,
    };
    if cad.room_polylines && opts.sheets.is_empty() && opts.section.is_none() {
        room_polylines(doc, &r, level()?, &mut dl);
    }
    // Part of the view: only the elements chosen.
    if let Some(only) = opts.args.get("only").and_then(serde_json::Value::as_array) {
        let ids: Vec<u64> = only.iter().filter_map(serde_json::Value::as_u64).collect();
        dl.items.retain(|it| it.id.is_some_and(|i| ids.contains(&i.0)));
    }
    // «Visible part of current window»: the items reaching into the window (model coordinates).
    if let Some([lo, hi]) = opts.args.get("window").and_then(|w| serde_json::from_value::<[[f64; 2]; 2]>(w.clone()).ok()) {
        let inside = |p: &bimopen_geom::V2| p.x >= lo[0] && p.x <= hi[0] && p.y >= lo[1] && p.y <= hi[1];
        use bimopen_regen::plan::Prim;
        dl.items.retain(|it| match &it.prim {
            Prim::Line(a, b) => inside(a) || inside(b),
            Prim::Polyline { pts, .. } | Prim::Fill(pts) => pts.iter().any(inside),
            Prim::Arc { c, .. } | Prim::Circle { c, .. } | Prim::Text { p: c, .. } => inside(c),
            _ => true,
        });
    }
    let mut o = WriteOptions::new(format, cad.version, cad.unit);
    o.ltscale = cad.line_scale.header(scale);
    o.mtext = cad.mtext;
    o.layers = cad.layers;
    o.aci = cad.aci;
    if cad.shared && opts.sheets.is_empty() && opts.section.is_none() {
        o.transform = doc.more.shared_coordinates.as_ref().map(|sc| sc.to_shared());
    }
    let color = |it: &Item| {
        let c = bimopen_render::style::item_style(it, Theme::Light, dl.pens_of(it)).rgba;
        [c[0], c[1], c[2]]
    };
    // The phase status as the layer's suffix: a demolished wall on "A-WALL-DEMO".
    let view = if opts.sheets.is_empty() { opts.section.or_else(|| level().ok()) } else { None };
    let suffix = |it: &Item| match it.id {
        Some(id) if cad.phase_layers && doc.has_phases(id) => doc.phase_show(view, id).map(|(st, _)| st.layer_suffix()).unwrap_or(""),
        _ => "",
    };
    let layer = |it: &Item| CadLayerOf { name: format!("{}{}", cad_layer(doc, it), suffix(it)), color: color(it) };
    write(&dl, &o, &layer, &color)
}

/// "Export rooms and areas as polylines": each room's and area's boundaries on the plan's level
/// as closed polylines, on the rooms' and areas' layers.
fn room_polylines(doc: &Document, r: &bimopen_regen::Regen, level: bimopen_model::ElementId, dl: &mut bimopen_regen::plan::DisplayList) {
    let lvl = doc.plan_level(level).unwrap_or(level);
    let mut add = |id, loops: Vec<&Vec<bimopen_geom::V2>>| {
        for l in loops {
            dl.items.push(Item { id: Some(id), pen: Pen::Cut, prim: Prim::Polyline { pts: l.clone(), closed: true }, look: None, pens: 0 });
        }
    };
    for (id, g) in bimopen_room_logic::regen::rooms_of(r).iter().filter(|(_, g)| g.level == lvl) {
        add(*id, std::iter::once(&g.outer).chain(&g.holes).collect());
    }
    for (id, g) in bimopen_area_logic::regen::areas_of(r) {
        let on = doc.get(*id).and_then(bimopen_area_logic::kind::data).is_some_and(|d| matches!(d, bimopen_area::AreaData::Area(a) if a.level == lvl));
        if on {
            add(*id, std::iter::once(&g.outer).chain(&g.holes).collect());
        }
    }
}

/// The project's export layers, kept with it: category key → layer name.
pub const LAYER_MAP: &str = "cad_export_layers";

/// The project's saved export setups: name → export layers.
pub const LAYER_SETUPS: &str = "cad_export_setups";

/// A category's key in the export layers.
pub fn category_key(c: Category) -> String {
    match c {
        Category::Kind(k) => k.to_string(),
        c => format!("{c:?}"),
    }
}

/// The layer of an item: the project's export layers, else by its category (the usual AIA
/// names).
pub fn cad_layer(doc: &Document, it: &Item) -> String {
    use Category as C;
    let cat = it.id.and_then(|id| doc.get(id)).map(|e| e.category(doc));
    // A modifier first: the category's cut or projection lines on their own layer.
    let modifier = if it.pen == bimopen_regen::plan::Pen::Cut { "cut" } else { "projection" };
    if let Some(name) = cat.and_then(|c| doc.extras.get(LAYER_MAP)?.get(format!("{}:{modifier}", category_key(c)))?.as_str().map(str::to_string)) {
        return name;
    }
    if let Some(name) = cat.and_then(|c| doc.extras.get(LAYER_MAP)?.get(category_key(c))?.as_str().map(str::to_string)) {
        return name;
    }
    if let Some(C::ModelLine) = cat {
        // A 3D line on the model layer of its line style.
        let style = it.id.and_then(|id| bimopen_model_line_logic::kind::model_line(doc, id)).map(|l| doc.type_name(l.line_style)).unwrap_or_default();
        return format!("A-MODL-{}", ascii_layer(&style));
    }
    match cat {
        Some(c) => aia_layer(c),
        None if matches!(it.prim, Prim::Text { .. }) => "A-ANNO-TEXT".into(),
        None if matches!(it.pen, Pen::Grid) => "S-GRID".into(),
        None => "0".into(),
    }
}

/// A category's layer by the usual AIA names (discipline, major group, minor group).
pub fn aia_layer(cat: Category) -> String {
    use Category as C;
    let name = match cat {
        C::Kind(k) => match k {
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
            _ => return format!("A-{}", ascii_layer(C::Kind(k).label())),
        },
        C::Roof => "A-ROOF",
        C::Furniture => "I-FURN",
        C::Plumbing => "P-SANR-FIXT",
        C::Casework => "A-FLOR-CASE",
        C::GenericModel => "A-GENM",
        C::ModelLine => "A-MODL",
        C::Area | C::AreaBoundary => "A-AREA",
        C::Grid => "S-GRID",
        C::Level => "A-ANNO-LEVL",
        C::Dimension => "A-ANNO-DIMS",
        C::TextNote => "A-ANNO-TEXT",
        C::Tag => "A-ANNO-TAGS",
        C::DetailLine | C::DetailComponent | C::RepeatingDetail | C::Insulation => "A-DETL",
        C::FilledRegion => "A-DETL-PATT",
        C::SectionView | C::DetailView => "A-ANNO-SYMB",
        C::RefPlane => "A-ANNO-REFR",
        C::TitleBlock => "A-ANNO-TTLB",
        C::Viewport => "A-ANNO-VPRT",
        C::CadImport => "A-XREF",
        other => return format!("A-{}", ascii_layer(other.label())),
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

    /// A category's layer by this standard, derived from its AIA fields.
    pub fn layer(self, cat: Category) -> String {
        let aia = aia_layer(cat);
        let mut parts = aia.splitn(3, '-');
        let (agent, major, minor) = (parts.next().unwrap_or("A"), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        match self {
            LayerStandard::Aia => aia,
            LayerStandard::Iso13567 => {
                let element: String = format!("{major}{minor}").chars().chain(std::iter::repeat('-')).take(6).collect();
                format!("{:-<2}{element}M-", agent)
            }
            LayerStandard::Bs1192 => format!("{agent}-{major}-M_{}", category_key(cat)),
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
