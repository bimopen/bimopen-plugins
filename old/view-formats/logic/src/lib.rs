// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! View formats as built-in plugins: schedules as CSV/TXT, views and sheets as PDF, SVG and
//! images (PNG, JPEG, BMP, TIFF).

use bimopen_io::format::FormatPlugin;
use bimopen_io::{ExportOptions, ImageSettings, IoError, export_image_rgb, ext, print_pdf, sketchy_lighting};
use bimopen_model::{Document, ElementId};
use bimopen_regen::plan::PensExt as _;
use bimopen_render::{raster, svg};

macro_rules! export_only {
    ($id:ident, $name:expr, $ext:expr) => {
        /// A format plugin that only exports.
        pub static $id: FormatPlugin = FormatPlugin { name: $name, extensions: $ext, open: None, import: None, save: None, export: Some(export) };
    };
}

export_only!(CSV, "CSV", &["csv", "txt"]);
export_only!(PDF, "PDF", &["pdf"]);
export_only!(SVG, "SVG", &["svg"]);
export_only!(PNG, "PNG", &["png"]);
export_only!(IMAGE, "JPEG/BMP/TIFF", &["jpg", "jpeg", "bmp", "tif", "tiff"]);

/// Registers the view formats (once).
pub fn register() {
    bimopen_io::format::register_group(&GROUP);
}

/// The plugin's formats, as Add-Ins lists them.
pub static GROUP: bimopen_io::format::FormatGroup = bimopen_io::format::FormatGroup { id: "view-formats", formats: &[&CSV, &PDF, &SVG, &PNG, &IMAGE] };

/// Exports a schedule, a view or a sheet in the format the name's extension says.
pub fn export(doc: &Document, name: &str, opts: &ExportOptions) -> Result<Vec<u8>, IoError> {
    let r = || bimopen_regen::regen(doc);
    let level =
        || opts.level.or_else(|| doc.levels().first().map(|l| l.0)).ok_or_else(|| IoError::Other(bimopen_i18n::tr("il progetto non ha livelli").into()));
    match ext(name).as_str() {
        "csv" | "txt" => {
            let custom = opts.custom_schedule.and_then(|id| bimopen_regen::schedule::configured(doc, &r(), id));
            match (custom, opts.schedule) {
                (Some(t), _) => Ok(t.to_text(&opts.text).into_bytes()),
                (None, Some(k)) => Ok(bimopen_regen::schedule::schedule(doc, k).to_text(&opts.text).into_bytes()),
                (None, None) => Err(IoError::Other(bimopen_i18n::tr("nessun abaco da esportare").into())),
            }
        }
        "pdf" => match &opts.print {
            Some(s) => print_pdf(doc, opts, s),
            None => Ok(pdf(doc, opts, &r(), &level)?),
        },
        "svg" if !opts.sheets.is_empty() => {
            let id = opts.sheets[0];
            let title = format!("{} — {}", doc.info.name, doc.type_name(id));
            Ok(svg::plan_svg(&bimopen_regen::sheet::sheet_for_print(doc, &r(), id, None), 1.0, &title).into_bytes())
        }
        "svg" if opts.section.is_some() => {
            let id = opts.section.expect("checked");
            let title = format!("{} — {}", doc.info.name, doc.type_name(id));
            let scale = opts.scale.unwrap_or(doc.view_props(Some(id)).scale.max(1) as f64);
            Ok(svg::plan_svg(&bimopen_regen::section::view_for_print(doc, &r(), id), scale, &title).into_bytes())
        }
        "svg" => {
            let lvl = level()?;
            let title = format!("{} — {}", doc.info.name, doc.type_name(lvl));
            let scale = opts.scale.unwrap_or(doc.view_props(Some(lvl)).scale.max(1) as f64);
            Ok(svg::plan_svg(&bimopen_regen::plan::plan(doc, &r(), lvl), scale, &title).into_bytes())
        }
        "png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff" if opts.image.is_some() => export_image(doc, name, opts, opts.image.as_ref().expect("checked")),
        "png" => {
            let pm = if let Some(&id) = opts.sheets.first() {
                raster::plan_image(&bimopen_regen::sheet::sheet_for_print(doc, &r(), id, None), opts.size, None, opts.theme, &[])
            } else if let Some(id) = opts.section {
                raster::plan_image(&bimopen_regen::section::view_for_print(doc, &r(), id), opts.size, None, opts.theme, &[])
            } else if let Some(cam) = &opts.view3d {
                let items: Vec<_> = bimopen_regen::model3d::build(doc, &r())
                    .into_iter()
                    .filter(|i| doc.shows(opts.view3d_view, i.id) && doc.category_visible(opts.view3d_view, i.category))
                    .collect();
                raster::view3d_lit(
                    &items,
                    opts.size,
                    cam,
                    opts.theme,
                    &[],
                    doc.view_props(opts.view3d_view).style,
                    None,
                    &sketchy_lighting(doc, opts.view3d_view, &raster::stroke_angles(doc)),
                )
            } else {
                raster::plan_image(&bimopen_regen::plan::plan(doc, &r(), level()?), opts.size, None, opts.theme, &[])
            };
            raster::png(&pm.ok_or_else(|| IoError::Other(bimopen_i18n::tr("dimensioni dell'immagine non valide").into()))?).map_err(IoError::Other)
        }
        e => Err(IoError::Unsupported(format!(".{e}"))),
    }
}

