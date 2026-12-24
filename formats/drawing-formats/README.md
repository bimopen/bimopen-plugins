<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Drawing formats

Turns plans, sections, sheets and schedules into files for other people: CAD drawings, PDF, web pages, images and
tables.

![A floor plan exported as an image](docs/plan.webp)

## What it does

| Format | Extensions | What goes in |
|---|---|---|
| DWG / DXF | `.dwg`, `.dxf` | a plan, a section, a sheet, or a 3D view, on CAD layers |
| DGN | `.dgn` | the open plan, section or sheet, a level per CAD layer |
| DWFx | `.dwfx` | a page per view, a named layer per CAD layer |
| HTML | `.html` | one web page with an index and a drawing per view |
| SVG | `.svg` | one view as a vector drawing |
| PDF | `.pdf` | views at their scale or sheets, a page each, as vectors; also the pages of Print |
| Images | `.png`, `.jpg`, `.jpeg`, `.bmp`, `.tif`, `.tiff` | the picture of a view |
| Delimited text | `.csv`, `.txt` | the rows of a schedule |

DWFx and HTML follow the open view: a plan, a section or a sheet gives that one. From any other view, such as the 3D
view, they write every level's plan, every section and every sheet.

## Use it

1. Open the view, sheet or schedule.
2. Open **File > Export** and choose the row:

| Row | Result |
|---|---|
| **DWG / DXF…** | opens **Export CAD Formats**, with the options below |
| **DGN…** | the DGN file |
| **DWFx…** | the DWFx file |
| **HTML…** | the web page |
| **Image…** | a PNG, JPEG, BMP or TIFF |
| **Schedule…** | the open schedule as delimited text |

For a PDF, use **File > Print > Print…**.

BIMopen's `export` command writes all these formats too: the extension of the file name chooses the format.

## Formats and versions

Options of **Export CAD Formats**:

| Option | Choices |
|---|---|
| **Version:** | DWG 2000, 2004, 2007, 2010, 2013, 2018 |
| **One DWG unit is:** | millimetre, centimetre, decimetre, metre, inch, foot |
| **Layers and properties:** | overrides kept on each entity; all on layer with no overrides; new layers for the overrides |
| **Phase status in the layer name** | adds -EXST, -DEMO, -NEWW or -TEMP |
| **Colors:** | RGB as in the view, or the 255 index colours |
| **Coordinates:** | **Project Internal** or **Shared** (plans only) |
| **Linetype scale:** | **Modelspace**, **Paperspace**, **Scaled linetype definitions** |
| **Text treatment:** | **Keep the appearance** (single-line text) or **Keep editability** (multiline text) |
| **Export rooms and areas as polylines** | closed outlines of the rooms and areas of a plan |
| **Selected elements only** | the selection instead of the whole view |
| **Solids (3D views only):** | **Polymesh** (3D faces) or **ACIS solids** |

Layers are named after the category (`A-WALL`, `A-DOOR`, `A-GLAZ` and so on), or as the project's **Export Layers**
say.

Schedules accept a field delimiter, a text qualifier (when needed, double, single or none), and the choice to include
all heading rows and the group rows.

## Limits

- DWG, DXF, DGN and DWFx leave out raster images placed in a view.
- DGN is 2D only: arcs and circles become short segments, filled areas become outlines, and characters outside basic ASCII
  become `?`. It has 63 levels and 254 colours; further layers share levels, and further colours take the first one.
- DGN levels carry no layer names.
- DWFx draws text as outlines, so it cannot be searched, and gives every line the same thickness.
- PDF text is also drawn as outlines and cannot be searched or selected.
- In a 3D DWG or DXF the layers follow the category's name, not the project's export layers.
- JPEG quality is fixed at 92 of 100.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin, its commands and formats, images and schedule options |
| `src/dxf.rs` | DWG and DXF: which items go out and with which settings |
| `src/dgn.rs` | the DGN writer |
| `src/dwfx.rs` | the DWFx writer |
| `src/html.rs` | the web page |
| `src/pdf.rs` | the PDF pages of views, sheets and Print |
| `lang/` | the texts in 15 languages |
| `package.sh` | builds the plugin and assembles its folder |

Of the shared libraries it uses `cad-layers`, `dxf-write`, `pdf-write`, `image-write` and `text-write`. A test of the DGN elements
is in `src/dgn.rs`; the BIMopen repository tests every format on a sample project.

## Licence

AGPL-3.0-or-later.
