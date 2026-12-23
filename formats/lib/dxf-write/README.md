<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# dxf-write

Writes DWG and DXF files, from a 2D drawing or from the parts of a 3D view.

- `write(...)`: a view or sheet, with lines, polylines, arcs, circles, solid hatches and texts on their layers.
- `write_3d(...)`: a 3D view, as 3D faces or as ACIS solids, a layer per category.
- `CadSettings::from_args`: the export options, with `CadVersion` (2000, 2004, 2007, 2010, 2013, 2018), `CadUnit`
  (millimetre to foot), `LayerMode`, `LineScale` and `Solids`.

## Limits

- Raster images are left out.
- Fills are always solid hatches, on a layer ending in `-PATT`.
- Everything goes to model space: no layouts or blocks are made.
- Solids are faceted.

## Used by

`drawing-formats` for the export; `cad-formats` for its units, options and tests. It uses `acis` and `cad-layers`
among the shared libraries, and the `acadrust` crate for the file itself. Its tests are in `cad-formats`.

## Licence

AGPL-3.0-or-later.