/// An image file of the format the name's extension says: PNG, JPEG, BMP or TIFF.
pub fn export_image(doc: &Document, name: &str, opts: &ExportOptions, im: &ImageSettings) -> Result<Vec<u8>, IoError> {
    let (w, h, rgb) = export_image_rgb(doc, opts, im)?;
    use bimopen_render::image_formats as f;
    Ok(match ext(name).as_str() {
        "jpg" | "jpeg" => f::jpeg(w, h, &rgb, 92),
        "bmp" => f::bmp(w, h, &rgb),
        "tif" | "tiff" => f::tiff(w, h, &rgb),
        _ => {
            let mut pm =
                bimopen_render::raster::Pixmap::new(w, h).ok_or_else(|| IoError::Other(bimopen_i18n::tr("dimensioni dell'immagine non valide").into()))?;
            for (p, c) in pm.data_mut().chunks_mut(4).zip(rgb.chunks(3)) {
                p.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
            raster::png(&pm).map_err(IoError::Other)?
        }
    })
}

/// Prints to PDF: the current plan or section at its own scale on a page of its size (20 mm
/// margins), as a typical BIM tool's «Print» on a PDF printer.
fn pdf(doc: &Document, opts: &ExportOptions, r: &bimopen_regen::Regen, level: &dyn Fn() -> Result<ElementId, IoError>) -> Result<Vec<u8>, IoError> {
    use bimopen_render::pdf::{Page, document};
    // One page per sheet.
    if !opts.sheets.is_empty() {
        let mut pages = Vec::new();
        for &id in &opts.sheets {
            let paper = bimopen_regen::sheet::paper(doc, id);
            let mut page = Page::new(paper.x * 1000.0, paper.y * 1000.0);
            page.draw(&bimopen_regen::sheet::sheet_for_print(doc, r, id, None));
            pages.push(page);
        }
        return Ok(document(&pages, &doc.info.name));
    }
    let view = opts.section.map(Ok).unwrap_or_else(level)?;
    let dl = bimopen_regen::view_list::view_list_for_print(doc, r, view).ok_or_else(|| IoError::Other(bimopen_i18n::tr("niente da stampare").into()))?;
    let (lo, hi) = dl.bounds().ok_or_else(|| IoError::Other(bimopen_i18n::tr("niente da stampare").into()))?;
    let scale = opts.scale.unwrap_or(doc.view_props(Some(view)).scale.max(1) as f64);
    let margin = 0.02;
    let size = (hi - lo) * (1.0 / scale) + bimopen_geom::V2::new(2.0 * margin, 2.0 * margin);
    let to = |p: bimopen_geom::V2| (p - lo) * (1.0 / scale) + bimopen_geom::V2::new(margin, margin);
    // Printed at another scale, the lines take that scale's widths.
    let pens = if opts.scale.is_some() { vec![bimopen_regen::plan::Pens::new(doc, scale.round() as u32)] } else { dl.pens.clone() };
    let mut paper = bimopen_regen::plan::DisplayList { ordered: dl.ordered, pens, ..Default::default() };
    for it in &dl.items {
        use bimopen_regen::plan::Prim;
        let prim = match &it.prim {
            Prim::Line(a, b) => Prim::Line(to(*a), to(*b)),
            Prim::Polyline { pts, closed } => Prim::Polyline { pts: pts.iter().map(|p| to(*p)).collect(), closed: *closed },
            Prim::Fill(pts) => Prim::Fill(pts.iter().map(|p| to(*p)).collect()),
            Prim::Arc { c, r, a0, a1 } => Prim::Arc { c: to(*c), r: r / scale, a0: *a0, a1: *a1 },
            Prim::Circle { c, r } => Prim::Circle { c: to(*c), r: r / scale },
            Prim::Text { p, height, text, align, angle, italic, face } => {
                Prim::Text { face: *face, italic: *italic, p: to(*p), height: height / scale, text: text.clone(), align: *align, angle: *angle }
            }
            Prim::Image { lo, hi, png } => bimopen_regen::plan::image_box(to(*lo), to(*hi), png),
        };
        paper.items.push(bimopen_regen::plan::Item { id: it.id, pen: it.pen, prim, pens: it.pens, look: it.look });
    }
    let mut page = Page::new(size.x * 1000.0, size.y * 1000.0);
    page.draw(&paper);
    Ok(document(&[page], &format!("{} — {}", doc.info.name, doc.type_name(view))))
}


#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_model::{ElementData, Level};

    #[test]
    fn a_view_whose_scale_is_zero_is_still_drawn() {
        let mut d = Document::new();
        let level = d.add(ElementData::Level(Level::new("Piano terra", 0.0)));
        d.add(ElementData::Grid(bimopen_model::Grid::new("A", bimopen_geom::Seg2::new(bimopen_geom::V2::ZERO, bimopen_geom::V2::new(5.0, 0.0)))));
        d.edit(level, |e| {
            if let ElementData::Level(l) = &mut e.data {
                l.view.scale = 0;
            }
        })
        .unwrap();
        for name in ["pianta.svg", "pianta.pdf"] {
            let out = export(&d, name, &ExportOptions::default()).unwrap();
            let text = String::from_utf8_lossy(&out);
            assert!(!text.contains("NaN") && !text.contains("inf"), "{name}");
        }
    }
}
