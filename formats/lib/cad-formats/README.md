<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# cad-formats

Reads DWG and DXF drawings for BIMopen's Import CAD and Link CAD. The code is in `logic/`.

| File | What it holds |
|---|---|
| `logic/src/dxf.rs` | `read` and `read_mapped`: a drawing's layers and shapes, in metres; `straighten`: lines slightly off axis made exact; `write_drawing`: a drawing back to DWG or DXF |
| `logic/src/maps.rs` | `ImportMaps`: colour number to line weight, SHX font to TrueType font, as editable text |
| `logic/src/export.rs` | the project's export layers: `cad_layer`, `category_key` |

It reads lines, points, circles, arcs, ellipses, splines, polylines, texts, solid hatches, 3D faces, meshes, ACIS solids,
dimensions, leaders and blocks.

## Limits

- Model space only.
- Pattern hatches are not read as fills; polylines with arcs become short segments.
- Multiline text loses its formatting codes; blocks nested more than eight deep are left out.
- A file that declares no unit is read as millimetres, unless the user chooses one.

## Used by

The CAD import of BIMopen. The DWG and DXF export is in `drawing-formats`, through `dxf-write`. Of the shared libraries it uses
`acis`, `cad-layers` and `dxf-write`. Tests are in the source files and in `logic/src/dxf_write_tests.rs`.

## Licence

AGPL-3.0-or-later.
