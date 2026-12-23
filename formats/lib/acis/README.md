<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# acis

Writes and reads ACIS SAT solids made of flat faces.

- `body(lumps)` builds one ACIS body with a lump per list of triangles; the result turns into SAT text.
- `read_sat(text)` gives back the triangles of each lump, in the units of the file.

## Limits

- Written solids are faceted: every triangle is a face.
- Reading takes flat faces only, by their first outline: curved faces are left out and holes are filled.
- Text SAT only; the binary SAB format is not read.

## Used by

`mesh-formats` (SAT import and export), `dxf-write` (3D solids in DWG and DXF) and `cad-formats` (solids in imported
drawings). It builds on the `acadrust` crate. Tests are in `src/lib.rs`.

## Licence

AGPL-3.0-or-later.
